# B6d — Consistent bounded storage and interrupted readback

**Linux verified; Windows pending.** Follow [B6](fair-queue-b6.md),
[B6b](fair-queue-b6b.md) and [B6c](fair-queue-b6c.md). This is a local
synthetic research journal only, not a financial or distributed ledger.

## Finding and correction

B6's recovery inspector had explicit bounds, while the existing B5 writer
could grow the journal beyond those bounds. A healthy local journal could
therefore become unreadable to the recovery observer. The writer and
inspector now share the same bounded canonical record reader and limits:
4,096 committed records, at most 8,192 bytes per record. The roster input
is bounded by the existing 500 synthetic participants.

At a healthy full journal, an already committed exact reservation or an
overlap is still classified without changing the existing records. A
new request returns `CapacityReached` without appending a record. A
legacy journal already beyond the bound or malformed storage stops
conservatively and preserves evidence; do not truncate it to make it fit.

| Test condition | Observed expected result |
|---|---|
| 4,095 records, final valid append | 4,096 records |
| Exact replay at capacity | Already committed; no additional record |
| Overlap at capacity | Conflict; no additional record |
| New distinct reservation at capacity | Capacity reached; no additional record |
| Full healthy journal, observed stopped writer | Read-only matching committed record; lock remains |
| Full journal plus any pending record | Stop; no matching pending intent can be inferred from that unreachable bounded state |
| Existing 4,097-record journal | Both paths refuse, original bytes retained |
| Oversized, invalid UTF-8, noncanonical line ending or truncated record | Conservative stop; stored bytes and lock retained |

39 top-level tests per debug and release profile (32 library, five local
registry integration tests, two readback CLI tests). Formatting and strict
Clippy passed on Rust 1.100.1 Linux. The B5 244,800-row reference output
retained SHA-256 `e780dbb1bbfe82d46ea793df5d736847454dada09d0d6da5bf19dfb026561e9b`.
This includes prior B6/B6b/B6c tests: do not sum overlapping profiles as
additional experiments.

The cap is a tested local fixture limit, not a proposed production capacity.
There was no physical disk exhaustion, power loss, distributed state,
remote takeover, real funds or Windows durability test. The result does not
authorize unlock, deletion, migration or any new payment.

[Sanitized result](evidence/fair-queue-b6d-linux-2026-12-29.json) ·
[Crate](../experiments/satsisquorum-fair-queue/) ·
[Windows queue](windows-next-session-2026-12-29.md).
