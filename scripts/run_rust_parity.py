#!/usr/bin/env python3
"""Regtest-only research: run Rust checks and compare with Python v2 oracles.

No Docker, network services, signing of real transactions, or payment calls.
The only signatures are local ephemeral jury fixtures verified by Python.
Reports contain aggregate outcomes and case labels, never keys or transcripts.
"""
from __future__ import annotations

import datetime as dt
from fractions import Fraction
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import uuid

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from scripts import economics_v2 as econ, escrow_v2 as escrow, jury_v2 as jury

CRATE = ROOT / "rust-core"
LIMIT = 21_000_000 * 100_000_000
THRESHOLD = 100_000_000
OUTCOMES = ("seller_100", "buyer_100", "seller_70")
ENV = dict(os.environ, CARGO_TARGET_DIR=str(CRATE / "target"), CARGO_NET_OFFLINE="true")
checks: list[dict] = []


def record(label, ok):
    checks.append({"case": label, "status": "PASS" if ok else "FAIL"})
    if not ok:
        print(f"FAIL {label}", flush=True)


def cargo(label, *args):
    print(f"{label}...", flush=True)
    p = subprocess.run(["cargo", *args], cwd=CRATE, env=ENV, capture_output=True,
                       text=True, timeout=180, check=False)
    record(label, p.returncode == 0)
    # Cargo output is printed locally for troubleshooting, not exported.
    if p.returncode != 0:
        print(p.stdout, p.stderr, file=sys.stderr)
    return p.returncode == 0


def rust(*args):
    binary = CRATE / "target" / "release" / ("satsisfactory-core.exe" if os.name == "nt" else "satsisfactory-core")
    return subprocess.run([str(binary), *map(str, args)], cwd=CRATE, env=ENV,
                          capture_output=True, text=True, timeout=10, check=False)


def equal(label, expected, *args):
    p = rust(*args)
    record(label, p.returncode == 0 and p.stdout.strip() == expected)


def rejected(label, *args):
    p = rust(*args)
    record(label, p.returncode != 0 and not p.stdout.strip())


