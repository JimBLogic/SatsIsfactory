# B6 — Interrupted local reservation: read-only reconciliation

> Follow-up: [B6d](fair-queue-b6d.md) now aligns writer and inspector storage bounds. The B6 evidence below is historical; no previous journal should be rewritten to fit.

**Linux verified; Windows pending. Research only.** No network, wallets, channels, Nostr, signatures, real funds or payouts. B6 extends B5's local reservation laboratory without changing its writer policy.

## Question

If the coordinator process stops at different points in an actual local reservation write, what evidence remains and what can another observer safely infer? B5 deliberately retains its lock on interruption. B6 adds an inspector that reads an already quiescent, trusted local journal, checks the expected case and canonical records, and reports what it sees. It cannot verify that a writer is no longer active; it must never be treated as permission to unlock, retry, or pay.

```mermaid
flowchart TD
    A["B5 writer interrupted"] --> B["Retain original directory and lock"]
    B --> C["Known quiescent local copy or fixture"]
    C --> D["Read-only inspect: case, slot, seats, journal"]
    D --> E["No matching record / malformed / conflict"]
    D --> F["Matching pending intent"]
    D --> G["Matching committed record"]
    E --> H["Stop; preserve evidence"]
    F --> H
    G --> H
    H --> I["Separate explicit reconciliation decision; not implemented"]
```

## Actual local interruption experiment

A test-only child process executes the existing B5 writer. The parent waits for a controlled checkpoint, terminates **only its own child**, waits for termination, compares the retained bytes before and after readback and confirms a normal B5 reservation still returns Busy. The hook is not compiled into the CLI build.

| Interruption point | Filesystem evidence observed after child termination | Inspector |
|---|---|---|
| Lock acquired, before creating pending file | Only lock | AmbiguousNoMatchingRecord |
| Pending created, before bytes written | Lock and empty pending | Error / stop |
| Pending written and file synced | Lock and matching pending | PendingMatchingIntent |
| Renamed to case record and (Linux) directory synced, before unlocking | Lock and committed record | CommittedMatchingRecord |

All four cases conserved the lock and bytes; none authorised a retry, an obligation change or payment. A local matching committed record is not proof of a Bitcoin settlement, human review, durable storage across a power failure or distributed agreement.

Other checks: changed expected case or seats, conflicting pending plus committed file, overlapping seats, truncated or unknown record, oversized record, and absent lock. The inspector rejects invalid data, bounds record sizes/count, and does not create, rename, delete, unlock or write anything. It cannot protect against a hostile concurrent writer, filesystem changes between reads, or untrusted paths; it is deliberately not a distributed lock or restart procedure.

## Test evidence

Linux x86_64, Rust 1.100.1, official distribution checksums verified. Debug 25/25 and release 25/25 (each includes one child-harness test entry and the existing 15 B5 tests). Four actual controlled process interruptions in each profile, 32 existing local overlap races in each profile, strict Clippy and rustfmt passed. Two CLI integration cases verify read-only output for matching pending and stop for truncated pending. The 244,800-row B5 synthetic simulation reproduced the prior exact CSV SHA-256, with no economic change. [Sanitized receipt](evidence/fair-queue-b6-linux-2026-12-29.json).

## Run safely on Windows or Linux

Clone into a **new short path**, use the exact B6 revision/branch corresponding to this note, install the repository's Rust 1.100.1 toolchain if needed, then from the B5 crate:

```text
cargo +1.100.1 fmt --check
cargo +1.100.1 test --locked --offline -- --nocapture
cargo +1.100.1 clippy --locked --offline --all-targets -- -D warnings
cargo +1.100.1 test --release --locked --offline -- --nocapture
```

The test creates fresh synthetic temporary fixtures and terminates only its own test process. No Docker or previous result folders are needed. Save test logs, not private registry data. Windows result remains NOT TESTED until a user actually reproduces it. The CLI inspector is for **synthetic, known quiescent** local directories only:

```text
cargo +1.100.1 run --release --locked --offline -- inspect-interrupted QUIESCENT_TEST_DIR 7 2 1 3 5
```

Replace the placeholder only with a fresh/copied synthetic fixture matching the expected case, slot, and seats; never point the inspector or writer at a live payment journal. Successful CLI output means only that an observation was read; it is never evidence of authority.

## Next gate

Design an explicit, independently authorised reconciliation plan with durable process/owner evidence, append-only audit and no hidden lock removal. Then test a recovery decision with separate coordinator instances. N02/N03 actual linked Regtest and funded Docker recovery stay separate. No real funds or deployment.
