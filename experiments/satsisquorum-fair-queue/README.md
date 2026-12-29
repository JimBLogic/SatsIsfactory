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

## B6d: consistent bounded local storage

The writer and read-only inspector share the same local storage envelope:
4,096 committed records, at most 8,192 bytes per record. At a healthy full
registry, an exact repeat still reports `AlreadyCommitted`, overlaps report
`Conflict`, and a new nonconflicting reservation reports `CapacityReached`
without appending or removing any journal record. This is a normal stop, not
an instruction to delete history or retry in another directory.

A pending record alongside 4,096 committed records is outside the writer's
envelope even if its contents otherwise match a query. The inspector stops
and retains both the pending evidence and existing lock; it will not identify
that state as a valid pending intent.

A damaged or out-of-envelope existing journal instead stops both paths;
the writer preserves its lock on inspection errors and leaves existing files
unchanged. This remains a trusted same-host fixture; it does not prove
power-loss durability, a distributed ownership transfer or payment authority.

### Optional Linux OS file-size failure check

This supplemental experiment is **not part of the cross-platform Rust test
count**. It uses Python's standard-library `resource` module to impose a
tiny per-child file-size limit, simulating a real OS write refusal without
filling the disk or raising privileges:

```sh
cargo build --release --locked --offline
python3 tests/linux_write_limit.py --binary target/release/satsisquorum-fair-queue
```

The check creates fresh disposable journals with one prior committed record.
The two limits are zero and four bytes. Both must produce EFBIG from the
writer, retain the incomplete pending file and lock, and leave the prior
record byte-for-byte unchanged. The read-only inspector must refuse the
pending file, and a subsequent ordinary reserve invocation must report Busy.
No successful retry, new record, fund movement or automatic unlock is allowed.
This is **not** a disk-full (ENOSPC) or power-loss test.
