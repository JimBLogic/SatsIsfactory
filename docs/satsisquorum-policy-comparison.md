# SatsIsquorum: policy comparison after the independent review

**Scope: offline synthetic experiments, no real BTC, CAPTCHA, humans or
public Nostr activity.** Neither suite predicts empirical attack probability,
the truth of a verdict, or the real economic value of a reviewer.

## A. Same inputs, different suspension policies

Four deterministic seeds, 250 sequential cases per seed, three hypothetical
human checkpoint pass rates, three policies: 9,000 evaluations, 36 aggregate
rows. The same generated case inputs are held fixed between policies at each
seed/rate. The two pause policies intentionally share eligibility rules, so
identical quorum counts here isolate their monetary difference rather than
prove that monetary incentives have no behavioral effects in reality.

| Illustrative human pass rate | Forfeit + pause: human-label forfeits | Refund + pause: human-label forfeits | Quorum in either pause policy |
|---:|---:|---:|---:|
| 99% | 24,840 sats | 0 sats | 997/1,000 |
| 95% | 502,574 sats | 0 sats | 997/1,000 |
| 90% | 1,553,064 sats | 0 sats | 997/1,000 |

There were three no-quorum cases in each pause group; no spontaneous
zero-voter cases. Explicit zero-voter regression test passed. The refund/no
pause variant is an experimental control, not a proposal for a live system.

[Code, assumptions and reproduction](../experiments/satsisquorum-fair-policy/README.md)
· [Measured synthetic aggregate](evidence/satsisquorum-fair-policy.json).

## B. Individual finite balances

Replay the originally published exact 250-case trace across three finite
stake budget profiles, four nominal penalty rates (0/25/50/100%) and three
destinations (neutral hold, voter redistribution, refund to origin).
This is a fixed trace replay, not an updated choice model: affordability
filters the original voter roster; replacement behavior is not inferred.

[![Neutral hold with 1,000 initial sats per actor: retained quorums 250, 226, 209, 203 of 250; human-label net losses 0, 32,207, 59,235, 117,760 sats for 0%, 25%, 50%, 100% penalties respectively.](../assets/diagrams/learn-04-finite-balances.svg)](../assets/diagrams/learn-04-finite-balances.svg)

*Fixed-trace arithmetic only: higher penalties reduced retained original quorums here, not measured human behavior. Select the diagram to zoom.*

| Uniform initial stake budget 1,000 sats per actor; neutral hold | Balance denials | Retained original quorums | Human-label net loss |
|---|---:|---:|---:|
| Refund/0% | 0 | 250/250 | 0 |
| 25% | 3,680 | 226/250 | 32,207 |
| 50% | 6,024 | 209/250 | 59,235 |
| 100% | 7,409 | 203/250 | 117,760 |

All 36 comparisons conserve sats and clear outstanding reservations. With
the hypothetical 5m-sat dedicated per-actor budget, 100% neutral forfeiture
retains 250/250 original quorums, but costs human-labeled applicants 143,180
sats. Full voter redistribution makes that group gain 380,385 net, while
**66 individuals within it still lose**, with 238 sats retained in rounding
residue. That aggregate gain is not evidence that the policy is fair.
Refund to origin is equal to refund/0% in this sequential accounting replay.
Neutral hold is a hypothetical accounting destination, not a custody plan.

[Finite ledger code and reproducibility](../experiments/satsisquorum-finite-ledger/README.md)
· [All 36 comparisons](evidence/satsisquorum-finite-ledger.json).

## Next candidate: reward evidence of review, not a vote direction

- Before commitment, clear review obligations and time window; applicants
  may decline, withdraw or retry a difficulty without financial punishment.
- After an explicit accepted commitment, allow a grace period and substitute
  a standby if necessary. Record case-bound proof of performance, not a
  verdict that matches the majority.
- No payment for an incomplete workflow, duplicate submissions or absent
  review. A narrowly bounded stake deduction is a separate candidate only
  for objectively documented, appealable breach. An inaccessible or ambiguous
  challenge, technical failure, sincere dissent, or inability to determine
  physical truth is not by itself proof of breach.
- Pay valid reviewers regardless of buyer/seller outcome. Do not distribute
  another reviewer's penalties automatically to peers as a bounty; compare
  neutral disposition and refund before selecting any policy.
- Neither challenge success, signed messages nor a submitted explanation
  proves human identity or genuine reasoning. If evidence cannot establish
  performance, keep the financial state undecided and use an appeal/exit.
- Current recommendation: retain the existing baseline for comparison,
  prefer refund + pause for ambiguous failures, and study narrowly defined
  commitment breaches separately. No live policy is selected.

## C. Explicit commitment and review reward economics

A separate exact-arithmetic model evaluates 1,152 parameter combinations.
For a 50m-sat principal, 7 primary reviewers and a total reward budget of
0.1%, the individual reward is 7,142 sats. Illustrative time cost is 2,000
sats and the conditional probability of an objectively proven missed
commitment given incomplete work is 50%. All are hypothetical inputs.

| Reserved stake | Expected net, 95% work completion | Expected net, 75% completion | Expected net, 25% completion |
|---:|---:|---:|---:|
| 0 sats | 4,784.90 | 3,356.50 | -214.50 |
| 714 sats (10%) | 4,767.05 | 3,267.25 | -482.25 |
| 7,142 sats (100%) | 4,606.35 | 2,463.75 | -2,892.75 |

All figures in sats; arithmetic expectations, not measured earnings or
proof of deterrence. A cheap automated submission that satisfies the
objective criteria remains a problem; reliable evidence of actual review
and appeal governance have not been implemented. Do not equate cryptographic
message validity with reasoning or human identity.

[Model and equations](../experiments/satsisquorum-commitment-economics/README.md)
· [Compact exact report and full report digest](evidence/satsisquorum-commitment-economics.json).
Five additional unit tests and strict Rust lint pass; the entire report
regenerates byte-for-byte.

## D. Actual 500-participant channel target

The user requires at least 500 independently keyed participants and 500
simultaneously open, confirmed, usable Regtest channels, not a simulated
balance sheet. [LND resource preflight](../experiments/satsisquorum-500-preflight/README.md)
blocked 500 full LND nodes in this host: measured ~9.73 GiB total RAM, estimated
69.5 GiB incremental need plus 30% host reserve, ~1.56 GiB disk available vs
10 GiB planning guard. **No 500-node execution**; the earlier 30 actual channels
remain the verified transport milestone. [Actual preflight report](evidence/satsisquorum-500-preflight.json).

[LDK staged Rust architecture](satsisquorum-ldk-scale-plan.md) is a plausible
alternative using separate keys/stores and a shared runtime, with incremental
2/10/30/100/501-node gates. It is not compiled or benchmarked and a shared
runtime is not independent operator security. The 501-node target includes
500 participants plus a router; the 500-channel target remains explicit.

Verification: three Rust policy suites (14 tests total), strict formatting and
Clippy, exact aggregate JSON reproduction, plus five Rust resource guard
unit tests. No changes to the earlier laboratory policy or production behavior.

Next experiments: [review gates, signed receipts, appeal and common-outage comparison](satsisquorum-review-gates.md).
