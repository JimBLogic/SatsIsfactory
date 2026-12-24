#!/usr/bin/env python3
"""Regtest-only experiment: Rust constructs/signs, Python drives isolated Core/LND.
No real wallet input, no remote Docker, no public network, no automatic retries.
"""
from __future__ import annotations

import argparse
import copy
from collections import Counter
import datetime as dt
from functools import lru_cache
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import uuid

if __package__:
    from . import escrow_v2 as escrow, jury_v2 as jury, lab, rewards_v2 as rewards
else:
    import escrow_v2 as escrow
    import jury_v2 as jury
    import lab
    import rewards_v2 as rewards

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "rust-core"
BINARY = CRATE / "target" / "release" / ("satsisfactory-core.exe" if os.name == "nt" else "satsisfactory-core")
CALLS = Counter()
CASES = [(7, 100_000, x) for x in escrow.SCENARIOS] + [(10, 100_000_000, x) for x in ("seller-win", "no-quorum")]
OFFLINE_CASES = [(n, a, x) for n, a in ((7, 100_000), (10, 100_000_000)) for x in escrow.SCENARIOS]


def native(command, request):
    p = subprocess.run([str(BINARY), command], input=jury.canonical(request), cwd=CRATE,
                       capture_output=True, text=True, timeout=15, check=False)
    # Never echo the request, private fixture key or subprocess output on error.
    escrow.check(p.returncode == 0, f"Rust rejected {command}")
    result = json.loads(p.stdout)
    CALLS[command] += 1
    return result


def rejected_native(command, request):
    p = subprocess.run([str(BINARY), command], input=jury.canonical(request), cwd=CRATE,
                       capture_output=True, text=True, timeout=15, check=False)
    escrow.check(p.returncode != 0 and not p.stdout.strip(), "Rust accepted a forged fixture")


def rust(action, **data):
    result = native("regtest-fixture", {"network": "OFFLINE_SYNTHETIC", "action": action, "data": data})
    CALLS[action] += 1
    return result


def build_script(commitment, coop, templates, recovery, jurors, quorum, delay):
    r = rust("script", commitment=commitment.hex(), cooperative_keys=[k.hex() for k in coop],
             template_keys=[k.hex() for k in templates], recovery_keys=[k.hex() for k in recovery],
             jury_keys=[k.hex() for k in jurors], quorum=quorum, delay=delay)
    result = bytes.fromhex(r["script"])
    expected = escrow.build_script(commitment, coop, templates, recovery, jurors, quorum, delay)
    escrow.check(result == expected and r["script_pub_key"] == (b"\x00\x20" + escrow.sha256(expected)).hex(),
                 "Rust/Python script mismatch")
    return result


class RustSpend(escrow.Spend):
    def data(self):
        return {"txid": self.txid, "vout": self.vout, "sequence": self.sequence,
                "outputs": [[a, s.hex()] for a, s in self.outputs]}

    @lru_cache(maxsize=256)
    def txid_hex(self):
        r = rust("tx", **self.data())
        escrow.check(r["stripped"] == escrow.Spend.stripped(self).hex() and
                     r["txid"] == escrow.Spend.txid_hex(self), "Rust/Python txid mismatch")
        return r["txid"]

    @lru_cache(maxsize=256)
    def digest(self, amount, script):
        r = rust("digest", tx=self.data(), amount=amount, script=script.hex())
        result = bytes.fromhex(r["digest"])
        escrow.check(result == escrow.Spend.digest(self, amount, script), "Rust/Python BIP143 mismatch")
        return result

    def wire(self, stack, script):
        r = rust("wire", tx=self.data(), script=script.hex(), stack=[x.hex() for x in stack])
        raw = bytes.fromhex(r["raw"])
        escrow.check(raw == escrow.Spend.wire(self, stack, script) and r["txid"] == self.txid_hex(),
                     "Rust/Python witness mismatch")
        return raw