def main():
    report_dir = ROOT / "results" / ("rust-parity-" + dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8])
    report_dir.mkdir(parents=True, exist_ok=False)
    versions = {}
    try:
        if not shutil.which("cargo") or not shutil.which("rustc"):
            raise RuntimeError("Rust toolchain unavailable; install Rust from https://rustup.rs/")
        for name in ("cargo", "rustc"):
            versions[name] = subprocess.check_output([name, "--version"], cwd=CRATE,
                                                      env=ENV, text=True, timeout=10).strip()
        good = [
            cargo("rustfmt", "fmt", "--check"),
            cargo("rust-debug-tests", "test", "--locked", "--offline"),
            cargo("rust-release-tests", "test", "--release", "--locked", "--offline"),
            cargo("clippy", "clippy", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"),
            cargo("rust-release-build", "build", "--release", "--locked", "--offline"),
        ]
        if not all(good):
            raise RuntimeError("Rust build/test prerequisites failed")
        print("Comparing exact monetary and policy boundaries...", flush=True)
        rng = random.Random(20261223)
        amounts = list(dict.fromkeys([1, 2, 3, 9, 10, 9_999, 10_000, THRESHOLD-1, THRESHOLD,
                                     THRESHOLD+1, 50_000_003, 1_000_000_000, LIMIT,
                                     *econ.AMOUNTS, *(rng.randrange(1, LIMIT+1) for _ in range(128))]))
        for i, amount in enumerate(amounts):
            equal(f"policy-{i}", "\t".join(map(str, jury.rules(amount))), "policy", amount)
            expected = jury.outcome_amounts(amount)
            for o in OUTCOMES:
                shares = expected[o]
                equal(f"shares-{i}-{o}", f"{shares['buyer_sat']}\t{shares['seller_sat']}", "shares", amount, o)
            for numerator, denominator in ((0, 1), (2, 10_000), (1, 10_000), (1, 3), (3, 7), (10_000, 10_000)):
                fee = econ.cost_sat(amount, Fraction(numerator * 10_000, denominator))
                equal(f"fee-{i}-{numerator}-{denominator}", str(fee), "fee", amount, numerator, denominator)
        print("Comparing standalone escrow parameters and actual template amounts...", flush=True)
        spks = [b"\x00\x14" + bytes([i])*20 for i in (1,2,3)]
        for amount in (10_000, 10_001, 50_000_003, THRESHOLD-1, THRESHOLD, 1_000_000_000):
            for size in (7, 10):
                for delay in (2, 144):
                    fee = min(100_000, amount // 5)
                    c = escrow.Contract(amount, fee, size, delay, *spks)
                    partial, recovery = c.outcomes["partial"], c.outcomes["recovery"]
                    expected = "\t".join(map(str,[amount+fee,c.m,partial[1][0],partial[0][0],recovery[1][0],recovery[0][0]]))
                    equal(f"escrow-{amount}-{size}-{delay}",expected,"escrow",amount,fee,size,delay)
        for i, params in enumerate(((9_999,1000,7,2),(10_000,999,7,2),(10_000,2001,7,2),
                                    (10_000,1000,5,2),(10_000,1000,7,1),(10_000,1000,7,145),
                                    (1_000_000_001,1000,7,2),(1_000_000,100001,7,2))):
            try:
                escrow.valid_params(*params)
            except escrow.EscrowError:
                rejected(f"escrow-invalid-{i}","escrow",*params)
            else:
                record(f"escrow-invalid-{i}",False)
        for i, amount in enumerate((0,-1,LIMIT+1,"1.0","true","18446744073709551616")):
            rejected(f"invalid-amount-{i}","policy",amount)
        rejected("fee-denominator-zero","fee",100,1,0)
        rejected("fee-over-100-percent","fee",100,2,1)
        # Exact selected active jury is independently cryptographically verified
        # by the unchanged Python oracle before projecting to anonymous slots.
        print("Verifying signed Python transcripts and comparing Rust tallies...", flush=True)
        for amount in (50_000_003, THRESHOLD, THRESHOLD+1):
            for scenario in ("seller","buyer","partial","no-quorum","split","equivocation"):
                report = jury.demo(scenario, amount)
                verified = jury.verify_report(report)
                policy = report["policy"]
                selected = report["panel"]["selected"]
                args = [f"{selected.index(v['event']['pubkey'])}:{jury.payload_of(v['event'])['outcome']}:{v['event']['created_at']}:{v['observed_at']}"
                        for v in report["votes"]]
                expected = "\t".join(map(str,[
                    verified["verdict"] or "none", *(verified["vote_counts"][o] for o in OUTCOMES),
                    len(verified["completed_jurors"]),len(verified["equivocator_keys"]),len(verified["not_completed"]),
                    verified["total_compensation_sat_modelled"]]))
                equal(f"signed-jury-{amount}-{scenario}",expected,"tally-fixture",amount,
                      policy["fee_per_completed_sat_modelled"],policy["vote_open"],policy["vote_deadline"],
                      report["finalized_at"],*args)
        for i, args in enumerate(((100, 1, 10, 20, 19), (100, 1, 10, 20, 20,"7:seller_100:10:10"),
                                   (100, 1, 10, 20, 20,"0:seller_100:9:10"),
                                   (100, 1, 10, 20, 20,"0:seller_100:12:11"),
                                   (100, 1, 10, 20, 20,"0:seller_100:20:20"),
                                   (100, 1, 10, 20, 20,"0:seller_100:10:12","1:buyer_100:10:11"))):
            rejected(f"invalid-tally-{i}","tally-fixture",*args)
        # Deliberate hardening: aggregate compensation cannot exceed MAX_MONEY,
        # even though Python's hypothetical policy accepts arbitrary integers.
        rejected("aggregate-money-supply-limit","tally-fixture",LIMIT,LIMIT,10,20,20)
    except Exception as exc:
        # Never serialize messages that might contain paths or fixture data.
        record("harness-" + type(exc).__name__, False)
        print(f"Stopped: {type(exc).__name__}. Check local console.", file=sys.stderr)
    passed = sum(c["status"] == "PASS" for c in checks)
    failed = sum(c["status"] == "FAIL" for c in checks)
    result = {"network":"OFFLINE_SYNTHETIC","toolchain":versions,
              "pass":passed,"fail":failed,"checks":checks,"regtest":"NOT_TESTED",
              "rust_signatures":"NOT_IMPLEMENTED","funds_moved":False}
    (report_dir / "summary.json").write_text(json.dumps(result, indent=2)+"\n", encoding="utf-8")
    (report_dir / "report.md").write_text(
        f"# Rust parity candidate\n\nPASS {passed} · FAIL {failed}\n\n"
        "Offline only. Rust does not independently verify signatures, scripts, on-chain settlement or Lightning.\n"
        "Existing Python reference signs/verifies synthetic jury transcripts.\n"
        + "\n".join(f"- {c['status']} {c['case']}" for c in checks)+"\n", encoding="utf-8")
    print(f"PASS {passed} | FAIL {failed}\nReport: {report_dir.relative_to(ROOT)}", flush=True)
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
