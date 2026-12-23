#!/usr/bin/env python3
"""Regtest-only research: run Rust checks and compare with Python v2 oracles.

No Docker, network services, signing of real transactions, or payment calls.
The only signatures are local ephemeral jury fixtures independently verified by Rust and Python.
Reports contain aggregate outcomes and case labels, never keys or transcripts.
"""
from __future__ import annotations

import copy
import datetime as dt
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import platform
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


def rust(*args, input_text=None):
    binary = CRATE / "target" / "release" / ("satsisfactory-core.exe" if os.name == "nt" else "satsisfactory-core")
    return subprocess.run([str(binary), *map(str, args)], cwd=CRATE, env=ENV,
                          capture_output=True, text=True, input=input_text, timeout=10, check=False)


def equal(label, expected, *args):
    p = rust(*args)
    record(label, p.returncode == 0 and p.stdout.strip() == expected)


def rejected(label, *args):
    p = rust(*args)
    record(label, p.returncode != 0 and not p.stdout.strip())


def verified_report(label, report, expected):
    p = rust("verify-synthetic-report", input_text=jury.canonical(report))
    try:
        actual = json.loads(p.stdout)
    except ValueError:
        actual = None
    record(label, p.returncode == 0 and actual == expected)


def rejected_report(label, value, *, raw=False):
    p = rust("verify-synthetic-report", input_text=value if raw else jury.canonical(value))
    record(label, p.returncode != 0 and not p.stdout.strip())


def available_dependencies():
    # Download the exact locked public crates only if they are missing.
    # No external relay, wallet or RPC is contacted.
    print("Checking locked Rust dependencies...", flush=True)
    p = subprocess.run(["cargo", "fetch", "--locked", "--offline"], cwd=CRATE, env=ENV,
                       capture_output=True, text=True, timeout=120, check=False)
    if p.returncode:
        network_env = {**ENV, "CARGO_NET_OFFLINE": "false"}
        p = subprocess.run(["cargo", "fetch", "--locked"], cwd=CRATE, env=network_env,
                           capture_output=True, text=True, timeout=300, check=False)
    record("rust-locked-dependencies", p.returncode == 0)
    if p.returncode:
        print(p.stderr, file=sys.stderr)
        raise RuntimeError("Locked dependency fetch failed")


def source_fingerprints():
    paths = [
        CRATE / "Cargo.toml", CRATE / "Cargo.lock", CRATE / "rust-toolchain.toml",
        *sorted((CRATE / "src").glob("*.rs")), *sorted((CRATE / "tests").glob("*.rs")),
        *sorted((CRATE / "tests" / "fixtures").glob("*")),
        ROOT / "scripts" / "run_rust_parity.py", ROOT / "scripts" / "jury_v2.py",
        ROOT / "scripts" / "escrow_v2.py", ROOT / "scripts" / "economics_v2.py",
        ROOT / "requirements-commerce.txt", ROOT / "Run-SatsIsfactory-Rust.cmd",
        ROOT / "Run-SatsIsfactory-Rust-Regtest.cmd", ROOT / "scripts" / "rust_regtest.py",
        ROOT / "scripts" / "lab.py", ROOT / "scripts" / "rewards_v2.py", ROOT / "compose.yaml",
    ]
    return {p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths if p.is_file()}


