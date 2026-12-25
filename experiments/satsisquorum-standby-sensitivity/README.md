# B2: synthetic standby-market sensitivity

Rust-only standalone offline model; no wallet, nodes, credentials, public
relays, or payment APIs. It does not construct or release escrow. It models
credits, not settlement, signatures or human judgment.

Install the pinned Rust toolchain from the official [rustup](https://rustup.rs/)
source; on Windows use the official Microsoft C++ build tools if required.
First build can download locked dependencies. Once cached, run from this
folder in Windows PowerShell, CMD or Linux shell:

    cargo fmt --check
    cargo test --locked --offline
    cargo clippy --locked --offline --all-targets -- -D warnings
    cargo test --release --locked --offline
    cargo run --release --locked --offline -- results-b2-01

Use a new output directory each run. The program refuses existing directories.
If dependencies are missing, use `cargo fetch --locked` once with network
permission. A run creates aggregate.json and cases.jsonl (~31 MB); keep the
two files together. Re-running with the same toolchain is deterministic.

Compare the aggregate and case-log SHA-256 using the [receipt](../../docs/evidence/standby-b2-receipt.json).
Windows: `Get-FileHash results-b2-01/aggregate.json -Algorithm SHA256` in
PowerShell; Linux: `sha256sum results-b2-01/aggregate.json`.

See the [research note](../../docs/standby-market-b2.md) for the assumptions,
limitations and interpreted results. The 500 anonymous slots are generated
in a deterministic fixture, not 500 actual Nostr signers or LND nodes.

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).
