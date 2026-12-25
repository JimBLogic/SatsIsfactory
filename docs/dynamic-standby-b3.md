# B3 — Dynamic enrollment, standby availability and causal freeze

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

**24 December 2026 | Linux offline PASS. Human availability, actual
Nostr transport, Bitcoin and Lightning remain NOT TESTED.**

[![Causal timeline and observed synthetic completion thresholds](../assets/diagrams/dynamic-standby-b3.svg)](../assets/diagrams/dynamic-standby-b3.svg)

## Why this test

B2 evaluated a completed batch of responses. B3 advances a logical clock
and admits only observations already received. The question is whether a
7-member panel and up to two reserves can be assembled without requiring
future knowledge, charging unselected people, changing the frozen roster or
promising a verdict when the panel is unavailable.

### Policy under comparison

1. **Enrollment:** a 120- or 240-minute registration window, exclusive upper
   boundary. At closing, select from consenting synthetic applicants in a
   seeded shuffled order. Compare strict admission (all offered seats must
   fill) against flexible admission (all primaries required, up to the agreed
   maximum number of backups). The latter must be agreed before enrollment,
   not substituted without consent.
2. **Invitation and check-in:** accept or decline, 60 or 180 logical minutes
   after invitation. Arrival at the exact deadline is late.
3. **Freeze:** all primaries must be ready or properly replaced. A backup can
   fill an explicit decline, or a missing seat at the cutoff. Ready backups
   are prioritized by original selection order. If a primary's response is
   still pending, wait; no reading events from the future. If the panel can
   be formed earlier, freeze immediately. Once frozen, no roster replacement.
4. **Review:** when a dispute and complete evidence are present, frozen
   reviewers have independent response delays and review work times. Valid
   completion must occur before 360 or 720 minutes from invitation.
   Completion threshold = 5 of 7 or 7 of 10. This is not agreement on an
   outcome, a human-identity proof or a Bitcoin authorization.
5. **Account:** each timely check-in earns 250 sats, regardless of whether a
   review is required. Each eligible completed review earns 6,000 sats total,
   including the minimum. No duplicate or uninvited credit. No penalty for
   voluntary decline or absence; no forfeiture or principal-release code.
   Insufficient evidence, panel or completed reviews leads to modeled referral.

## Inputs and coverage

256 configurations × 250 shared seeded inputs = **64,000 synthetic case
records**, not independent empirical observations. Each input has 500
synthetic IDs, a shuffled selection order, uniform enrollment time 0–239,
2% or 5% opt-in, 10% nominal declines, 20% nominal disputes, 90% complete
evidence, 90% review-validity assumption and 3–30 minutes work. Both check-in
and post-freeze review response have uniform delay 0–899 minutes (slow), or
the same random draws scaled to 0–239 minutes (fast). The fixed seed set
contained 50 disputes. These are deliberately broad stress assumptions,
not observed behavior. B2 used different fixture generation: counts should
not be interpreted as a controlled before/after improvement between B2/B3.

Panel size 7 or 10, one or two offered standbys; enrollment 2h or 4h;
check-in 1h or 3h; review 6h or 12h; two opt-in levels, timing profiles and
admission policies. All use the same fixed reward pair, not a demand curve.
Only simulation records and integer credits are generated.

## Results: the actual bottleneck is readiness

4h enrollment, 3h check-in, 12h review, faster assumed response profile,
two offered backups, out of 250 total and 50 disputed inputs:

| Panel | Opt-in | Policy | Offers admitted | Disputes admitted | Review threshold reached |
|---|---:|---|---:|---:|---:|
| 7+2 | 2% | All 9 required | 168 | 39 | 18 |
| 7+2 | 2% | 7 required, up to 2 reserves | 214 | 47 | 20 |
| 10+2 | 2% | All 12 required | 72 | 14 | 2 |
| 10+2 | 2% | 10 required, up to 2 reserves | 136 | 33 | 4 |
| 7+2 | 5% | Flexible | 250 | 50 | 14 |
| 10+2 | 5% | Flexible | 250 | 50 | 8 |

Flexible admission increased enrollment; it did **not** solve readiness.
At 5% opt-in, even all 250 admitted offers did not mean all disputes could
be reviewed. The seed pairing and changing eligibility pools mean a higher
opt-in can select different participants: do not infer a lower opt-in is
intrinsically better. At slow timing, 3h check-in and 12h review, neither
panel achieved a threshold in the listed configurations.

For 7+2, flexible admission, 5% opt-in, 4h enrollment and faster timing:

| Check-in | Review deadline | Full roster frozen / 50 disputes | Review threshold / 50 |
|---|---|---:|---:|
| 1h | 6h | 0 | 0 |
| 1h | 12h | 0 | 0 |
| 3h | 6h | 14 | 6 |
| 3h | 12h | 14 | 14 |

The 14 frozen panels in the 3h case froze after a mean 174.1 logical
minutes; 18 substitutions occurred across these 14 panels. The remaining
36 disputes did not freeze. Increasing the review deadline alone cannot
repair a missing roster.

At 7+2, 250/6,000: reserve 54,000 sats. Full nine check-ins without dispute
cost 2,250; seven complete reviews and two checked-in reserves cost 42,500.
Those remain bounds conditional on the specified activity, not realized
economic fees. At 10+2 the analogous amounts are 72,000 / 3,000 / 60,500.
Actual B3 synthetic credits reconcile separately for each case and do not
include network fees. Sponsor splitting is checked at 0/33.33/50/100% buyer
share, integer remainder to seller.

## Decision

Keep 7+2 as the baseline, **not an approved production SLA**. Offer a
negotiated flexible enrollment option only where both parties agree to it.
The next experiment should use pre-declared availability slots and a separate
confirmation before any financial commitment, and stress concurrent cases
competing for the same people. No claim that a person who registered will be
available, or that a check-in authenticates a unique human. A physical
delivery dispute's actual evidence and legally sound recovery remain outside
the B3 model. Preserve funds outside this experiment; no mainnet deployment.

## Verification

- Rust 1.100.1, Linux, fmt and Clippy PASS, 15/15 focused tests in debug and
  release. During development a fixture incorrectly expected the slower
  standby despite another already being ready; corrected the fixture to
  reflect actual order and verified the expected causal behavior. Clippy also
  caught a needless range loop in a test; corrected.
- 64,000 records, 256 configurations, 256,000 modeled sponsor-split checks.
  Independent readback verified unique invited/check-in/roster/review IDs,
  no future roster admission, deadline bounds, exact credits/splits and
  aggregates. Two runs byte-identical.
- [Receipt](evidence/dynamic-standby-b3-receipt.json) ·
  [Aggregate](evidence/dynamic-standby-b3-aggregate.json) ·
  [Runnable Rust code](../experiments/satsisquorum-dynamic-standby/README.md).
- Limitations: no correlated outage or simultaneous cases in this increment;
  B2 tested correlated outage separately. No signatures, secure lottery,
  persistence, authentic messages, on-chain authorization or Lightning
  payment. Windows reproduction passed 25 December; independent human pilot pending.
