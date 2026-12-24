#!/usr/bin/env python3
"""Regtest-only LN remuneration; fixed linked jury fixture, one test receiver node."""
from __future__ import annotations

import argparse
from contextlib import contextmanager
import hashlib
import json
import os
import re
import secrets
import sqlite3
import sys
import time
from pathlib import Path
from datetime import datetime, timezone
from decimal import Decimal, InvalidOperation

try:
    from . import lab
except ImportError:
    import lab

ROOT = Path(__file__).resolve().parents[1]
HEX64 = re.compile(r"^[0-9a-f]{64}$")
OUTCOME = {"seller_100": "seller", "buyer_100": "buyer",
           "seller_70": "partial", None: "recovery"}
SCENARIO = {"seller_100": {"seller-win"}, "buyer_100": {"buyer-win"},
            "seller_70": {"partial"}, None: {"no-quorum", "timeout"}}


class RewardError(RuntimeError):
    pass


def strict_int(value, name, minimum=0, maximum=2_100_000_000_000_000):
    if type(value) is not int or not minimum <= value <= maximum:
        raise RewardError(f"Invalid {name}")
    return value


def hex64(value):
    return isinstance(value, str) and HEX64.fullmatch(value) is not None


def read_json(path):
    if path.stat().st_size > 5_000_000:
        raise RewardError("Refusing oversized report")
    return json.loads(path.read_text(encoding="utf-8"))


def write_report(directory, report):
    p = directory / "report.json"
    temp = directory / ".report.tmp"
    with temp.open("w", encoding="utf-8") as f:
        json.dump(report, f, indent=2, ensure_ascii=False)
        f.write("\n")
        f.flush()
        os.fsync(f.fileno())
    temp.replace(p)
    sync_directory(directory)


def now():
    return datetime.now(timezone.utc).isoformat()


def plan(escrow, jury, verified_result, max_total, *, binding_verified=False):
    """Match *independent* test fixtures; not proof of a shared signed contract."""
    if escrow.get("schema") != "cypherlab-escrow-v2":
        raise RewardError("Expected escrow-v2 report")
    if type(max_total) is not int or not 1 <= max_total <= 150_000:
        raise RewardError("Maximum rewards must be 1..150000 sat")
    terms = jury["terms"]
    amount = strict_int(terms["amount_sat"], "amount", 1)
    if escrow.get("amount_sat") != amount:
        raise RewardError("Fixture amounts differ")
    panel = terms["panel"]["selected"]
    n = len(panel)
    if n not in (7, 10) or escrow.get("jury_size") != n:
        raise RewardError("Fixture juries differ")
    verdict = verified_result["verdict"]
    if verdict not in OUTCOME or OUTCOME[verdict] != escrow.get("outcome"):
        raise RewardError("Fixture outcomes differ")
    if escrow.get("scenario") not in SCENARIO[verdict]:
        raise RewardError("Unexpected scenario for the fixture verdict; no cooperative/receipt-only reward")
    if escrow.get("network") == "regtest":
        if escrow.get("status") != "CONFIRMED":
            raise RewardError("Regtest fixture not confirmed")
    elif escrow.get("network") == "offline":
        if escrow.get("status") != "OFFLINE_SIGNATURES_ONLY":
            raise RewardError("Offline fixture did not verify")
    else:
        raise RewardError("Unknown or real network refused")
    if verified_result["status"] != ("VERDICT" if verdict is not None else "NO_QUORUM_TIMEOUT"):
        raise RewardError("Jury status does not match final verdict")
    completed = verified_result["completed_jurors"]
    fees = verified_result["compensation_sat_modelled"]
    if (not isinstance(completed, list) or len(set(completed)) != len(completed)
            or not all(hex64(k) for k in completed)
            or set(fees) != set(panel)
            or not set(completed).issubset(panel)):
        raise RewardError("Invalid completed juror list")
    if any(strict_int(v, "fee") != 0 for k, v in fees.items() if k not in completed):
        raise RewardError("Non-completed juror receives fee")
    recipients = [{"test_pubkey": k, "amount_sat": strict_int(fees[k], "reward", 1)}
                  for k in sorted(completed)]
    total = sum(r["amount_sat"] for r in recipients)
    if not recipients or total > max_total:
        raise RewardError("No eligible recipient or test budget exceeded")
    return {"recipient_count":len(recipients), "total_reward_sat":total,
            "max_total_sat":max_total, "recipients":recipients,
            "escrow_fixture_id":escrow.get("contract_hash"),
            "jury_fixture_id":terms["order"],
            "binding":("FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE" if binding_verified else
                       "INDEPENDENT_SYNTHETIC_FIXTURES_NOT_CRYPTOGRAPHICALLY_BOUND"),
            "receiver_model":"all distinct test invoices terminate on the single lab seller LND; not seven independent nodes"}


