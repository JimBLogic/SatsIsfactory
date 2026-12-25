# B1 · Standby market, conditional review and negotiated sponsorship

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

[![B1 seeded availability and review research](../assets/diagrams/standby-market-b1.svg)](../assets/diagrams/standby-market-b1.svg)

## Research question and fixed fixture

Can two strangers reserve reviewer availability inexpensively when a trade
is accepted, compensate only completed review when it is disputed, and
allocate costs between buyer and seller without affecting selection or
principal control? This is a new independent offline economic/policy fixture,
not implementation of actual wallets or post-funding substitute spend rights.

The fixture uses 500 imaginary identifiers, excludes two party IDs, and
performs a deterministic seeded shuffled selection without replacement among
synthetically eligible opt-ins. This reproduces the model, not an unbiased
production lottery, proof of humanity, real attendance or independent
reviewer ownership. No reward for unselected applicants, no chance-based
entry fee, no public accounts and no actual CAPTCHA.

Every selected role can earn 250 sats for the explicitly qualifying
lightweight check-in. A full valid timely review earns **6,000 total**,
not 6,250. A tested partial-work assumption earns 1,500 total. These are
fixed voluntary offer assumptions, not salaries or demonstrated market
rates. No continuous guard duty, surveillance, automatic guilt, no-show
slashing or penalty transfer. A later absence does not erase earned
check-in credit. The buyer's synthetic acceptance closes review budget
accounting only; it has no principal spend authority.

On dispute, require evidence complete and enough responsive primaries or
alternates. Replace only before freezing the complete roster. Pay valid
timely review even if inconclusive or minority. If there is no directional
quorum, refer. The sampled vote directions do not attest facts; the
fixed 5/7 or 7/10 threshold only yields a nonfinancial recommendation.

| Fully verified scenario | 7+2 | 10+2 |
|---|---:|---:|
| No dispute (availability only) | 2,250 | 3,000 |
| All primary reviews + two idle substitutes | 42,500 | 60,500 |
| Conservative selected-everyone reserve | 54,000 | 72,000 |

All amounts in sats. The conservative reserve is a ceiling, not payable
cost. With this fixed frozen-roster rule, 42,500 or 60,500 is reachable and
the conservative excess remains unused. A future design allowing more
valid reviews across replacements must account for legitimate partial work;
the present model freezes before reviews and does not change authorized
Bitcoin spend keys. All unused amounts and credits are modeled only.
Mining, routing, custody, appeals and coordination costs are separate.

## Sponsor cost allocation

The same reserve and earned total may be split by mutual agreement before
funding. This is a commercial choice, not a way to influence jurors. The
test ledger performs four allocation views for every identical case,
without rerunning selection or affecting votes. Buyer share in basis
points is 0, 3,333, 5,000 or 10,000. For each integer amount, the buyer's
share is floored and the seller takes the exact remainder by explicit
fixture policy. Refund = contribution minus earned allocation.

Example: 7+2, all availability verified, cooperative close (2,250 earned):

| Party arrangement | Buyer reserve | Seller reserve | Buyer cost | Seller cost | Buyer unused | Seller unused |
|---|---:|---:|---:|---:|---:|---:|
| Buyer sponsors all | 54,000 | 0 | 2,250 | 0 | 51,750 | 0 |
| Shared equally | 27,000 | 27,000 | 1,125 | 1,125 | 25,875 | 25,875 |
| Seller sponsors all | 0 | 54,000 | 0 | 2,250 | 0 | 51,750 |

A seller can use sponsorship as a commercial signal but it does not
authenticate quality or constrain review. Publish only fixed reward and
necessary task scope; don't reveal payer or principal unless necessary.

## Bounded inverse slider: quote comparisons only

Candidate presets shift an offer from availability-weighted to
intervention-weighted. No actual market elasticity is known. The state
simulation below uses the 250/6,000 profile only; the slider calculations
are separately tested fixed quotes, not mutable funded terms.

| Min / max (inclusive) | 7+2 no dispute | 7+2 all 7 review | Conservative reserve | Mean if 5% disputed* |
|---|---:|---:|---:|---:|
| 750 / 5,000 | 6,750 | 36,500 | 45,000 | 8,237.5 |
| 500 / 5,500 | 4,500 | 39,500 | 49,500 | 6,250 |
| 250 / 6,000 | 2,250 | 42,500 | 54,000 | 4,262.5 |
| 100 / 6,500 | 900 | 45,700 | 58,500 | 3,140 |

*Quote-only conditional math, assuming full check-ins and all primary reviews
when disputed, no additional partial work. Not an empirical forecast.
A higher minimum can improve or fail to improve real availability; it
increases the no-dispute cost. The UI should show both endpoints, maximum
reserve and costs relative to principal. The fixture warning is based on
**reward reserve only**: green ≤0.5%, amber >0.5% and ≤1%, red >1%; network
and other costs must be included in any actual quote before consent.

## Measured synthetic run

32 regimes ×250 paired seeds = **8,000 modeled trajectories**, not 8,000
transactions or real people. Assumed opt-in 2% or 5% of 498 eligible IDs,
each selected check-in 95%, response 90%, complete evidence 90%, full
review 90%, partial 5%; dispute inputs 0/5/20/100%; optional common
outage 10%. Synthetic directional ballots 45% buyer, 45% seller, 10%
inconclusive, deliberately independent of actual evidence truth.
All inputs are fixed assumptions; the seeded realized frequencies differ.

| Examples, 250 cases each | 7+2 | 10+2 |
|---|---:|---:|
| 2% opt-in, no disputes: offers unfilled | 84 | 182 |
| 5% opt-in, no disputes: offers unfilled | 0 | 0 |
| 5% opt-in, no disputes: mean credit (sats) | 2,140 | 2,864 |
| 5% opt-in, 5% disputes assumed: mean modeled credit (sats) | 3,093 | 3,858 |
| 5% opt-in, all disputed: incomplete-response referrals, independent | 30 | 46 |
| Same with common outage regime | 52 | 65 |

The simulated acceptance fraction is not evidence that a reward level
causes it. Unfilled offers incur no reservation or credit. Availability
and economics do not validate reviewer judgment; no claim that a larger
panel guarantees a verdict.

Linux, Rust 1.100.1, pinned rand 0.8.8. **15 unit tests and one integration
test pass in debug and release**, formatting, build and strict Clippy PASS.
The integration test writes two fresh logs, compares bytes and verifies
every case and exact group/seed/principal mapping, refuses a changed copy
and an existing output directory. 8,000 final cases separately read back.
The 12 MB local per-case log is reproducible and is not committed;
[aggregate, hashes and source evidence](evidence/standby-market-b1-linux.json)
are published. Windows reproduction passed 25 December.

[Reproduction commands](../experiments/satsisquorum-standby-market/README.md).

## Next gate

Compare pre-agreed reoffers, limited availability slots and the slider
profiles with identical paired cases. Validate real volunteers only via
consented, nonfinancial tests before pricing. Integrate signed case,
reviewer and role-bound consent with A-series evidence, then separately
design/test authorized substitute signing and recovery in Regtest. No mainnet
funding or automated transfer. Payer sponsorship is not adjudicator
authority, and a referral is not a verdict.
