# CypherLab v2 · exact economics, competition and shared juries

**Status: local mathematical experiment, not financial advice, proof of operational security or a fraud forecast.** All amounts are expressed exclusively in sats. Percentages and rates are replaceable assumptions; users, third-party fees, actual availability, fraud intentions and Nostr or Lightning behavior have not been measured. No network, RPC, keys, funds, APIs or third-party dependencies.

## Run on Windows

From the repository root (Python 3.12 or later):

```powershell
py -3.12 scripts/economics_v2.py
py -3.12 scripts/economics_v2.py --amount-sat 100000000 --jury 10
py -3.12 scripts/economics_v2.py --jury 7 --pool 100 --bad 20 --turnout 95/100 --malicious-turnout 0 --common-outage 1/1000 --independent-dissent 5/100
py -3.12 scripts/economics_v2.py --amount-sat 50000000 --buyer-bond-bp 100 --seller-bond-bp 100 --operator-bp 2 --wage-sat 10000 --dispute-rate 1/100 --monthly-disputes 29
py -3.12 scripts/economics_v2.py --matrix
py -3.12 -m unittest discover -s tests -p test_economics_v2.py -v
```

On Linux/macOS, replace `py -3.12` with `python3`. The `--help` command explains the options. `--jury 1` exists exclusively as a theoretical single-arbitrator comparison, not as the CypherLab proposal. `--jury 7` sets 5 signatures; `--jury 10` sets 7. The model does not itself choose the amount threshold for either option.

JSON output is deterministic: every rational result contains `exact` (numerator/denominator) and `decimal`. The decimal value is a human-readable representation with limited precision, never the basis for an internal decision. The matrix contains 8 amounts × 3 sizes × 3 dispute rates × 3 risk profiles = **216 scenarios**; 144 correspond to the 5/7 and 7/10 designs, and 72 to the single-arbitrator comparator.

### Units

- 1 basis point (bp) = 0.01%. 2 bp = 0.02%. A cost of 10,000 sats on 50,000,000 sats equals 2 bp.
- `1/100` = probability 1%. `0.01` also works.
- Settleable fees are rounded up to integer sats; mathematical expectations may contain fractional sats.
- `null` means impossibility or absence of a value under the assumptions, not that it is free.

## Initial assumptions, not empirical results

| Variable | Experimental baseline |
|---|---:|
| Principal | 50,000,000 sats |
| Eligible jurors / malicious keys | 100 / 10 |
| Conditional honest attendance | 90% |
| Conditional malicious attendance | 100% |
| Common outage of entire panel | 0.1% |
| Common evidence inducing error | 1% |
| Disputes per agreement | 1% |
| Paid work per participating arbitrator | 10,000 sats |
| Selections per case | 7 |
| Operator fee | 2 bp |
| Cooperative network / additional dispute network fees | 3,000 / 2,000 sats |
| Juror routing allowance | 10 bp on wages, approximation |
| Party bonds | 100 bp each |
| Annual liquidity opportunity cost | 5% |
| Lockup with/without dispute | 14/3 days |
| Proportion of principal lost with an incorrect decision | 100% (conservative stress test) |
| Additional irreversible loss without quorum | 0 (lossless exit assumption; does NOT exclude lockup) |

Network fees are scenario variables, not estimates for a real date or promises. Funds a seller locks into inventory, shipping or work are not modeled automatically: the estimated seller burden is a partial lower bound.

## What can be demonstrated by calculation

### 1. Juror selection and possible blocking

The probability of drawing exactly k malicious keys when selecting n without replacement from N keys, M malicious, is:

```
P(K=k) = C(M,k) C(N−M,n−k) / C(N,n)
P(key capture) = sum[P(K=k), k >= q]
```

The model combines this selection with binomial attendance distributions for honest and malicious jurors. A common outage has a separate probability c and affects everyone. A common misleading-evidence assumption u causes all attending honest jurors to err in the same direction. The independent-dissent parameter allows votes to be split across three pre-agreed outcomes (for example buyer, seller or partial). Malicious jurors vote in coordination for one incorrect outcome; no actual criminal intent is simulated.