def local_docker_guard():
    # Environment can override the Docker context; do not touch remote daemons.
    if os.environ.get("DOCKER_CONTEXT") or os.environ.get("DOCKER_HOST"):
        raise RewardError("Unset DOCKER_CONTEXT and DOCKER_HOST before local test")
    endpoint = lab.run(["docker", "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"])
    if not (endpoint.startswith("unix:///") or endpoint.lower().startswith("npipe:////./pipe/")):
        raise RewardError("A local socket is required; remote Docker refused")


def btc_sats(value):
    try:
        x=Decimal(str(value))*100_000_000
        if not x.is_finite() or x<0 or x!=x.to_integral_value():
            raise RewardError("Bitcoin value is not a nonnegative integer sat amount")
        return strict_int(int(x),"Bitcoin output")
    except (InvalidOperation,ValueError,TypeError) as exc:
        raise RewardError("Invalid Bitcoin output amount") from exc


def rpc_uint(value,name):
    if isinstance(value,str) and re.fullmatch(r"[0-9]+",value):
        value=int(value)
    return strict_int(value,name)


def verify_settlement(escrow):
    if (escrow.get("network") != "regtest" or escrow.get("status") != "CONFIRMED"
            or strict_int(escrow.get("payout_confirmations"), "confirmations", 1) < 1):
        raise RewardError("A confirmed Regtest escrow report is required")
    funding, payout = escrow.get("funding_txid"), escrow.get("payout_txid")
    idx = strict_int(escrow.get("funding_vout"), "funding_vout", 0, 0xFFFFFFFF)
    if not hex64(funding) or not hex64(payout) or funding == payout:
        raise RewardError("Invalid settlement transaction IDs")
    tx = lab.data(lab.btc("getrawtransaction", payout, "true"))
    if tx.get("txid") != payout or int(tx.get("confirmations", 0)) < 1:
        raise RewardError("Payout is not confirmed on current local chain")
    if not any(v.get("txid") == funding and v.get("vout") == idx for v in tx.get("vin", [])):
        raise RewardError("Payout does not spend the reported funding outpoint")
    if (tx["vin"][0].get("txinwitness",[])[-1:] != [escrow.get("witness_script_hex")] or
        escrow.get("template_candidate_txids",{}).get(escrow.get("outcome"))!=payout):
        raise RewardError("Payout is not the committed authorized template")
    if any(v.get("coinbase") for v in tx.get("vin", [])) or len(tx.get("vin", []))!=1:
        raise RewardError("Not the expected one-input escrow settlement")
    funded=lab.data(lab.btc("getrawtransaction",funding,"true"))
    if funded.get("txid")!=funding or int(funded.get("confirmations",0))<1:
        raise RewardError("Funding transaction not confirmed")
    outputs=[v for v in funded.get("vout",[]) if v.get("n")==idx]
    amount=strict_int(escrow.get("amount_sat"),"principal",1)
    fee=strict_int(escrow.get("fee_sat"),"miner fee",1)
    if (len(outputs)!=1 or btc_sats(outputs[0].get("value"))!=amount+fee or
        outputs[0].get("scriptPubKey",{}).get("type")!="witness_v0_scripthash" or
        outputs[0].get("scriptPubKey",{}).get("hex")!=escrow.get("escrow_script_pub_key")):
        raise RewardError("Funding amount or script type mismatch")
    actual=[[btc_sats(v["value"]),v["scriptPubKey"]["hex"]] for v in tx.get("vout",[])]
    declared=escrow.get("payout_outputs")
    expected=escrow.get("manifest",{}).get("outcomes",{}).get(escrow.get("outcome"))
    if (not isinstance(declared,list) or actual!=[[v["sat"],v["script_pub_key"]] for v in declared]
        or actual!=expected or sum(v[0] for v in actual)!=amount):
        raise RewardError("Confirmed outputs do not match fixture allocation")
    return {"funding_txid": funding, "funding_vout": idx, "payout_txid": payout,
            "payout_confirmations": tx["confirmations"], "blockhash": tx.get("blockhash")}


