# SatsIsquorum review gate: attention, commitment, evidence and appeal

Research-only candidate, local synthetic tests. A valid signature authenticates
a statement; an attention check cannot prove the identity, truthfulness or
actual reasoning of a reviewer. No actual CAPTCHA interaction, commercial
evidence, public accounts or funds.

## Candidate flow

```mermaid
flowchart TD
    A["Apply: no stake"] --> B["Attention and accessibility check"]
    B -->|Pass| C["Clear terms & voluntary commitment"]
    B -->|First difficulty| D["Retry or leave: no loss"]
    D -->|Retry passes| C
    D -->|Second difficulty or withdrawal| E["Pause or leave; no sats lost"]
    C -->|Decline| E
    C -->|Accept| F["Bounded simulated stake reserved"]
    F --> G["Review case-scoped evidence"]
    G -->|Valid review receipt| H["Vote: buyer, seller, split or inconclusive"]
    H --> I["Reward for completed work; not direction"]
    G -->|Incomplete or uncertain| J["Grace, standby if still pre-vote, appeal"]
    J -->|Unproven, accepted appeal or technical fault| K["No review reward; refund stake"]
    J -->|Objectively proven miss after appeal window| L["Bounded modeled penalty"]
    I --> M["Count authenticated distinct ballots"]
    M -->|No quorum| N["Fallback/appeal; no inferred verdict"]
    M -->|Quorum| O["Candidate verdict; no funds authorized"]
```

The attention-stage outcome is an abstract fixture, not a classifier or
a CAPTCHA design. Avoid a hidden contradictory instruction or penalty merely
for an incorrect response. Clear alternatives and a retry are especially
important for screen readers, low bandwidth, fatigue and language differences.

Before binding anyone to an obligation we must disclose the exact expected
work, time limit, stake, refund, evidence and appeal requirements; their
explicit acceptance is separate from application readiness. A response that
does not satisfy an objective case-bound requirement should not earn a
review reward. A mismatch does not by itself prove fraud or justify
confiscation.

Review reward, quorum, factual verdict, and principal settlement are
separate. A minority voter who completed the required work should receive
the same compensation as an eligible majority voter; neither should profit
from another reviewer's exclusion. A no-quorum case must not silently become
a buyer win, seller win or automatic split. No protocol authority is granted
by these tests.

## Relationship to previous experiments

- [Fixed-input fairness and stake comparison](satsisquorum-policy-comparison.md).
- [500-channel architecture goal](satsisquorum-ldk-scale-plan.md), not reached.
- The previous results are conditional on chosen fixture inputs and do not
  measure human attention, automated completion or real dispute outcomes.

## Signed receipt fixture (verified in Linux)

`cargo run --manifest-path experiments/satsisquorum/Cargo.toml --locked --offline --bin review_receipt`
runs an offline Nostr-signature fixture. Eight signed dossier commitments,
71 signed completion assertions and 64 signed ballots verified;
15 invalid/mismatched/repeated fixture submissions rejected.

[![Signed fixtures: five seller and two buyer votes reach 5/7; four seller and three buyer do not. Seven seller, one buyer, one split and one inconclusive reach 7/10; six seller, two buyer, one split and one inconclusive do not.](../assets/diagrams/learn-07-quorum.svg)](../assets/diagrams/learn-07-quorum.svg)

*Matching ballots, not physical truth or Bitcoin spend authority. The four rows are specific fixture cases A1, B1, D and E. Select the diagram to zoom.*

| Round | Authenticated completion assertions | Authenticated ballots | Candidate tally |
|---|---:|---:|---|
| A, 1 | 7 | 7 | 5 seller / 2 buyer |
| B, 1 | 7 | 7 | 4 seller / 3 buyer, no quorum |
| A, 2 | 7 | 0 | No quorum |
| D | 10 | 10 | 7 seller: recommendation |
| E | 10 | 10 | 6 seller: no quorum |
| F | 10 | 10 | 7 inconclusive: referral |
| G | 10 | 10 | 7 split: recommendation without amount |
| H | 10 | 10 | 6 split: no quorum |

