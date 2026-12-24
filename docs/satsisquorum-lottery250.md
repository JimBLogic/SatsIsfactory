# SatsIsquorum: 250 synthetic transactions, eligibility and stake accounting

**Offline test only.** No real CAPTCHA attempts, solving, bypass, public Nostr
identities, Lightning hold invoices or funds. Bot/human labels and all pass
probabilities are inputs chosen for this hypothetical run, not measurements.
This fixture models stable eligibility state over sequential cases, not
concurrent human arbitration or independent real-world trials.

## Fixed reproducible lottery

- 500 stable synthetic fixture identities (350 human-labeled, 150 bot-labeled).
  Buyer and seller excluded from the per-case 498 candidate pool.
- Seed `0x5361747332353021`, SplitMix64 with rejection-sampled range selection
  and Fisher–Yates without replacement. This permits replay of the test;
  it is **not** an unpredictable or unbiased production jury lottery. Freeze
  the eligible roster before selection, record ordered alternates, replace
  only before voting. Real selection will require independently verifiable
  entropy and auditable roster commitments.
- 250 transactions, with principal sampled from 10m / 50m / 100m sats. The
  actual draw gave 86 / 87 / 77 cases. 5/7 with five standby positions below
  100m; 7/10 with six standbys from 100m.
- Logical slot advances uniformly 1–6 blocks between cases. Each case draws
  human volunteer rate 25–100%; bot activity probability 35% (87 active cases
  in this run), and if active a bot opt-in rate uniformly 0–50%.

## Hypothetical checkpoint inputs

| Checkpoint | Human-labeled pass assumption | Bot-labeled pass assumption |
|---|---:|---:|
| Enrollment | 95% | 25% |
| Check-in | 93% | 35% |
| Before a vote | 97% | 20% |

First difficulty: an applicant may withdraw and recover the modeled stake,
or choose one retry (hypothetical retry choices 50% human label, 80% bot
label). Only a second failure in the same application triggers a 144 logical
block eligibility cooldown and forfeiture of the modeled stake. At expiry that
stable fixture key may re-enter. 144 blocks corresponds to 24 hours at nominal
10-minute block spacing, not a guarantee of 24 wall-clock hours. Failures
also affect human-labeled participants; they are not proof of wrongdoing.

Stake assumption: `max(1, floor(floor(principal_sat/1000)/jury_size/10))`,
which is 142 / 714 / 1,000 sats in these three principal profiles. A first
failure followed by voluntary withdrawal refunds the reservation; all
nonforfeited reservations are released. On a second failure the model moves
that reservation to a separate case-specific penalty pool. It is divided into
equal whole sats among selected participants who cast valid modeled votes,
without regard to their vote or whether quorum was reached. Residue stays
unspent; no voters means the entire pool remains unspent. Operator commission
is zero. This is separate from the 0.1% nominal buyer-funded reward. There
are no actual Lightning reservations or penalties, no proofs of affordability
from the 500 actor channel model, and no integration with real HTLCs.

## Observed results for this one synthetic trajectory

| Measure | Observed fixture result |
|---|---:|
| Cases with full roster and attendance quorum possible | 250 / 250 |
| Modeled valid participation events | 1,885 |
| Modeled abstentions after readiness | 96 |
| Cases with at least one bot-labeled ready participant | 3 |
| Cases with numerical bot-labeled quorum | 0 |
| First failures: human label / bot label | 5,527 / 969 |
| Withdrawals with refund: human label / bot label | 2,765 / 184 |
| Second failures: human label / bot label | 249 / 689 |
| Temporary cooldown starts | 938 |
| Active cooldown exclusions across case slots | 33,495 |
| Cooldown expiry re-entries | 754 |

These are event counts, not counts of unique people. All 250 modeled
participation quorums also succeeded under the assumed 95% participation draw.
No actual signed ballot, verdict, factual truth or settlement was exercised.
No no-quorum case occurred in this particular trajectory; unit tests exercise
the zero-voter and fewer-than-quorum pool arithmetic independently.

| Stake ledger (synthetic sats) | Amount |
|---|---:|
| Cumulative reservations across independent application events | 29,763,476 |
| Released/refunded | 29,238,460 |
| Forfeited into separate case pools | 525,016 |
| Pool redistributed to modeled valid participants | 524,778 |
| Audited retained rounding residue | 238 |
| Operator commission | 0 |

Both accounting identities reconcile exactly: reserved = released + forfeited;
forfeited = distributed + retained residue. The stake amounts are **modeled**
reservations, not cumulative debits against the 500 actual mined addresses or
open channels. Human-labeled second failures account for **143,180 sats**
(27.27% of confiscation); bot-labeled second failures account for 381,836 sats.
The model raises a fairness and incentive question, not a real-world detection
rate. Redistribution may directly reward others' exclusions. The largest
per-voter bonus in this run was 2,499 sats (case 237). Do not conclude that
zero observed bot quorums means zero risk, or that a failing CAPTCHA justifies
real forfeiture.

## All 250 cases, inspectable and reproducible

- [Compact per-case CSV — draws, panel/standby/voter indices, checkpoint counts, cooldowns and stakes](evidence/satsisquorum-lottery250-cases.csv).
- [Exact assumptions, aggregate counts and report hashes](evidence/satsisquorum-lottery250-summary.json).
- Full frozen rosters, per-checkpoint events and cooldown history are recovered
  by `Run-SatsIsquorum.cmd` (`offline-report.json`, `lottery250_model`) or
  `cargo run --manifest-path experiments/satsisquorum/Cargo.toml --locked --offline`.
  The compact CSV keeps all 250 case inputs and selected results, but not every
  candidate-event record. Fixture indices are zero-based; `H` and `B` are the
  model labels, not observed personal identities. `index:expiry` denotes an
  imposed cooldown and its exclusive ending height.

The 250 cases are one correlated sequential experiment with persistent
cooldowns; they must not be used as 250 independent trials to estimate an
empirical attack probability. See the [private coordination lab](satsisquorum-lab.md)
and [500 actor economy](satsisquorum-500.md) for separate verified stages.

See the [independent roundtable and fixed-trace sensitivity](satsisquorum-roundtable.md).