def check_invoice(encoded, decoded, receiver, amount):
    if (not isinstance(encoded, str) or not encoded.lower().startswith("lnbcrt")
        or decoded.get("destination") != receiver
        or rpc_uint(decoded.get("num_satoshis"),"invoice amount") != amount
        or not hex64(decoded.get("payment_hash"))):
        raise RewardError("Invoice amount, destination, network or payment hash mismatch")
    return decoded["payment_hash"]


def verify_payment(payment_hash, amount, keys):
    receiver = lab.lnj("seller", "lookupinvoice", payment_hash)
    if receiver.get("state") != "SETTLED" or rpc_uint(receiver.get("amt_paid_sat"),"received amount") != amount:
        raise RewardError("Payment unconfirmed; never auto-retry")
    payments = lab.lnj("buyer", "listpayments").get("payments", [])
    matches = [p for p in payments if p.get("payment_hash") == payment_hash]
    if len(matches) != 1 or matches[0].get("status") != "SUCCEEDED":
        raise RewardError("Sender evidence missing/ambiguous; never auto-retry")
    payment = matches[0]
    fee_sat = rpc_uint(payment.get("fee_sat"),"sender fee")
    fee_msat = rpc_uint(payment.get("fee_msat"),"exact sender fee")
    if (rpc_uint(payment.get("value_sat"),"sender value")!=amount
            or fee_msat>100_000 or fee_sat!=fee_msat//1000):
        raise RewardError("Sender amount or exact fee limit mismatch")
    routes = [[h.get("pub_key") for h in a.get("route", {}).get("hops", [])]
              for a in payment.get("htlcs", []) if a.get("status") == "SUCCEEDED"]
    if not routes or any(r != [keys["router"], keys["seller"]] for r in routes):
        raise RewardError("Payment route not verified")
    return {"payment_hash": payment_hash, "amount_sat": amount,
            "receiver_state": "SETTLED", "sender_state": "SUCCEEDED",
            "fee_sat": payment.get("fee_sat"), "fee_msat": payment.get("fee_msat"), "routes": routes,
            "verified_at": now()}


# Upstream Bitcoin Core kernel/chainparams.cpp, canonical Regtest genesis.
REGTEST_GENESIS = "0f9188f13cb7b2c71f2a335e3a4fc328bf5beb436012afca590b1a11466e2206"
CLAIMS_SCHEMA = """CREATE TABLE reward_claims (
    chain_id TEXT NOT NULL,
    funding_txid TEXT NOT NULL,
    funding_vout INTEGER NOT NULL,
    payout_txid TEXT NOT NULL,
    plan_sha256 TEXT NOT NULL,
    reserved_at TEXT NOT NULL,
    owner_token TEXT NOT NULL UNIQUE,
    PRIMARY KEY (chain_id, funding_txid, funding_vout),
    UNIQUE (chain_id, payout_txid)
)"""
ATTEMPTS_SCHEMA = """CREATE TABLE reward_attempts (
    chain_id TEXT NOT NULL,
    funding_txid TEXT NOT NULL,
    funding_vout INTEGER NOT NULL,
    juror TEXT NOT NULL,
    payment_hash TEXT NOT NULL UNIQUE,
    amount_sat INTEGER NOT NULL CHECK (amount_sat > 0),
    reserved_at TEXT NOT NULL,
    confirmed_at TEXT,
    PRIMARY KEY (chain_id, funding_txid, funding_vout, juror),
    FOREIGN KEY (chain_id, funding_txid, funding_vout)
        REFERENCES reward_claims (chain_id, funding_txid, funding_vout)
)"""


def sync_directory(directory):
    # On POSIX, the rename/mkdir metadata must also survive process/device
    # restart. Windows uses SQLite EXTRA synchronization for the shared guard;
    # Python cannot portably fsync a directory handle on Windows.
    if os.name != "nt":
        fd = os.open(directory, os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)


def shared_ledger_path():
    """Same user account, even when GitHub is extracted to a new folder."""
    return Path.home().resolve() / ".satsisfactory" / "regtest-rewards-v2.sqlite3"


def chain_identity():
    info = lab.chain_info()
    if not isinstance(info, dict) or info.get("chain") != "regtest":
        raise RewardError("Canonical Regtest chain required")
    genesis = lab.btc("getblockhash", 0).strip()
    if genesis != REGTEST_GENESIS:
        raise RewardError("Unexpected Regtest genesis")
    return genesis


def payment_identity(chain_id, proof):
    funding, payout = proof.get("funding_txid"), proof.get("payout_txid")
    idx = strict_int(proof.get("funding_vout"), "funding outpoint", 0, 0xFFFFFFFF)
    if chain_id != REGTEST_GENESIS or not hex64(funding) or not hex64(payout) or funding == payout:
        raise RewardError("Invalid Regtest settlement identity")
    return chain_id, funding, idx


def plan_digest(reward_plan):
    return hashlib.sha256(json.dumps(reward_plan, sort_keys=True, separators=(",", ":"),
                                     ensure_ascii=False).encode("utf-8")).hexdigest()


@contextmanager
def shared_transaction(db_path, *, allow_initialize=False):
    """Durable, cross-process local claim; never fall back to a checkout ledger.

    A missing DB is initialized only by a new payout claim. A pre-existing
    empty/malformed DB, missing schema, lock or I/O failure is ambiguous and
    fails closed. This is a local laboratory guard, not security against
    malicious deletion, a different OS user, or already-running old code.
    """
    connection = None
    try:
        if db_path.parent.is_symlink() or db_path.is_symlink():
            raise RewardError("Shared reward ledger must not be a symlink")
        db_path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        existed = db_path.exists()
        if not existed and not allow_initialize:
            raise RewardError("Shared reward ledger missing; no payment")
        if existed and (not db_path.is_file() or db_path.stat().st_size == 0):
            raise RewardError("Shared reward ledger is empty or invalid; inspect without retry")
        connection = sqlite3.connect(str(db_path), timeout=10, isolation_level=None)
        connection.execute("PRAGMA foreign_keys=ON")
        if connection.execute("PRAGMA journal_mode=DELETE").fetchone() != ("delete",):
            raise RewardError("Shared reward ledger journal unavailable")
        connection.execute("PRAGMA synchronous=EXTRA")
        if connection.execute("PRAGMA synchronous").fetchone() != (3,):
            raise RewardError("Shared reward ledger synchronization unavailable")
        connection.execute("BEGIN IMMEDIATE")
        version = connection.execute("PRAGMA user_version").fetchone()[0]
        if version == 0 and not existed and allow_initialize:
            if connection.execute("SELECT COUNT(*) FROM sqlite_master").fetchone()[0]:
                raise RewardError("Unexpected shared reward ledger schema")
            connection.execute(CLAIMS_SCHEMA)
            connection.execute(ATTEMPTS_SCHEMA)
            connection.execute("PRAGMA user_version=1")
            version = 1
        schema = dict(connection.execute(
            "SELECT name, sql FROM sqlite_master WHERE type='table'"
        ).fetchall())
        if version != 1 or schema != {
            "reward_claims": CLAIMS_SCHEMA, "reward_attempts": ATTEMPTS_SCHEMA
        }:
            raise RewardError("Unexpected or incomplete shared reward ledger schema")
        if connection.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise RewardError("Shared reward ledger integrity check failed")
        if connection.execute("PRAGMA foreign_key_check").fetchall():
            raise RewardError("Shared reward ledger reference check failed")
        yield connection
        connection.execute("COMMIT")
        sync_directory(db_path.parent)
        if not existed:
            sync_directory(db_path.parent.parent)
    except sqlite3.IntegrityError as exc:
        raise RewardError("Reward claim or payment hash already reserved; inspect without retry") from exc
    except (sqlite3.Error, OSError) as exc:
        raise RewardError("Shared reward ledger unavailable or ambiguous; no payment") from exc
    finally:
        if connection is not None:
            try:
                if connection.in_transaction:
                    connection.rollback()
            finally:
                connection.close()


def reserve_shared_payout(db_path, chain_id, proof, digest):
    identity = payment_identity(chain_id, proof)
    if not hex64(digest):
        raise RewardError("Invalid reward plan digest")
    owner = secrets.token_hex(32)
    with shared_transaction(db_path, allow_initialize=True) as db:
        db.execute("INSERT INTO reward_claims VALUES (?, ?, ?, ?, ?, ?, ?)",
                   (*identity, proof["payout_txid"], digest, now(), owner))
    return owner


def reserve_shared_payment(db_path, chain_id, proof, owner, juror, payment_hash, amount):
    identity = payment_identity(chain_id, proof)
    strict_int(amount, "reward amount", 1, 150_000)
    if not hex64(owner) or not hex64(juror) or not hex64(payment_hash):
        raise RewardError("Invalid reward attempt identity")
    with shared_transaction(db_path) as db:
        if db.execute(
            "SELECT payout_txid, owner_token FROM reward_claims "
            "WHERE chain_id=? AND funding_txid=? AND funding_vout=?", identity
        ).fetchone() != (proof["payout_txid"], owner):
            raise RewardError("Shared reward claim is missing or does not match payout")
        db.execute("INSERT INTO reward_attempts VALUES (?, ?, ?, ?, ?, ?, ?, NULL)",
                   (*identity, juror, payment_hash, amount, now()))


def confirm_shared_payment(db_path, chain_id, proof, owner, juror, payment_hash, amount):
    identity = payment_identity(chain_id, proof)
    strict_int(amount, "reward amount", 1, 150_000)
    if not hex64(owner) or not hex64(juror) or not hex64(payment_hash):
        raise RewardError("Invalid reward confirmation identity")
    with shared_transaction(db_path) as db:
        matched = db.execute(
            "UPDATE reward_attempts SET confirmed_at=? "
            "WHERE chain_id=? AND funding_txid=? AND funding_vout=? AND juror=? "
            "AND payment_hash=? AND amount_sat=? AND confirmed_at IS NULL "
            "AND EXISTS (SELECT 1 FROM reward_claims WHERE chain_id=? "
            "AND funding_txid=? AND funding_vout=? AND payout_txid=? AND owner_token=?)",
            (now(), *identity, juror, payment_hash, amount, *identity, proof["payout_txid"], owner)
        )
        if matched.rowcount != 1:
            raise RewardError("Ambiguous shared payment confirmation; inspect without retry")


def validate_payment_plan(reward_plan):
    rows = reward_plan.get("recipients")
    if (not isinstance(rows, list) or not 1 <= len(rows) <= 10
            or strict_int(reward_plan.get("recipient_count"), "recipient count", 1, 10) != len(rows)
            or any(not isinstance(row, dict) or not hex64(row.get("test_pubkey")) for row in rows)):
        raise RewardError("Invalid reward recipients")
    if len({row["test_pubkey"] for row in rows}) != len(rows):
        raise RewardError("Duplicate reward recipient")
    total = sum(strict_int(row.get("amount_sat"), "reward amount", 1, 150_000) for row in rows)
    cap = strict_int(reward_plan.get("max_total_sat"), "reward cap", 1, 150_000)
    if total != strict_int(reward_plan.get("total_reward_sat"), "total rewards", 1, 150_000) or total > cap:
        raise RewardError("Invalid reward budget")


def reserve_once(ledger_root, payout):
    if not hex64(payout):
        raise RewardError("Invalid payout identifier")
    ledger_root.mkdir(parents=True, exist_ok=True)
    directory = ledger_root / payout
    try:
        directory.mkdir()
    except FileExistsError as exc:
        raise RewardError("This payout already has a reward attempt journal. Inspect it; no retry.") from exc
    sync_directory(ledger_root)
    sync_directory(ledger_root.parent)
    return directory


def spendable_channel(channels, peer):
    """Conservative route preflight; do not aggregate ambiguous channels."""
    if not isinstance(channels, list) or any(not isinstance(c, dict) for c in channels):
        raise RewardError("Invalid channel state")
    matching = [c for c in channels if c.get("remote_pubkey") == peer]
    if len(matching) != 1 or matching[0].get("active") is not True:
        raise RewardError("Expected one uniquely active payout-route channel")
    channel = matching[0]
    if channel.get("pending_htlcs") != [] or rpc_uint(channel.get("unsettled_balance"), "unsettled balance") != 0:
        raise RewardError("Channel has pending or ambiguous HTLC state; no payment")
    balance = rpc_uint(channel.get("local_balance"), "local balance")
    reserve = rpc_uint(channel.get("local_chan_reserve_sat"), "local reserve")
    capacity = rpc_uint(channel.get("capacity"), "capacity")
    if balance > capacity or reserve > capacity:
        raise RewardError("Invalid channel balance or reserve")
    return max(0, balance - reserve)


def pay_regtest(escrow, reward_plan, out, report, *, fresh_fixture=False):
    # Old generic reward invoices cannot be reliably mapped to payouts.
    # Only the trusted current-run orchestrators can attest a fresh payout
    # from their own newly executed escrow case; never a standalone report.
    if fresh_fixture is not True:
        raise RewardError("Historical escrow reward attempts are refused; run a fresh full Regtest fixture")
    if reward_plan.get("binding")!="FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE":
        raise RewardError("Linked synthetic jury required before any payment")
    validate_payment_plan(reward_plan)
    local_docker_guard()
    lab.preflight()
    net = lab.verify_runtime_network()
    genesis = chain_identity()
    proof = verify_settlement(escrow)
    # The canonical claim is committed before the old checkout-local marker or
    # any invoice. A legacy marker for this exact, verified payout still blocks
    # execution; its presence also leaves a shared claim in place. Historical
    # journals in different old checkout folders cannot be reconstructed here.
    db_path = shared_ledger_path()
    digest = plan_digest(reward_plan)
    local_ledger = ROOT / "results" / "rewards-ledger"
    legacy_marker = local_ledger / proof["payout_txid"]
    if legacy_marker.exists() or legacy_marker.is_symlink():
        reserve_shared_payout(db_path, genesis, proof, digest)
        raise RewardError("Legacy payout marker preserved in shared ledger; inspect without retry")
    keys = lab.topology()
    if not lab.active("buyer", keys["router"]) or not lab.active("router", keys["seller"]):
        raise RewardError("Run lab.py setup first")
    # Check reserve-adjusted outgoing liquidity and reject pending/ambiguous
    # channels. This preflight cannot guarantee capacity against a competing
    # unrelated payment; any uncertain result still permanently stops this payout.
    buyer_out = spendable_channel(lab.channels("buyer"), keys["router"])
    router_out = spendable_channel(lab.channels("router"), keys["seller"])
    needed = reward_plan["total_reward_sat"] + reward_plan["recipient_count"] * 100
    if min(buyer_out, router_out) < needed:
        raise RewardError("Insufficient test-channel liquidity; do not pay partial plan")
    owner = reserve_shared_payout(db_path, genesis, proof, digest)
    journal = None
    report.update({"settlement": proof, "network": "regtest", "status":"RESERVED",
                   "internal_network": net["Internal"], "started_at": now(),
                   "replay_guard": {"scope": "regtest-user-home-sqlite-v1+checkout-journal",
                                    "chain_id": genesis, "plan_sha256": digest},
                   "payments":[]})
    def persist():
        if journal is not None:
            write_report(journal, report)
        write_report(out, report)
    try:
        journal = reserve_once(local_ledger, proof["payout_txid"])
        report["before_channels"] = {n:lab.channels(n) for n in lab.NODES}
        persist()
        for i, rec in enumerate(reward_plan["recipients"]):
            amount = rec["amount_sat"]
            entry = {"synthetic_juror": rec["test_pubkey"], "amount_sat":amount,
                     "status":"INVOICE_PENDING", "attempted_at":now()}
            report["payments"].append(entry)
            persist()
            invoice = lab.lnj("seller", "addinvoice", f"--amt={amount}",
                              f"--memo=SatsIsfactory-regtest-{proof['payout_txid']}-{i}")["payment_request"]
            decoded = lab.lnj("buyer", "decodepayreq", invoice)
            payment_hash = check_invoice(invoice, decoded, keys["seller"], amount)
            if any(row.get("payment_hash")==payment_hash for row in report["payments"][:-1]):
                raise RewardError("Duplicate invoice hash in this reward run")
            entry.update({"status":"PAYMENT_ATTEMPT_RESERVED","payment_hash":payment_hash})
            persist()
            reserve_shared_payment(db_path, genesis, proof, owner, rec["test_pubkey"], payment_hash, amount)
            try:
                lab.ln("buyer", "payinvoice", "--force", "--fee_limit=100",
                       "--timeout=45s", "--json", invoice)
            except Exception:
                # The request might already have settled. Check original, never retry.
                entry["command_returned_exception"] = True
                persist()
            entry.update(verify_payment(payment_hash, amount, keys))
            confirm_shared_payment(db_path, genesis, proof, owner, rec["test_pubkey"], payment_hash, amount)
            entry["status"]="PASS"
            persist()
        report["after_channels"]={n:lab.channels(n) for n in lab.NODES}
        report["status"]="PASS_REGTEST_FIXTURE_PAYMENTS"
        report["finished_at"]=now()
        persist()
    except BaseException as exc:
        report["status"]="STOP_NO_RETRY"
        report["error_class"]=type(exc).__name__  # No raw stderr or secrets.
        report["finished_at"]=now()
        persist()
        raise


def load_linked_jury(escrow, supplied, allow_independent, verify_saved):
    link=escrow.get("linked_jury")
    if link is not None:
        proof=verify_saved(escrow)
        if proof.get("synthetic_jury_links")!="PASS":
            raise RewardError("Saved escrow jury-key link failed")
        embedded=link["fixture_transcript"]
        if supplied is not None and supplied!=embedded:
            raise RewardError("Supplied jury report is not the embedded signed contract's jury")
        return embedded, True
    if not allow_independent or supplied is None:
        raise RewardError("Require escrow built with --link-jury; independent fixture only for explicit offline analysis")
    return supplied, False


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--escrow-report", type=Path, required=True)
    parser.add_argument("--jury-report", type=Path, help="Optional same embedded linked jury transcript")
    parser.add_argument("--allow-independent-fixtures",action="store_true",
                        help="Offline analytic comparison only; never permits Regtest payment")
    parser.add_argument("--mode", choices=["offline","regtest"], default="offline")
    parser.add_argument("--yes-regtest", action="store_true")
    parser.add_argument("--max-total-sat", type=int, default=100_000)
    parser.add_argument("--out", required=True, help="Unique short name under results/")
    args=parser.parse_args()
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}",args.out):
        parser.error("--out must be a short unique name")
    if args.mode=="regtest":
        parser.error("Standalone historical reward payment refused; use a new full Regtest fixture run. Offline plans remain available.")
    out=ROOT/"results"/args.out
    out.mkdir(parents=True,exist_ok=False)
    report={"schema":"cypherlab-rewards-v2","mode":args.mode,"started_at":now(),
            "network":"offline","status":"NOT_TESTED",
            "synthetic_only":True,"production_ready":False}
    write_report(out,report)
    try:
        from jury_v2 import verify_report
        from escrow_v2 import verify_saved_report
        escrow=read_json(args.escrow_report)
        jury,link=load_linked_jury(escrow,read_json(args.jury_report) if args.jury_report else None,
                                   args.allow_independent_fixtures,verify_saved_report)
        verified=verify_report(jury)
        reward_plan=plan(escrow,jury,verified,args.max_total_sat,binding_verified=link)
        report["plan"]=reward_plan
        report["status"]="PASS_OFFLINE_PLAN_ONLY"
        report["finished_at"]=now()
        write_report(out,report)
        print(f"{report['status']}: {out / 'report.json'}")
        return 0
    except Exception as exc:
        if report["status"]!="STOP_NO_RETRY":
            report.update({"status":"FAIL_NO_RETRY","error_class":type(exc).__name__,"finished_at":now()})
            if isinstance(exc, RewardError):
                report["error"]=str(exc)
            write_report(out,report)
        print(f"STOP: {type(exc).__name__}. Inspect report.json; don't retry automatically.")
        return 1


if __name__=="__main__":
    sys.exit(main())
