# SatsIsquorum independent review: one critic, five responses

Scope: local, synthetic research only. We reviewed the actual 250-case trace,
not a real human population. No mainnet funds, public identities or CAPTCHA
measurements. The aim is to falsify assumptions, not defend the design.

## Critic

1. **Fairness:** human-labeled applicants accounted for 249 second failures
   and 143,180 sats of the 525,016 modeled forfeiture. A CAPTCHA error is
   not evidence of dishonesty.
2. **Identity:** independent keys do not establish independent people.
   The zero numerical bot quorums are conditional on assumed pass rates.
3. **Sampling:** one fixed seed and sequential cooldown history are not
   independent real-world trials. A frozen roster is not yet a production
   proof of unbiased selection.
4. **Incentives:** beneficiaries may gain from exclusions; the largest
   modeled bonus was 2,499 sats per voter. Conservation alone is not fairness.
5. **Scope:** arithmetic reservations are not actor-level balances;
   quorum attendance is not a correct verdict, and signatures cannot
   establish physical delivery.

## Five independent responses

| Perspective | Response and next acceptance criterion |
|---|---|
| Case lifecycle | Compare baseline with refundable stake and temporary pause; forfeiture needs objective evidence. Test zero voter, no quorum, withdrawal and refund independently. |
| Economics and liquidity | Compare penalty sensitivity and net gains/losses by role; add persistent actor balances and reservations, prevent double commitments, account for directional liquidity. |
| Identity and randomness | Key ownership is not personhood. Freeze an auditable roster, record selection commitments before independent entropy, validate signed ballots bound to the correct case and dossier. |
| Linux/Windows integration | First prove one isolated full contract with signed lifecycle, Core settlement and LN rewards; then repeat with persistent state and correlate independent receipts. |
| Evidence and privacy | Signed receipt is evidence of receipt, not acceptance. Use minimal redacted dossiers, scoped access, preserve inconclusive outcomes and an appeal route; verify isolation and duplicate handling. |

## Fixed-trace accounting sensitivity

The following is a replay of the **same 938 second-failure events** at
alternative forfeiture rates (whole-sat rounding per event). It does not
predict changes in applicant behavior or detection. No actual funds moved.

| Share of stake forfeited | Human-label loss (sat) | Bot-label loss (sat) | Total (sat) |
|---:|---:|---:|---:|
| 0% | 0 | 0 | 0 |
| 25% | 35,707 | 95,196 | 130,903 |
| 50% | 71,590 | 190,918 | 262,508 |
| 100% (baseline) | 143,180 | 381,836 | 525,016 |

The current rule remains the experimental baseline; it is not endorsed as
a deployment policy. The next comparison should include a neutral retained
pool or refunds rather than a reward tied to other participants' failures.
Re-run behavior with varied assumptions and many recorded seeds before
interpreting the relative merits. Do not equate modeled labels with people
or use the experiment to justify punishing real CAPTCHA errors.

## Integration order

1. Compare fairness and reward policies; preserve the exact baseline.
2. Bind reservations to finite synthetic balances; require conservation per
   actor and across concurrent reservations, not just per-event arithmetic.
3. Integrate signed case-scoped votes and evidence; validate the no-quorum
   and withdrawal paths.
4. Exercise a complete isolated settlement and Lightning reward lifecycle.
5. Reproduce in Windows/Docker, including a restart, before expanding scale.

Evidence: [250-case report](satsisquorum-lottery250.md) ·
[case CSV](evidence/satsisquorum-lottery250-cases.csv) ·
[private lab scope](satsisquorum-lab.md).

See the [policy comparisons and scale preflight](satsisquorum-policy-comparison.md) for the next experiments.