class RustContract(escrow.Contract):
    spend_type = RustSpend
    build_script_impl = staticmethod(build_script)

    def __init__(self, *args, **kwargs):
        escrow.check(escrow.BACKEND == "coincurve", "pinned synthetic key generator required")
        super().__init__(*args, **kwargs)
        escrow.check(self.linked_jury is not None, "linked synthetic jury required")
        linked = self.linked_jury
        r = native("verify-synthetic-links", {"report": linked["fixture_transcript"],
                    "links": linked["prefunding_bundle"]["key_links"]})
        escrow.check(r["chain_keys"] == self.manifest["jury_keys"] and
                     r["result"] == linked["fixture_transcript"]["result"],
                     "Rust/Python signed jury key link mismatch")

    def signature(self, key, tx):
        # Only disposable keys generated inside this isolated test constructor.
        # The key travels via stdin, never argv, stdout, logs or files.
        r = rust("sign", tx=tx.data(), amount=self.funded, script=self.script.hex(),
                 fixture_secret=key.secret.hex())
        sig = bytes.fromhex(r["signature"])
        escrow.check(escrow.verify(escrow.pubkey(key), sig, tx.digest(self.funded, self.script)),
                     "Rust signature failed Python independent check")
        return sig

    def evidence(self):
        return {**super().evidence(), "settlement_engine": "RUST_BITCOIN_FIXTURE",
                "rust_binary_sha256": hashlib.sha256(BINARY.read_bytes()).hexdigest(),
                "rust_signed_links": "PASS", "rust_calls_so_far": dict(CALLS)}


def run_case(parent, size, amount, scenario, mode):
    CALLS.clear()
    RustSpend.txid_hex.cache_clear()
    RustSpend.digest.cache_clear()
    name = f"{mode}-{size}-{scenario}"
    parent.joinpath(name).mkdir(exist_ok=False)
    path = parent / name / "report.json"
    args = argparse.Namespace(amount_sat=amount, fee_sat=2_000, jury=size,
                              delay_blocks=6, link_jury=True, scenario=scenario)
    report = {"schema": "cypherlab-escrow-v2", "network": mode, "status": "NOT_STARTED",
              "scenario": scenario, "amount_sat": amount, "fee_sat": 2_000,
              "jury_size": size, "quorum": escrow.QUORUMS[size], "delay_blocks": 6,
              "synthetic_only": True, "crypto_backend": "rust-bitcoin/libsecp256k1",
              "settlement_engine": "RUST_BITCOIN_FIXTURE", "production_ready": False}
    escrow.record(path, report)
    try:
        if mode == "regtest":
            escrow.regtest(args, report, path, contract_factory=RustContract)
            escrow.check(report["status"] == "CONFIRMED", "Core settlement not confirmed")
        else:
            escrow.offline(args, report, contract_factory=RustContract)
            escrow.check(report["status"] == "OFFLINE_SIGNATURES_ONLY", "offline result")
            linked = report["linked_jury"]
            original = {"report": linked["fixture_transcript"], "links": linked["prefunding_bundle"]["key_links"]}
            for mutation in ("bad-ecdsa", "bad-schnorr", "reordered", "duplicate-key", "other-case"):
                bad = copy.deepcopy(original)
                if mutation == "bad-ecdsa":
                    bad["links"][0]["ecdsa_sig_hex"] = "00"*64
                elif mutation == "bad-schnorr":
                    bad["links"][0]["event"]["sig"] = "00"*64
                elif mutation == "reordered":
                    bad["links"].reverse()
                elif mutation == "duplicate-key":
                    bad["links"][1]["onchain_pub"] = bad["links"][0]["onchain_pub"]
                else:
                    bad["report"]["terms"]["evidence_hash"] = "00"*32
                rejected_native("verify-synthetic-links", bad)
            report["negative_rust_key_link_checks"] = 5
        escrow.check(all(CALLS[c] > 0 for c in ("script", "tx", "digest", "sign", "wire", "verify-synthetic-links")),
                     "Rust execution evidence missing")
        report["rust_calls"] = dict(CALLS)
        escrow.record(path, report)
        print(f"{name}: {report['status']} | Rust signs {CALLS['sign']}", flush=True)
        return path, report
    except Exception as exc:
        # Preserve evidence before/after any uncertain broadcast. Never auto-retry.
        report.update(status="FAILED_OR_UNCERTAIN_DO_NOT_RETRY", failure_class=type(exc).__name__,
                      rust_calls=dict(CALLS))
        if isinstance(exc, escrow.EscrowError):
            report["failure_reason"] = str(exc)[:200]
        escrow.record(path, report)
        raise