def main():
    report_dir = ROOT / "results" / ("rust-parity-" + dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8])
    report_dir.mkdir(parents=True, exist_ok=False)
    versions = {}
    fingerprints = {}
    try:
        if not shutil.which("cargo") or not shutil.which("rustc"):
            raise RuntimeError("Rust toolchain unavailable; install Rust from https://rustup.rs/")
        for name in ("cargo", "rustc"):
            versions[name] = subprocess.check_output([name, "--version"], cwd=CRATE,
                                                      env=ENV, text=True, timeout=10).strip()
        fingerprints = source_fingerprints()
        available_dependencies()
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
                verified_report(f"rust-verified-report-{amount}-{scenario}", report, verified)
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
        print("Checking tampered, replayed and malformed signed reports...", flush=True)
        for amount in (50_000_003, THRESHOLD):
            original = jury.demo("seller", amount)
            other = jury.demo("seller", amount)
            for name, mutate in (
                ("vote-signature", lambda r: r["votes"][0]["event"].update(sig="00"*64)),
                ("vote-id", lambda r: r["votes"][0]["event"].update(id="00"*32)),
                ("vote-key", lambda r: r["votes"][0]["event"].update(pubkey=r["policy"]["buyer"])),
                ("vote-timestamp", lambda r: r["votes"][0]["event"].update(created_at=1060)),
                ("vote-observed-late", lambda r: r["votes"][0].update(observed_at=1060)),
                ("vote-observed-regression", lambda r: r["votes"][1].update(observed_at=1040)),
                ("vote-cross-case", lambda r: r["votes"].__setitem__(0, other["votes"][0])),
                ("vote-action", lambda r: r["votes"][0]["event"]["tags"][2].__setitem__(1,"AGREED")),
                ("vote-payload", lambda r: r["votes"][0]["event"].update(content='{"outcome":"buyer_100"}')),
                ("offer-signature", lambda r: r["offers"][0].update(sig="00"*64)),
                ("duplicate-offer", lambda r: r["offers"].append(r["offers"][0])),
                ("freeze-signature", lambda r: r["freeze"].update(sig="00"*64)),
                ("checkin-signature", lambda r: r["checkins"][0]["event"].update(sig="00"*64)),
                ("agreement-signature", lambda r: r["agreements"][0].update(sig="00"*64)),
                ("snapshot-signature", lambda r: r["evidence_snapshot"].update(sig="00"*64)),
                ("evidence-substitute", lambda r: r["terms"].update(evidence_hash="00"*32)),
                ("seed-substitute", lambda r: r.update(seed="00"*32)),
                ("panel-reorder", lambda r: r["panel"]["selected"].reverse()),
                ("policy-quorum", lambda r: r["policy"].update(quorum=1)),
                ("policy-amount", lambda r: r["policy"].update(amount_sat=1)),
                ("claimed-verdict", lambda r: r["result"].update(verdict="buyer_100")),
                ("claimed-pay", lambda r: r["result"].update(total_compensation_sat_modelled=0)),
                ("claimed-funds", lambda r: r["result"].update(funds_moved=True)),
                ("early-finalization", lambda r: r.update(finalized_at=1059)),
                ("non-synthetic", lambda r: r.update(network="MAINNET")),
                ("unexpected-field", lambda r: r["votes"][0]["event"].update(extra="x")),
                ("floating-amount", lambda r: r["policy"].update(amount_sat=float(amount))),
                ("boolean-time", lambda r: r["votes"][0].update(observed_at=True)),
            ):
                candidate = copy.deepcopy(original)
                mutate(candidate)
                rejected_report(f"rust-reject-report-{amount}-{name}", candidate)
            # Signed valid duplicate votes must not increase compensation or the tally.
            duplicate = copy.deepcopy(original)
            duplicate["votes"].insert(1, copy.deepcopy(duplicate["votes"][0]))
            duplicate["result"] = jury.verify_report(duplicate)
            verified_report(f"rust-duplicate-report-{amount}", duplicate, duplicate["result"])
            # Adversarial event with modified content and a recomputed event ID still
            # has the old signature, and must fail even though its hash now matches.
            forged = copy.deepcopy(original)
            event = forged["votes"][0]["event"]
            payload = jury.payload_of(event)
            payload["outcome"] = "buyer_100"
            event["content"] = jury.canonical(payload)
            event["id"] = jury.event_id(event)
            rejected_report(f"rust-rehashed-forgery-{amount}", forged)
        raw = jury.canonical(original)
        rejected_report("rust-reject-duplicate-json-field", '{"network":"OFFLINE_SYNTHETIC",'+raw[1:], raw=True)
        rejected_report("rust-reject-trailing-json", raw+"\n", raw=True)
        rejected_report("rust-reject-malformed-json", "{", raw=True)
        rejected_report("rust-reject-size-limit", " "*((2*1024*1024)+1), raw=True)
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
              "platform":{"system":platform.system(),"architecture":platform.machine()},
              "source_sha256":fingerprints,
              "pass":passed,"fail":failed,"checks":checks,"regtest":"NOT_TESTED",
              "rust_signatures":"SYNTHETIC_TRANSCRIPT_VERIFIED" if failed == 0 else "NOT_CERTIFIED","funds_moved":False}
    (report_dir / "summary.json").write_text(json.dumps(result, indent=2)+"\n", encoding="utf-8")
    (report_dir / "report.md").write_text(
        f"# Rust parity candidate\n\nPASS {passed} · FAIL {failed}\n\n"
        "Offline only. Rust independently verifies synthetic jury event signatures and context; no scripts, on-chain settlement or Lightning.\n"
        "Existing Python reference generates and independently verifies synthetic jury transcripts.\n"
        + "\n".join(f"- {c['status']} {c['case']}" for c in checks)+"\n", encoding="utf-8")
    print(f"PASS {passed} | FAIL {failed}\nReport: {report_dir.relative_to(ROOT)}", flush=True)
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
