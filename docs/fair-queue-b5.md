# B5 — First-in-first-out queue and persistent local reservations

**PASS (Linux, synthetic scheduling and real local subprocess concurrency).**
No Bitcoin, Lightning, Nostr, real participants or payments were used.

![B5 scheduling and registry](../assets/diagrams/fair-queue-b5.svg)

## Question

B4 rejects a case if the declared, confirmed roster is too small. Can a
bounded queue avoid losing otherwise valid cases, without charging rejected
requests or allowing one reviewer to be booked twice in a slot?

## Fixture and policy

- 500 synthetic participants, 50 fixed seeds, 6 two-hour arrival slots plus
  2 drain slots, arrivals of 1, 4 or 12 cases per slot.
- Availability assumptions 2%, 5%, 10%; confirmation assumptions 60%, 90%.
  These are synthetic inputs, not measured participation or probabilities.
- Strict 7 active + 2 reserves or 10 active + 2 reserves. Same slot pool and
  arrival/cancellation fixtures for immediate and FIFO policies.
- Immediate: admit now or expire. FIFO: oldest arrival first (case ID ties),
  rebook up to 2 subsequent slots; cancel before reservation or expire at the
  last eligible slot. No new fee for deferral. 0% or 10% cancellation assumption
  on the following slot, applicable only to pending requests.
- Each reservation records 250 synthetic sats per seat as a standby credit
  obligation, not a payout. Rejected, cancelled or expired cases owe zero.
- Fixed per-slot reservations only; an already booked case is not cancelled
  by the pending-queue cancellation event. Production cancellation, actual
  review windows and settlement remain separate gates.

## Measurement

| Policy | Reserved | Expired | Cancelled | Reserved in original six slots |
|---|---:|---:|---:|---:|
| Immediate | 27,620 / 122,400 | 94,780 | 0 | 27,620 |
| FIFO + 2 slots | 34,117 / 122,400 | 82,473 | 5,810 | 27,671 |

244,800 rows, 3,600 paired runs, 144 configurations. FIFO adds 6,497 admitted
cases (+23.52% relative), **but 6,446 of its admissions occur in the two extra
drain slots**. This is improved access through waiting, not a 23% improvement
in throughput over equal operating time. The average successful FIFO wait
is 39,695 / 34,117 = 1.163 slots (about 2.33 hours); time to adjudication
is not measured. Aggregate credits sum across independent fixtures, not a
real operating budget.

### Example: 500 participants, 5% availability, 90% confirmation, four arrivals per slot, 7+2

| Policy | Reserved | Expired | Cancelled | Standby credit obligation (sats) |
|---|---:|---:|---:|---:|
| Immediate, no cancellation | 610/1,200 (50.83%) | 590 | 0 | 1,372,500 |
| FIFO, no cancellation | 811/1,200 (67.58%) | 389 | 0 | 1,824,750 |
| FIFO, 10% assumed cancellation | 808/1,200 (67.33%) | 276 | 116 | 1,818,000 |

The same case costs 2,250 standby sats once admitted. More cases served
means more total credit, not a higher charge per case. In the 10% cohort,
cancellation is conditional on still waiting; it is not evidence that real users cancel at that rate.

## Actual local persistence test

Two spawned processes share an isolated local directory. Atomic writer lock,
canonical immutable case records, and full validation on every write.
32 overlapping case attempts in the release suite produced exactly one
commit each; the other process either observed Busy or Conflict. On separate
process restarts the winning request was idempotent, loser was rejected,
changed case data was rejected, and an adjacent slot was allowed. A stale
lock and incomplete journal stopped writes; duplicate seats were rejected.
This verifies **same-host coordination with a shared trusted registry**.
It does not demonstrate distributed consensus, operation over network file
systems, power-loss recovery, availability without a coordinator, or actual
human verification. A stuck writer requires explicit reconciliation.

## Reproduce / evidence

[Standalone Rust runner](../experiments/satsisquorum-fair-queue/README.md) ·
[Aggregate](evidence/fair-queue-b5-aggregate.json) ·
[Linux receipt and race trace](evidence/fair-queue-b5-receipt.json).

15 debug and 15 release tests, formatting and strict Clippy PASS. Three
release simulation runs produced identical CSV bytes; independent readback
recomputed eligibility, queue order, assignments, cancellation, deadline and
credits for every row. Windows 11 subsequently matched the CSV SHA-256 and passed 15 tests per profile plus all 32 local overlap races. [Windows receipt](windows-verification-2026-12-25.md). The fixture lottery is
deterministic and unsuitable for production random selection.

**Next gate:** verify bounded recovery/reconciliation of interrupted writers
and independent operator agreement before attempting shared distributed
reservations. Keep N03 native Regtest settlement distinct.
