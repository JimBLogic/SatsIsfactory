# B5 — fair queue and local registry

Standalone, dependency-free Rust research. No Docker, Python, network,
Nostr accounts or funds required. Run only on a fresh synthetic output path.

Install Rust using [rustup](https://rustup.rs/) if absent; on Windows use
the MSVC toolchain and official Visual Studio C++ Build Tools as required.
The repository pins the toolchain. When it is installed, from this directory
the same commands work in Windows PowerShell or Linux:

```text
cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --release --locked --offline -- --nocapture
cargo run --release --locked --offline -- simulate results/b5
```

Compare SHA-256 of `results/b5/cases.csv` with the [Linux receipt](../../docs/evidence/fair-queue-b5-receipt.json).
Windows PowerShell: `Get-FileHash results/b5/cases.csv -Algorithm SHA256`.
Linux: `sha256sum results/b5/cases.csv`.
Race winner and Busy/Conflict counts may vary; exactly one commit must hold.
Do not retry an uncertain registry write or remove a stale lock automatically.
The registry is a same-host test, not a financial or distributed service.

[Results and interpretation](../../docs/fair-queue-b5.md).

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).

## B6: interrupted local reservation

The [read-only reconciliation experiment](../../docs/fair-queue-b6.md)
adds an inspector and controlled child-process interruption tests to B5.
Linux 25/25 debug + release tests and prior exact B5 simulation hash passed;
Windows pending. [B6b](../../docs/fair-queue-b6b.md) extends this with an isolated detached-copy test: 30/30 Linux debug and release for the combined suite. [B6c](../../docs/fair-queue-b6c.md) adds seven copy-process interruptions: 34/34 per profile overall. Use the [cumulative Windows instructions](../../docs/windows-next-session-2026-12-29.md) in a fresh checkout.
The inspector never removes the lock, retries a write or authorizes payment.
