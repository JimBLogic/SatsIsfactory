# F1b — Missing observations must not release allocated sats

**Linux verified; Windows pending.** Extends the standard-library [F1
observation model](payment-observation-f1.md). No actual payment, RPC, invoice
creation, persistent ledger or authorization is implemented in this crate.

## Finding and correction

The original F1 raw `read_batch` summarizes only the records supplied by
its caller. If an observation source omitted records during an outage, a
caller could misunderstand its subset-relative unallocated amount as the
available amount of the complete plan. This is a semantic risk, not an
observed real payment loss. The raw function retains its original subset
semantics for existing experiments. A new immutable synthetic `Snapshot`
holds a complete caller-supplied plan; absent updates are now observed as
unavailable against that plan rather than dropping reserved allocations.

| 50,000-sat synthetic plan (7 x 7,142 sats) | Confirmed | Unresolved | Remainder |
|---|---:|---:|---:|
| Initial, no observations | 0 | 49,994 | 6 |
| One exact matching sender and receiver | 7,142 | 42,852 | 6 |
| All observations then unavailable | 7,142 | 42,852 | 6 |
| Subsequent contradictory observation | 7,142 | 42,852 | 6 |
| All seven independently matching synthetic readbacks | 49,994 | 0 | 6 |

The final remainder is relative to the supplied complete plan. It is not
proof that a real balance is available. The snapshot cannot independently
establish plan completeness, persistent history, receipt authenticity or
payment execution. It records prior confirmation from matching abstract
observations and retains a sticky discrepancy flag when later readings
contradict them. A delayed sender-only reading and a separate receiver-only
reading are not combined into confirmation; a matching dual observation is
required.

## Regressions

* 8,000 sequences of three observations across the 20 sender/receiver
  combinations (24,000 state steps). 1,141 contain at least one exact dual
  observation. Every sequence conserved the plan and granted no retry.
* All 128 omission masks for seven seats, before and after confirmation; all
  masks repeated (512 snapshot readbacks) for exact accounting and
  idempotence.
* Reordered, duplicate and changed-intent updates; contradictory later status;
  missing observations and invalid plan; immutable prior snapshot on error.

16/16 top-level tests per debug and release profile (eight F1 tests and eight
F1b tests). Formatting and strict Clippy passed on Linux Rust 1.100.1.
This is an offline state-observation model; it does not demonstrate a
real-network payment, a distributed lock, independent journal ownership or
an authenticated receipt. No new or previously uncertain attempt may be
automatically retried.

[Follow-up F1c bounded replay](payment-observation-f1c.md) · [Sanitized result](evidence/payment-observation-f1b-linux-2026-12-29.json) ·
[Crate](../experiments/satsisquorum-payment-observation/) ·
[Windows queue](windows-next-session-2026-12-29.md).