The signing code binds the exact required fields, roster, case, round and
dossier event ID; it **does not authenticate actual evidence contents or
a real review**. A completion body is an assertion, not a proof of
reasoning, evidence inspection, time spent or human identity. The extended fixture supports buyer/seller/split/inconclusive for both 5/7 and 7/10; split is a recommendation without an allocation, and inconclusive or no quorum has no principal outcome. No reward, penalty or principal
settlement is executed. All keys are ephemeral local fixtures.

[Exact aggregate](evidence/satsisquorum-review-receipt.json) ·
[Independent review and acceptance gates](satsisquorum-attention-review-decision.md).

## Lifecycle and appeal fixtures (verified in Linux)

The [standalone Rust lifecycle](../experiments/satsisquorum-review-lifecycle/README.md)
models two free opportunities per checkpoint, explicit commitment, a
144-logical-block voluntary pause, protected grace and appeal, replacement
before the panel freezes, and no-quorum referral. Twelve unit tests pass.

**Independent critique caught a real state-machine bug:** an arbitrarily late
miss notice could close grace and appeal at once. The revised fixture accepts
notice only during the explicit notice window; delayed/absent notice refunds
the entire deposit, while grace starts from actual timely notice and appeal
starts from actual opening. The new boundary tests show that delayed appeal
opening cannot shorten the appeal window. These are logical fixture times,
not policy recommendations or wall-clock guarantees.

| Abstract scenario | Simulated deposit reserved | Returned | Penalty | Review reward eligibility |
|---|---:|---:|---:|---:|
| Accessibility/technical difficulty and withdrawal before commitment | 0 | 0 | 0 | 0 |
| Complete review | 100 | 100 | 0 | 1,000 |
| Objective miss with pending appeal | 100 | 0 (held) | 0 | 0 |
| Successful appeal | 100 | 100 | 0 | 0 |
| Late or absent notice | 100 | 100 | 0 | 0 |
| Assumed objectively proven miss after grace and appeal | 100 | 0 | 100 | 0 |

All values in synthetic sats; the proof and appeal decisions are abstract
fixtures, not independent evidence services or actual transfers.
[Recorded report](evidence/satsisquorum-review-lifecycle.json).

## Correlated availability and review compensation (verified in Linux)

The [standalone outage model](../experiments/satsisquorum-outage/README.md)
covers 192 comparisons of 250 sequential cases each: 48,000 modeled
case evaluations, with paired random inputs. This first correlated
fixture affects one of five participant groups; it does not yet test
the preregistered 25/50/100% disruption grid, actual human availability
or independent verified proof.

Illustrative 10k stake budgets, 25% penalty for assumed proven misses,
2,000 modeled cases per group:

| Panel | Independent quorum | Common-shock quorum | Common-shock technical pauses | Review credit even without quorum (additional liability) |
|---|---:|---:|---:|---:|
| 5/7 | 1,554 | 1,475 | 291 | 10,924,200 sats |
| 7/10 | 1,597 | 1,510 | 290 | 10,930,000 sats |

The additional liability is relative to the quorum-only payment control,
across all 2,000 cases. It is not a real payout, nor a fee per single case.
Correlated issues reduce availability under assumptions; confiscation did
not improve attendance at the 10k budget with fixed draws. The model cannot
infer behavioral effects. The 1k budget profile has unavoidable
affordability denials for some amount/panel combinations. All deposit
accounting reconciles; the modeled reward budget is external liability.
Six unit tests pass. Together with the signed fixture and lifecycle, 19 new unit tests pass; strict formatting and Clippy all pass, and the reports reproduce exactly.
[Compact evidence](evidence/satsisquorum-outage-summary.json).

## Next integration gate

Join the three independent fixtures with one case-scoped authenticated
review, funding from bounded actual local Regtest balances, and safe
refund/no-quorum/appeal semantics. Do not equate signed assertions or
simulation balances to settlement. Actual human workflow and independent
appeal evidence remain unverified. No actual 500-node channels have been
opened; see [LDK architecture target](satsisquorum-ldk-scale-plan.md).

Next: [signed case intent, accounting cross-check and actual transport](satsisquorum-case-integration.md).
