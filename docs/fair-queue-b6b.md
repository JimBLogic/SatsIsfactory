# B6b — Detached local continuation after a stopped writer

**Linux verified, Windows pending. Synthetic offline research only.** This is
a disposable copy experiment, not a way to unlock an existing registry or
transfer financial authority. No public CLI for copying has been added; the
continuation helper exists only inside the Rust unit tests.

## Hypothesis

A second local process can preserve the original case records in a detached
test copy and reject duplicate bookings, without altering the observed
interrupted journal. An ambiguous or pending-only journal must not become a
new writable copy. This does not establish an independent operator, real
durability, authenticated handoff, or distributed consistency.

```mermaid
flowchart TD
    A["Owned process A: two synthetic records"] --> B["Interrupted after commit, before unlock"]
    B --> C["Original frozen in fixture: retain lock"]
    C --> D["B6 readback matches committed record"]
    D --> E["Fresh synthetic detached copy: two exact records"]
    E --> F["Owned process B"]
    F --> G["Existing cases: idempotent"]
    F --> H["Same-slot overlap: reject"]
    F --> I["Adjacent slot: one new reservation"]
    C --> J["Original bytes and lock unchanged"]
    K["Pending, conflicting, or preexisting destination"] --> L["Refuse copy"]
```

Actual process A starts with one prior reservation, commits the second and is
terminated by its parent at the controlled post-commit checkpoint. Only when
B6 observes the exact expected committed record does the test create a
**new** temporary directory. Both canonical records are copied byte-for-byte
and independently inspected by a separate local test process B. B makes no
payment calls: the same two requests are idempotent, two same-slot overlaps
are refused, and one adjacent-slot reservation is accepted. Original bytes
and the original lock remain identical; a retry against the original still
returns Busy. There is no automatic transition of the original journal.

The second process interruption is at synced-pending: no destination is
created; original state is unchanged. Additional tests stop on ambiguous
absence, mismatched cases, overlapping committed records and a preexisting
destination. The tests do not prove authenticated handoff or prevent a hostile
operator from independently cloning a state. Promotion to a real recovery
protocol requires independent durable ownership/epoch agreement and a
single-writer safety argument; an isolated copy is not authority.

## Evidence

Linux x86_64 Rust 1.100.1, official manifest and component hashes checked.
30/30 default tests in debug and 30/30 release, including the previous 25
B6/B5 test entries and five B6b entries (one child harness). The B6 child
harness still executes four real owned process interruptions per profile;
B6b adds two more (committed/pending). The B6b detached child passed in both
profiles. Strict Clippy and format passed. The B5 simulation remains byte-identical across 244,800 rows. No prior user wallet, journal,
volume, Docker or network was exercised.

[Sanitized result](evidence/fair-queue-b6b-linux-2026-12-29.json).
The [single Windows session queue](windows-next-session-2026-12-29.md) runs
the newest crate once in each profile and includes B6 and B6b.

## Next gate

- Design authenticated, explicit reconciliation/transfer authority separately.
  No deleting the existing lock, leaving two simultaneously authoritative
  coordinators, or inferring payment authority from the copy.
- N02 actual case-bound inconclusive/referral remains a separate experiment:
  no unsupported principal release, honest earned-review accounting distinct
  from settlement. Existing N02-A/B/C and historic Phase 5 must not be
  described as that integrated experiment.
