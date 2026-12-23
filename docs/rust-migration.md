# Rust migration · Phase 1 (historical shadow policy baseline)

The current incremental phase is documented in [Rust phase 2](rust-phase2.md). The following describes the earlier published baseline, not the new verifier.

**Experimental, offline / Regtest only. Never use real funds.**
This is an experimental additive module released alongside the existing Python lab, not a rewrite or production certification. The `rust-core` branch preserves development history.
The Python reference, Bitcoin Core and LND remain the operational research baseline.

## Scope of the first increment

- An integral, bounded satoshi type (0..21 million BTC in sats), checked
  addition, subtraction and multiplication; exact rational fee rounding via u128.
- A distinct typed escrow policy for the original lab limits: principal
  10,000..1,000,000,000 sats, spend fee 1,000..100,000 sats and <=20%
  of principal, CSV delay 2..144 blocks.
- 5/7 quorum and 7/10 from 100,000,000 sats; the threshold is a research
  parameter, not market or economic proof. Legacy standalone fixtures can
  still select either supported panel; linked terms must use the threshold.
- Three modeled payouts, with remainder retained by the buyer for 70/30;
  50/50 recovery is a separately pre-agreed template only, not a verdict.
- A frozen-slot tally: one vote per juror, monotonic receipt times,
  exclusive deadline, exclusion of conflicting ballots, no verdict without
  quorum, zero automatic payment authorization. Remuneration is modeled per
  completed valid juror, including a valid minority vote.
- The Rust crate has no external dependencies, forbids unsafe code, and
  checks release-mode arithmetic. No custom cryptography.

The phase-1 tally receives **already-validated synthetic fixture votes**.
It does not verify identities, signed Nostr events or evidence on its own.
Do not connect it to wallets, RPC or settlement code or use it as an authorization oracle.
For safety, phase 1 additionally rejects modeled aggregate compensation above
the Bitcoin monetary supply, even if a hypothetical Python input permits it.
No changes to Python's cryptographic code or live transaction logic.

## Reproduce the candidate

Install the official stable toolchain from [rustup.rs](https://rustup.rs/)
(once, no paid services); pinned to Rust 1.100.1 in the crate.
Python 3.12 and the existing pinned dependencies remain required.

From the repository root in PowerShell:

~~~powershell
.\Run-SatsIsfactory-Rust.cmd
~~~

CMD uses `Run-SatsIsfactory-Rust.cmd`. Linux/macOS, after setting up the
existing Python venv and requirements:

~~~sh
.venv/bin/python scripts/run_rust_parity.py
~~~

The command runs rustfmt, debug/release tests, Clippy, release build and the
Python/Rust differential harness. It never starts Docker or sends payments.
It creates a new ignored `results/rust-parity-*/summary.json` and `report.md`
with case labels, counts and toolchain details, no private keys or transcripts.
The Windows launcher is provided but not executed in the Linux validation.

## Observed validation (2026-12-23)

- Rust/Cargo 1.100.1, official distribution component SHA-256 values matched
  the HTTPS release manifest (not an independent signature-based audit).
- Formatting, Clippy with warnings denied, debug and release builds/tests: PASS.
- Seven Rust invariant tests per profile, including exhaustive 1,331
  unordered state distributions across 7/10-member panels and 10,005
  amounts with payout conservation, independent of Python.
- The parity runner observed **1,540 PASS / 0 FAIL** (five build/lint/test
  stages and 1,535 differential/negative checks). These include 18 signed
  synthetic jury transcripts independently verified by the unchanged Python
  implementation and projected to anonymous juror slots. No claim that
  Rust verifies the original signatures.
- The existing Python launcher suite independently observed **295 PASS,
  0 FAIL, 0 SKIP, 14 NOT TESTED**. Docker was not available; the 14 real
  Regtest tests were not run in this increment. The historical Windows
  Regtest run remains evidence of the original implementation, not Rust.

### Promotion check (same day)

Before promoting this additive module, all 11 candidate files (including documentation) matched the already tested commit `36746abaa6cd6dfbb9d826de07a76e52ce6775c4` byte-for-byte; the only intervening branch changes were branding assets. The existing Python source, tests and Compose configuration were unchanged. A fresh Rust toolchain download timed out, so the 1,540 + 295 PASS figures are the earlier observed execution on the identical code, not a second run. Only documentation changed after this comparison. Rust is still not wired into real settlement, signatures, or payments. No CI or deployment was triggered.

## Next stages and release gates

1. Port the signed canonical contract and event verification using pinned,
   reviewed upstream Bitcoin/secp256k1 and Nostr libraries. Verify fixed
   serialized bytes and signature vectors, including malformed inputs,
   replay, wrong domains, key reuse and equivocation. Keep Python oracle.
2. Port transaction construction with rust-bitcoin primitives and independent
   Core RPC acceptance/rejection; Core remains the consensus implementation.
   Verify exact scripts, commitment bytes, sighash flags, output amounts,
   witness and recovery timing. Do not write a consensus engine.
3. Integrate the Rust state transitions with actual independent local actors
   and LND test nodes. Test retries, crash/restart, no double payment, wrong
   witnesses, non-quorum and evidence linkage. No new mainnet capability.
4. Compare the complete prior Regtest suite before promoting a new default.
   Preserve existing results and keep rollback to the Python reference.
   Do not replace the default settlement or signature paths based solely on
   matching pure arithmetic or offline fixture results. Independent security review before considering anything
   beyond research; no production readiness claimed.

See [validation](v2-validation.md) and [threat model](v2-review.md).