def lab_error_detail(exc):
    """Useful local diagnostic without copying raw credentials, tx IDs or invoices."""
    value = str(exc)
    value = re.sub(r"(?i)(rpcpassword|rpcpass|macaroon|authorization|token|password|secret|private_key)(?:[=:]\s*|\s+)[^\s,;]+", r"\1=<redacted>", value)
    value = re.sub(r"(?i)\b(?:lnbcrt|lnbc|lntb|nsec1)[a-z0-9]+", "<redacted-invoice-or-key>", value)
    value = re.sub(r"(?i)\b[a-f0-9]{32,}\b", "<redacted-hex>", value)
    value = " ".join(value.split())
    return value[:400]


def ready_for_regtest(mark_stage):
    mark_stage("docker_start")
    lab.up()
    mark_stage("docker_network_check")
    lab.preflight()
    lab.verify_runtime_network()
    mark_stage("bitcoin_chain_check")
    lab.chain_info()
    lab.miner_wallet()
    blocks = lab.chain_info()["blocks"]
    if blocks < 105:
        mark_stage("bitcoin_maturity")
        lab.mine(105 - blocks)


def doctor():
    """Read-only; never starts services, opens wallets/channels or pays invoices."""
    result = {"network": "UNKNOWN", "status": "IN_PROGRESS", "nodes": {}}
    stage = "docker_config"
    try:
        lab.preflight()
        stage = "docker_network"
        net = lab.verify_runtime_network()
        result["internal_network"] = net.get("Internal") is True
        stage = "bitcoin_chain"
        chain = lab.chain_info()
        result.update(network=chain["chain"], blocks=chain["blocks"])
        for node in lab.NODES:
            stage = "lnd_info_" + node
            info = lab.node_info(node)
            channels = lab.channels(node)
            result["nodes"][node] = {
                "version": info.get("version"), "synced": info.get("synced_to_chain"),
                "channels": len(channels), "active_channels": sum(bool(c.get("active")) for c in channels),
                "outbound_sats": sum(int(c.get("local_balance", 0)) for c in channels if c.get("active")),
            }
        stage = "lnd_topology"
        keys = lab.topology()
        result["expected_channels_active"] = (
            lab.active("buyer",keys["router"]) and lab.active("router",keys["seller"]))
        if result["expected_channels_active"]:
            stage = "lnd_route_probe"
            try:
                result["route_available"] = bool(lab.lnj("buyer","queryroutes",keys["seller"],lab.AMOUNT).get("routes"))
            except lab.LabError as exc:
                result["route_available"] = False
                result["route_detail"] = lab_error_detail(exc)
        else:
            result["route_available"] = False
        result["status"] = "PASS" if result["route_available"] and all(n["synced"] for n in result["nodes"].values()) else "DEGRADED"
    except Exception as exc:
        result.update(status="FAIL", stage=stage, error_class=type(exc).__name__)
        if isinstance(exc, lab.LabError):
            result["failure_reason"] = lab_error_detail(exc)
    print(json.dumps(result, indent=2))
    return int(result["status"] != "PASS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--doctor", action="store_true", help="read-only local Docker/Bitcoin/LND diagnostic; no mutations")
    parser.add_argument("--regtest", action="store_true", help="explicit local Docker Regtest chain changes")
    parser.add_argument("--rewards", action="store_true", help="one real Regtest LND reward group after the first confirmed 5/7 seller outcome")
    args = parser.parse_args()
    if args.doctor:
        if args.regtest or args.rewards:
            parser.error("--doctor cannot be combined with a mutating run")
        return doctor()
    if args.rewards and not args.regtest:
        parser.error("--rewards requires --regtest")
    if not BINARY.is_file():
        parser.error("build the release Rust binary first using the Windows launcher")
    results_root = ROOT / "results"
    results_root.mkdir(exist_ok=True)
    if results_root.resolve() != results_root.absolute():
        parser.error("results directory must not be a symlink")
    out = results_root / ("rust-regtest-" + dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8])
    out.mkdir(parents=True, exist_ok=False)
    cases = []
    paths = [ROOT / "scripts" / p for p in ("rust_regtest.py", "escrow_v2.py", "jury_v2.py", "lab.py", "rewards_v2.py", "run_rust_parity.py")]
    paths += [ROOT / "compose.yaml", ROOT / "Run-SatsIsfactory-Rust-Regtest.cmd", CRATE / "Cargo.toml", CRATE / "Cargo.lock", *sorted((CRATE / "src").glob("*.rs"))]
    fingerprints = {p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths if p.is_file()}
    summary = {"source_sha256": fingerprints, "network": "OFFLINE_SYNTHETIC", "status": "IN_PROGRESS", "regtest": "NOT_TESTED",
               "lightning": "NOT_TESTED", "stage": "offline_gate", "rust_binary_sha256": hashlib.sha256(BINARY.read_bytes()).hexdigest(),
               "real_funds": False, "cases": cases}
    def save():
        mempool_checks = [v for c in cases for v in c.get("core_checks", {}).values() if isinstance(v, dict)]
        summary["counts"] = {
            "offline_cases_passed": sum(c["status"] == "OFFLINE_SIGNATURES_ONLY" for c in cases),
            "negative_key_link_checks": sum(c.get("negative_key_link_checks", 0) for c in cases),
            "confirmed_settlements": sum(c["status"] == "CONFIRMED" for c in cases),
            "core_rejections_verified": sum(v.get("expected") is False and v.get("result") == "PASS" for v in mempool_checks),
            "core_acceptances_verified": sum(v.get("expected") is True and v.get("result") == "PASS" for v in mempool_checks),
            "lightning_payments_confirmed": sum(c.get("payment_count", 0) for c in cases),
        }
        escrow.record(out / "summary.json", summary)
        (out / "report.md").write_text(
            "# Rust Regtest fixture\n\n"
            f"Status: {summary['status']} | Regtest: {summary['regtest']} | Lightning: {summary['lightning']}\n"
            f"Stage: {summary['stage']} | {summary.get('error_class', '')} {summary.get('failure_reason', '')}\n\n"
            "Rust builds witness scripts, transactions, BIP143 digests, signatures and witnesses. Python remains the fixture generator/reference and RPC driver. No real funds.\n\n"
            + "\n".join(f"- {k}: {v}" for k,v in summary["counts"].items())+"\n\n"
            + "\n".join(f"- {c['name']}: {c['status']}" for c in cases)+"\n", encoding="utf-8")
    def mark_stage(stage):
        summary["stage"] = stage
        print(f"Stage: {stage}", flush=True)
        save()
    save()
    # Protect against accidentally running two copies in this checkout. On
    # uncertain failure retain the directory; the user must inspect the run.
    lock = ROOT / "results" / ".rust-regtest-running"
    owns_lock = False
    settlement_attempted = False
    try:
        if args.regtest:
            lock.mkdir(exist_ok=False)
            owns_lock = True
        print("Offline Rust/Core serialization and dual-key parity gate...", flush=True)
        for size, amount, scenario in OFFLINE_CASES:
            path, report = run_case(out, size, amount, scenario, "offline")
            cases.append({"name": path.parent.name, "status": report["status"], "rust_calls": report["rust_calls"],
                          "negative_key_link_checks": report["negative_rust_key_link_checks"]})
            save()
        if args.regtest:
            print("Starting the isolated Bitcoin Core and LND containers...", flush=True)
            ready_for_regtest(mark_stage)
            summary["network"] = "regtest"
            summary["regtest"] = "IN_PROGRESS"
            save()
            reward_source = None
            for size, amount, scenario in CASES:
                mark_stage(f"bitcoin_settlement_{size}_{scenario}")
                settlement_attempted = True
                path, report = run_case(out, size, amount, scenario, "regtest")
                cases.append({"name": path.parent.name, "status": report["status"],
                              "funding_txid": report["funding_txid"], "payout_txid": report["payout_txid"],
                              "payout_confirmations": report["payout_confirmations"], "rust_calls": report["rust_calls"],
                              "core_checks": report["checks"]})
                save()
                if size == 7 and scenario == "seller-win":
                    reward_source = report
            summary["regtest"] = "PASS"
            mark_stage("bitcoin_settlements_complete")
            if args.rewards:
                summary["lightning"] = "IN_PROGRESS"
                mark_stage("lightning_setup")
                lab.setup()
                mark_stage("lightning_reward_validation")
                escrow.check(reward_source is not None, "no confirmed eligible reward source")
                # The existing LND path independently re-verifies the same actual
                # payout, key binding, invoice hashes and confirmed two-hop payments.
                jury_report, bound = rewards.load_linked_jury(reward_source, None, False, escrow.verify_saved_report)
                verified = jury.verify_report(jury_report)
                plan = rewards.plan(reward_source, jury_report, verified, 100_000, binding_verified=bound)
                reward_out = out / "rewards"
                reward_out.mkdir()
                rr = {"schema":"cypherlab-rewards-v2","mode":"regtest","status":"NOT_TESTED","plan":plan,
                      "synthetic_only":True,"production_ready":False}
                rewards.write_report(reward_out, rr)
                mark_stage("lightning_reward_payment")
                rewards.pay_regtest(reward_source, plan, reward_out, rr, fresh_fixture=True)
                escrow.check(rr["status"] == "PASS_REGTEST_FIXTURE_PAYMENTS", "reward run unconfirmed")
                summary["lightning"] = "PASS"
                cases.append({"name":"rewards","status":rr["status"],"payment_count":len(rr["payments"])})
        summary["status"] = "PASS"
        summary["stage"] = "complete"
    except Exception as exc:
        summary["status"] = "STOP_NO_RETRY"
        summary["error_class"] = type(exc).__name__
        if isinstance(exc, (lab.LabError, rewards.RewardError, escrow.EscrowError)):
            summary["failure_reason"] = lab_error_detail(exc)
        elif isinstance(exc, FileExistsError) and args.regtest and not owns_lock:
            summary["failure_reason"] = "Existing run lock. Inspect the prior report before removing it."
        if summary["regtest"] == "IN_PROGRESS":
            summary["regtest"] = "FAILED_OR_UNCERTAIN"
        if summary["lightning"] == "IN_PROGRESS":
            summary["lightning"] = "FAILED_OR_UNCERTAIN"
        print(f"STOP at {summary['stage']}: {type(exc).__name__}: {summary.get('failure_reason', 'inspect report')}. Never auto-retry settlements.", file=sys.stderr)
    finally:
        # Before the first escrow case (and hence any settlement or reward),
        # failure can safely release this launcher's own lock; no funds moved.
        # After any attempted settlement, keep a failed-run lock for review.
        if owns_lock and (summary["status"] == "PASS" or not settlement_attempted):
            lock.rmdir()
        summary["lock_retained"] = owns_lock and lock.exists()
        save()
        print(f"Report: {out.relative_to(ROOT)}", flush=True)
    return int(summary["status"] != "PASS")


if __name__ == "__main__":
    sys.exit(main())
