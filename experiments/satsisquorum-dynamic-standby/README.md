# B3 — causal standby enrollment fixture

Standalone offline Rust model; no wallets, funds, nodes, external accounts,
network services or human participation. The case log contains only synthetic
candidate IDs. This is not a production scheduler or a secure lottery.

Install Rust using [rustup](https://rustup.rs/) and official Microsoft C++
Build Tools on Windows if needed. From this directory on Linux or Windows:

    cargo fetch --locked
    cargo fmt --check
    cargo test --offline --locked
    cargo clippy --offline --locked --all-targets -- -D warnings
    cargo test --release --offline --locked
    cargo run --release --offline --locked -- results-b3-01

The first fetch uses network access; all subsequent commands use cached locked
dependencies. Choose a new output directory; an existing directory is rejected.
The run writes aggregate.json and cases.jsonl (~22 MB) with candidate IDs,
check-in times, frozen roster, completed reviews, modeled credit and status.
Compare both hashes with the [Linux receipt](../../docs/evidence/dynamic-standby-b3-receipt.json).
Use `sha256sum` on Linux or `Get-FileHash -Algorithm SHA256` in PowerShell.

[Results and assumptions](../../docs/dynamic-standby-b3.md).

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).