Because q > n/2, only one of the three outcomes can reach q votes. Correct outcome, incorrect outcome and insufficient quorum are distinguished, summing to exactly 1. A quorum does not establish material truth. There is no objective percentage without data about evidence, operators and jurors.

| Profile (conditional on dispute) | Panel | Error | No quorum |
|---|---:|---:|---:|
| Baseline | 1/1 | 10.7992% | 9.0910% |
| Baseline | 5/7 | 0.9861% | 12.7514% |
| Baseline | 7/10 | 0.9903% | 9.8750% |
| 5% common outage | 5/7 | 0.9377% | 17.0309% |
| 5% common outage | 7/10 | 0.9417% | 14.2955% |
| 30 malicious, 80% honest attendance, 10% misleading evidence | 5/7 | 11.5534% | 58.5413% |
| Same hostile scenario | 7/10 | 10.2541% | 64.4170% |

**Important negative finding.** In the baseline scenario, even perfect honest attendance cannot reduce the 5/7 no-quorum risk below 1%: blocking minorities casting opposing votes do not disappear by increasing attendance. Increasing the jury to 10 is not automatically effective. The script calculates the exact attendance threshold on a 1 bp grid, or returns null if the target cannot be reached.

Readiness can be improved beforehand: at 90% independent attendance, 7 invitations for 7 seats → 47.83%; 12 invitations for 7 → 99.9459% (excluding common outage). But this calculation is valid only **before funding** and assumes candidates with the stated attendance. Do not replace keys in a funded contract based on any promise from the coordinator. The no-quorum exit must be agreed and signed before deposit, without presuming guilt or automatically redistributing disputed property.

With individual honest dissent of 1%, 5% and 20%, keeping other baseline 5/7 assumptions unchanged, no-quorum increases to 14.1069%, 20.0603% and 46.6058%, respectively. The bottleneck is not merely identity or attendance; objective evidence also matters.

### 2. Service economics and competition

50,000,000 sat baseline case:

| Item | Sats |
|---|---:|
| Operator fee (2 bp) | 10,000 |
| Cooperative network fee | 3,000 |
| Cooperative total | 13,000 |
| Maximum juror reserve (7 × 10,000) | 70,000 |
| LN routing reserve | 70 |
| Additional dispute network fee | 2,000 |
| Total if disputed | 85,070 |
| Expected fees/network cost with 1% disputed | 13,720.7 |

The expected cost of 13,720.7 sats is not the amount that must be available for an 85,070 sat case.

Opportunity cost is locked principal/bond × annual rate × days / 365. Both parties are estimated separately. Assuming a 50/50 split of fees and wrong-decision loss, expected buyer and seller burdens are approximately 30,839.95 and 9,538.58 sats. Compare each against the cost and expected losses of its alternative. If it only benefits one party, the bilateral hypothesis fails. Adjust the arguments `--outside-buyer-cost-sat`, `--outside-seller-cost-sat`, `--outside-buyer-loss-sat`, `--outside-seller-loss-sat` for a simple alternative; do not enter provider rates as if measured.

Competition, assuming a fixed cost of 100,000 sats/month and variable cost of 2,000 sats/agreement:

| Service margin | Operator price | Contribution per agreement | Agreements/month to break even |
|---|---:|---:|---:|
| 1 bp | 5,000 sats | 3,000 sats | 34 |
| 2 bp | 10,000 sats | 8,000 sats | 13 |
| 3 bp | 15,000 sats | 13,000 sats | 8 |

Arbitrator compensation and network fees are payments to third parties, not operator revenue. If contribution is negative, increasing volume does not fix the deficit. Actual infrastructure, licensing, support or compliance costs were not estimated.

### 3. The availability paradox

A pool of 100 keys and 7 seats needs 29 disputes/month for two expected assignments per key. Uniform selection at each dispute, independent between cases:

```
E[jobs] = d·n/N
P(no assignments) = (1−n/N)^d
P(≥2 assignments) = 1−P(0)−P(1)
```

