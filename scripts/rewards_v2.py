#!/usr/bin/env python3
"""Regtest-only LN remuneration; fixed linked jury fixture, one test receiver node."""
from __future__ import annotations

import argparse
import json
import os
import re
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
    idx = strict_int(escrow.get("funding_vout"), "funding_vout")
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
    matches = [p for p in payments if p.get("payment_hash") == payment_hash
               and p.get("status") == "SUCCEEDED"]
    if len(matches) != 1:
        raise RewardError("Sender evidence missing/ambiguous; never auto-retry")
    payment = matches[0]
    if rpc_uint(payment.get("value_sat"),"sender value")!=amount or rpc_uint(payment.get("fee_sat"),"sender fee")>100:
        raise RewardError("Sender amount or fee limit mismatch")
    routes = [[h.get("pub_key") for h in a.get("route", {}).get("hops", [])]
              for a in payment.get("htlcs", []) if a.get("status") == "SUCCEEDED"]
    if not routes or any(r != [keys["router"], keys["seller"]] for r in routes):
        raise RewardError("Payment route not verified")
    return {"payment_hash": payment_hash, "amount_sat": amount,
            "receiver_state": "SETTLED", "sender_state": "SUCCEEDED",
            "fee_sat": payment.get("fee_sat"), "routes": routes,
            "verified_at": now()}


def reserve_once(ledger_root, payout):
    if not hex64(payout):
        raise RewardError("Invalid payout identifier")
    ledger_root.mkdir(parents=True, exist_ok=True)
    directory = ledger_root / payout
    try:
        directory.mkdir()
    except FileExistsError as exc:
        raise RewardError("This payout already has a reward attempt journal. Inspect it; no retry.") from exc
    return directory


def pay_regtest(escrow, reward_plan, out, report):
    if reward_plan.get("binding")!="FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE":
        raise RewardError("Linked synthetic jury required before any payment")
    local_docker_guard()
    lab.preflight()
    net = lab.verify_runtime_network()
    lab.chain_info()
    keys = lab.topology()
    if not lab.active("buyer", keys["router"]) or not lab.active("router", keys["seller"]):
        raise RewardError("Run lab.py setup first")
    proof = verify_settlement(escrow)
    # Check spendable outgoing liquidity plus bounded fee allowance before any invoice.
    buyer_channels = lab.channels("buyer")
    router_channels = lab.channels("router")
    buyer_out = sum(int(c.get("local_balance", 0)) for c in buyer_channels
                    if c.get("remote_pubkey") == keys["router"] and c.get("active"))
    router_out = sum(int(c.get("local_balance", 0)) for c in router_channels
                    if c.get("remote_pubkey") == keys["seller"] and c.get("active"))
    needed = reward_plan["total_reward_sat"] + reward_plan["recipient_count"] * 100
    if min(buyer_out, router_out) < needed:
        raise RewardError("Insufficient test-channel liquidity; do not pay partial plan")
    journal = reserve_once(ROOT/"results"/"rewards-ledger", proof["payout_txid"])
    report.update({"settlement": proof, "network": "regtest", "status":"RESERVED",
                   "internal_network": net["Internal"], "started_at": now(),
                   "before_channels": {n:lab.channels(n) for n in lab.NODES},"payments":[]})
    def persist():
        write_report(journal, report)
        write_report(out, report)
    persist()
    try:
        for i, rec in enumerate(reward_plan["recipients"]):
            amount = rec["amount_sat"]
            entry = {"synthetic_juror": rec["test_pubkey"], "amount_sat":amount,
                     "status":"INVOICE_PENDING", "attempted_at":now()}
            report["payments"].append(entry)
            persist()
            invoice = lab.lnj("seller", "addinvoice", f"--amt={amount}",
                              f"--memo=CypherLab-reward-v2-{i}")["payment_request"]
            decoded = lab.lnj("buyer", "decodepayreq", invoice)
            payment_hash = check_invoice(invoice, decoded, keys["seller"], amount)
            if any(row.get("payment_hash")==payment_hash for row in report["payments"][:-1]):
                raise RewardError("Duplicate invoice hash in this reward run")
            entry.update({"status":"PAYMENT_ATTEMPT_RESERVED","payment_hash":payment_hash})
            persist()
            try:
                lab.ln("buyer", "payinvoice", "--force", "--fee_limit=100",
                       "--timeout=45s", "--json", invoice)
            except Exception:
                # The request might already have settled. Check original, never retry.
                entry["command_returned_exception"] = True
                persist()
            entry.update(verify_payment(payment_hash, amount, keys))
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
    if args.mode=="regtest" and (not args.yes_regtest or args.allow_independent_fixtures):
        parser.error("Regtest requires --yes-regtest and a linked fixture; never any real funds")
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
        if args.mode=="offline":
            report["status"]="PASS_OFFLINE_PLAN_ONLY"
            report["finished_at"]=now()
            write_report(out,report)
        else:
            pay_regtest(escrow,reward_plan,out,report)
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
