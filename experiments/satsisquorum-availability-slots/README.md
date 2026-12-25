# B4 — availability-slot and reservation experiment

Standalone offline Rust fixture. No funds, network transactions, human
identities, actual messages, or production scheduling system. Synthetic
candidate IDs and shift intervals are the only identity/time data.

Install the pinned Rust toolchain from [rustup](https://rustup.rs/), with
official Microsoft C++ Build Tools on Windows if needed. From this directory:

    cargo fetch --locked
    cargo fmt --check
    cargo test --offline --locked
    cargo clippy --offline --locked --all-targets -- -D warnings
    cargo test --release --offline --locked
    cargo run --release --offline --locked -- results-b4-01

The initial dependency fetch may use network access. The run is offline;
choose a new output directory. It creates aggregate.json and cases.jsonl
(~70 MB) containing simulated shift, case, roster, overlap rejection and
credits. No existing results are overwritten. Compare SHA-256 hashes with
the [Linux receipt](../../docs/evidence/availability-slots-b4-receipt.json):
`sha256sum` on Linux, `Get-FileHash -Algorithm SHA256` in PowerShell.

[Results and limitations](../../docs/availability-slots-b4.md).

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).