With 29 disputes: 2.03 assignments/month; 12.19% receive none; 61.20% receive two or more. At 10,000 sats/job, expected gross compensation is 20,300 sats. A 20 min review pays 30,000 sats/h of active work; if every candidate reserves 20 h/month, expected gross compensation per hour of availability is only 1,015 sats, before costs. This is not a guaranteed wage.

| Hypothetical dispute rate | Required monthly agreements |
|---|---:|
| 0.1% | 29,000 |
| 0.5% | 5,800 |
| 1% | 2,900 |
| 2% | 1,450 |
| 5% | 580 |

The preferred solution does not aim to increase disputes. A shared, interoperable pool across services, legitimate occasional verification tasks, short shifts and compensation for work (or an agreed availability reservation) on Lightning. An unselected juror recovers their stake under the agreed conditions; this model neither implements nor verifies custody or settlement of such a stake.

### 4. Bonds, Sybil attacks and fabricated disputes

With gain G, confiscatable bond B, probability p of detecting a demonstrable violation, cost C:

```
EV_fraud = (1−p)·G − p·B − C
```

The minimum integer bond that makes EV strictly negative is calculated. Example: G=100,000, B=5,000, p=80%, C=500 → EV=+15,500 sats; strict minimum 24,376 sats. With p=0 and positive net gain, no finite bond deters the behavior. Penalizing honest minorities just because they disagree with the outcome would change the nature of the service, not solve detection.

Without sufficient identity cost, a refundable bond does not prevent an actor from creating many keys. Assuming 100 honest keys + 10 fake keys, 7 seats, 29 cases, 10,000 sats per job, 20,000 stake per key, 5% annual cost, 30 days, 100 sats/assignment effort and 100/key admission: 200,000 sats of liquidity locked, not spent; expected EV of the Sybil actor ≈ +180,878 sats. This does not mean such an attack exists in a deployed system. It means these isolated economic rules do not deter it.

Fabricating a dispute creates no profit from collecting one's own fees if the actor pays 100% of juror costs and all other fees. If the actor only pays 50% and controls all seats, profit may exist under these assumptions. The model distinguishes both cases and rejects equating the number of keys with the number of people. Penalties must be based only on objective violations with a verifiable procedure; lack of quorum and network silence are not evidence of wrongdoing.

## Protocol experimentation criteria

1. **Cooperation first.** Test principal held by the contract, not the operator; signed agreements; both parties settle; network fees paid without charging for jurors.
2. **Then failure tests.** Key selection before funding; 5/7 and 7/10 voting; opponents, absences, split votes, lost evidence and operator failure. Verify on-chain outcomes separately.
3. **Without a safe exit, the case is not viable.** Demonstrate an agreed recovery path with time limits and no unjustified confiscation; charging for the service does not confer unilateral power.
4. **Settle real LN incentives only with Regtest balances.** Demonstrate partial failure, idempotent retries, no duplicate payment and correspondence with participation. Model variables do not guarantee that a cryptographic confiscation primitive or a payment conditioned on on-chain confirmation exists.
5. **Keep fees and tests lightweight.** Measure real fees and durations in the laboratory, never estimate fraud rates from Regtest; maintain a synthetic, non-sensitive dataset.
6. **Do not certify privacy of material evidence by its hashes.** Mitigate correlation and physical-address exposure before any arbitrator receives evidence.

In summary: exact calculation can eliminate weak hypotheses; it does not turn hypothetical probabilities into security or demonstrate a viable arbitrator marketplace. The reasonable minimum test remains small, on Regtest, without real funds and with safe recovery verified in advance.

## Evidence from this review

Python 3.12.16; 26 unit regression tests passed, including complete enumeration of small populations and three outcomes, exact partition verification and attendance-threshold search. Baseline CLI and matrix executed; 216 rows. Docker was not started, no provider was queried and no funds were moved. Tests were executed in memory with complete sources because of the read-only environment; on a local PC they run exactly through unittest discovery as above.
