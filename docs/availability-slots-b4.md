# B4 — Scheduled availability and competing cases

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

**24 December 2026 | Linux offline PASS. Real distributed reservations,
human availability, on-chain escrow and Lightning NOT TESTED.**

[![Availability reservation and simultaneous cases](../assets/diagrams/availability-slots-b4.svg)](../assets/diagrams/availability-slots-b4.svg)

## Research question

B3 found that a registered candidate was not necessarily ready. B4 asks
whether pre-declared availability, confirmation and exclusive time
reservations can increase admissions while preventing one candidate from
holding incompatible assignments. A time reservation is **not** a Bitcoin
reservation or a financial commitment.

## Protocol candidate

1. A participant declares an availability window, then confirms attendance
   before selection; declaration alone does not qualify.
2. Select randomly from confirmed candidates with an available time window.
   The fixture uses deterministic seeded shuffles, not cryptographic or
   decentralized randomness.
3. Before admitting the case, validate the entire roster for uniqueness and
   no overlapping reservations. Commit all assignments in one in-memory
   logical operation, or none. Half-open intervals permit reuse at the next
   adjacent slot. No exclusive key is changed and no actual money is locked.
4. Maintain all reservations for the entire agreed slot (conservative, even
   if no dispute). Do not admit a case when the negotiated minimum cannot
   be filled. Flexible admission requires the full primary panel and up to
   the agreed two reserves; strict admission requires both reserves too.
5. Pay the modeled availability credit of 250 sats per admitted selected
   candidate, including reserves. If evidence is complete and a disputed
   primary completes a valid review, that primary earns 6,000 sats inclusive.
   Missing or incomplete review returns a referral state; no guilt, automatic
   principal decision, penalty or forfeiture.

Two policies are compared on the same fixtures:
- **Select-then-check:** draw from all confirmed candidates, including already
  reserved candidates, then atomically reject overlaps; no reselection.
- **Filter-then-select:** exclude occupied candidates before selection,
  then atomically verify and reserve. Both policies reject unsafe allocations.

The first policy is a deliberately inefficient comparison, **not** a real
deployed system or a claim that ordinary alternatives work this way.

## Experiment

50 paired seeds × six adjacent 120-minute windows with one, four or twelve
simultaneous cases per window. 500 synthetic IDs per window. The same
declared-availability draws (2%, 5%, 10%), confirmation assumptions (60%,
90%), shuffled rankings, dispute assumption (20%), complete evidence and
valid-review assumptions (90% each) are reused within comparisons.
Panels 7+2 and 10+2, strict/flexible consent policy, select-then-check versus
filter-then-select. **144 configurations, 244,800 case records**. A record is
not an independent observation; many share a seed and window.

The 2h window is an appointment for already prepared evidence; the model
does not measure actual review time or reproduce B3's 6/12h deadline.
All competing cases start together and reserve the complete window.
Cases are processed in stable fixture order (not a fair queue); adjacent
windows may reuse the same ID. No real-time races, distributed leases,
crash recovery, overlapping-value protection, real user behavior, or
cross-coordinator consistency are tested by this single-process model.

## Results: scarcity and late conflicts are different problems

With 5% declared availability, 90% confirmation, strict 7+2, compare paired
case attempts over 300 synthetic windows:

| Concurrent cases per window | Attempts | Select then check: admitted | Late conflicts rejected | Filter first: admitted | Capacity shortage |
|---|---:|---:|---:|---:|---:|
| 1 | 300 | 300 | 0 | 300 | 0 |
| 4 | 1,200 | 302 | 898 | 640 | 560 |
| 12 | 3,600 | 321 | 3,279 | 640 | 2,960 |

There were zero simultaneously committed duplicate IDs under either policy.
The guard both reduced futile selections and increased admissions; it did
not create more capacity. With four parallel cases it admitted 53.33%
instead of 25.17%; 2.12× as many cases. With twelve parallel cases it still
admitted only 17.78%. Do not use these percentages as empirical SLA promises.

At 4 simultaneous cases, 90% confirmation, filter-first strict reservation:

| Declared available | 7+2 admitted / 1,200 | 10+2 admitted / 1,200 |
|---|---:|---:|
| 2% | 189 (15.75%) | 71 (5.92%) |
| 5% | 640 (53.33%) | 438 (36.50%) |
| 10% | 1,189 (99.08%) | 1,006 (83.83%) |

Four full 7+2 cases need **36 confirmed people** in the same slot. With
five percent declared and ninety percent confirming, expected confirmed
capacity is 500 × 0.05 × 0.9 = 22.5. Twelve cases would need 108.
This arithmetic explains saturation; no algorithm can allocate more
exclusive reviewer time than is available.

At 5% declared, four concurrent, 7+2, filter-first:

| Confirmed share of declarants | Strict admitted | Flexible admitted |
|---|---:|---:|
| 60% | 367/1,200 | 437/1,200 |
| 90% | 640/1,200 | 696/1,200 |

Flexible slots may improve capacity, but losing a backup reduces resilience.
Never silently switch from strict to flexible; this is a pre-agreed choice.

In the 5%/90%, four-case strict guarded cohort, 132 admitted disputes and
117 reached the simulated completion threshold. The 15 referrals remind us
that booked time does not establish evidence truth or correct judgment.
This count is from a **different model and fixture** than B3; the values are
not a measured improvement from 14/50 to 117/132.

## Economics

Each blocked case costs zero modeled credits. A 7+2 fully confirmed case
costs 2,250 sats if undisputed and 42,500 if all seven primary reviews
complete (inclusive of availability). Conservative reserve = 54,000.
A 10+2 case: 3,000 / 60,500 / 72,000. Unused quote capacity is not spent.
Both policies credit only admitted assignments; higher total in guarded
cohorts reflects more admitted cases, not a higher charge per reviewer.
No real payments or fees; sponsor allocations were checked with integer
0/33.33/50/100% buyer splits and exact remainder.

## Recommendation

Do not promise an unconstrained booking. State visible aggregate capacity
for the desired slot, then make an explicit allocation or defer to a later
slot; no charge for a blocked admission. Keep 7+2 as the baseline with
consented flexible alternative, and require reservation **before** financial
commitment. A queue policy, signed reservation receipts, cancellation and
expiry must precede any distributed experimental integration.
Next: fair ordering and deadline-aware rebooking under scarcity; test
durable idempotent reservation state across two local coordinators before
claiming independent coordination. A single shared registry would introduce
a trust/availability dependency; independent coordinators cannot promise
global exclusivity simply from Nostr identities.

## Verification

- Rust 1.100.1, Linux, fmt and Clippy PASS, 16/16 focused tests in debug and
  release. Tests cover overlap, adjacent window reuse, atomic rejection,
  duplicate seats, invalid windows/IDs, confirmation, strict/flexible,
  blocked credit, exact completed credit and referral.
- 244,800 unique records, 144 configurations and 979,200 sponsor allocation
  checks; zero overlapping committed IDs in independent readback. Two runs
  byte-identical.
- [Receipt](evidence/availability-slots-b4-receipt.json) ·
  [Aggregate](evidence/availability-slots-b4-aggregate.json) ·
  [Run Rust experiment](../experiments/satsisquorum-availability-slots/README.md).
- All experiments are synthetic and offline; no human sample, actual
  Nostr/LND activity or Bitcoin spend authorization. Windows reproduction passed 25 December.
