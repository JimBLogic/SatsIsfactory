# Rust migration · Phase 2 (signed synthetic transcript verifier)

For the subsequent Rust-backed transaction implementation and real local Regtest evidence see [Phase 3](rust-phase3.md).

**Experimental, offline only. Never use real funds.** Rust is now the chosen
implementation language for the application; there will be no parallel C++
application. Bitcoin Core and LND remain the independent protocol implementations.
Python stays as a historical test oracle and fixture generator while migration
proceeds. This increment does not change the Python settlement path.

## What changed

The earlier Rust core accepted slot/outcome inputs that Python had already
verified. The new `verify-synthetic-report` path takes an entire canonical
v2 synthetic report and independently checks:

- Canonical JSON, bounded sizes, strict event shape and lower-case hex; duplicate
  fields and noncanonical input fail closed.
- NIP-01-style event ID (SHA256 of the UTF-8 event serialization), BIP340
  Schnorr verification and exact signed payload, action, order and time windows.
  No hand-written cryptographic primitives; uses locked rust-bitcoin and its
  secp256k1 bindings. Python also uses libsecp256k1, so this is independent
  application verification, not two independent cryptographic implementations.
- Candidate eligibility and distinct keys, signed roster freeze, deterministic
  ranking, readiness and exact selected panel; 5/7 and 7/10 threshold.
- Signed agreement of both parties, committed evidence snapshot and contract,
  signed votes, monotonic receipt times, duplicate votes and equivocation.
- Recomputed verdict, precise shares, compensation, bond returns, and exact
  comparison of claimed result; absence/no quorum never authorizes payment.

This verifies a local synthetic signed protocol, not an assigned NIP kind or
network interoperability. Public keys do not prove independent humans, the
local seed is not an unbiased distributed beacon, signed receipt times are
not external trusted timestamps, and a signed evidence commitment does not
prove physical delivery or the truth/completeness of a dossier.
It is not a settlement authorization oracle; no private keys or networks are
required. It does not yet verify the separate ECDSA key links, Bitcoin spend
scripts, settlement signatures or Lightning payments in Rust.

## Reproduce

Windows 11: install [Rustup](https://rustup.rs/) and the MSVC C++ build tools
(including Windows SDK) if prompted. Python 3.12 is required for the comparative
runner. Download the updated repository from main; from the repository root in
CMD run:

```cmd
Run-SatsIsfactory-Rust.cmd
```

The first run may download the pinned Rust toolchain, locked public Cargo crates
and Python packages. Cargo fetch first checks the offline cache; subsequent
compilation and test stages are locked/offline. Docker is not used. Logs
`results/rust-parity-*/summary.json` and `report.md` contain outcomes, toolchain,
machine architecture and hashes of the test source files, without private keys or
transcript contents. The Windows initial dependency-check traceback has been
silenced; legitimate installation failures still stop the run.

Native Rust-only checks (no Python, no Docker), after downloading dependencies:

```cmd
cd rust-core
cargo fetch --locked
cargo test --locked --offline
cargo build --release --locked --offline
target\release\satsisfactory-core.exe verify-synthetic-report < tests\fixtures\synthetic-seller.json
```

The last command takes canonical JSON on stdin (UTF-8, no trailing newline).
The checked-in synthetic fixtures use ephemeral public keys only; the Rust tests
reconstruct their result without Python. Do not feed real trade records or keys
to this research command.

## Verification on 23 December 2026

- Linux x86_64, Rust/Cargo 1.100.1, crate 0.2.0: 1,623/1,623 parity/build/test
  checks passed, 83 additional labeled checks relative to the 1,540 phase-1
  baseline. The new checks include 18 independently verified complete signed
  reports, 56 tampered-report cases, 2 valid duplicate-vote cases, 2 rehashed
  forgeries, 4 malformed-input checks, and 1 locked dependency fetch.
- 11 Rust tests each in debug and release (7 existing invariant tests, 4 new);
  the new native tests include all 15 public 32-byte-message BIP340 vectors,
  positive and negative, and two full frozen synthetic jury reports. Lint
  (Clippy with warnings denied), rustfmt and release build all passed.
- Original unchanged Python suite: 295 PASS, 0 FAIL, 0 SKIP, 14 NOT TESTED
  (Docker Regtest was deliberately not started).
- `cargo audit` 0.23.0, official release archive checksum matched GitHub release
  metadata; RustSec advisory DB commit
  `6c06395c4661f1b5e775137d274fe4a5b7bab578`, dated 23 Dec 2026.
  28 locked registry packages, 0 matching security advisories and 0 warnings.
  This is a known-advisory check, not a dependency or cryptographic audit.
- Windows 11 phase 1 has already been reproduced by Jim (1,540 PASS, 0 FAIL).
  Phase 2 was subsequently reproduced on Windows 11 AMD64: **1,623 PASS, 0 FAIL**, Rust/Cargo 1.100.1, with all 17 reported source SHA-256 values matching the published revision and exact agreement between the JSON and Markdown case lists. No Docker or funds were used. New Rust Regtest integration remains **NOT TESTED**.
  Do not combine counts from different runs into a claim of unique tests.

## Next release gates

1. Bind verified communication keys to separate settlement ECDSA keys, rejecting
   reused/duplicate keys and cross-case possession proofs.
2. Build the actual pre-authorised transaction templates using rust-bitcoin;
   require independent Bitcoin Core Regtest acceptance/rejection and precise
   script, witness, sighash, amounts and recovery checks.
3. Link the Rust path to separate local actors, actual LND test payments and
   crash/restart/idempotency tests. Do not replace the proven Python runner or
   enable real funds until end-to-end equivalence and independent review.
