# Missions and test log

> Historical experiment plan; the status below describes the original baseline. For subsequent verified results, see [Phase 3](rust-phase3.md), [Phase 4](rust-phase4.md), and [Phase 5](phase5-ladder.md).

**Protocol tests: NOT TESTED.** The offline economic model has been executed and verified; it does not run Bitcoin/LND. All protocol tests must run only on private Regtest with synthetic data.

| ID | Hypothesis | Test | Acceptance criterion |
|---|---|---|---|
| LN-01 | Multihop payment is viable | Buyer → Router → Seller, 10k sat invoice | Success and balance changes consistent with payment + fee |
| LN-02 | Lack of liquidity causes safe failure | Request an invoice larger than effective liquidity, without alternate routes | Payment does not settle; no loss of principal; record reason |
| LN-03 | An offline router prevents the only route | Stop Router, attempt a small payment, restore and retry with a new invoice when appropriate | First attempt fails/does not settle; second succeeds if state permits |
| LN-04 | Network survives a controlled restart | Stop and start existing network | Node identities, channels and balances persist |
| HTLC-01 | A hold invoice should not lock funds indefinitely | Create/settle or cancel an expiring test invoice and record state | Expected resolution; no unexpectedly held balance; depends on version/API |
| REP-01 | PoW increases spam cost | Compare generation of test events at known difficulties | Measure cost/latency and cost for honest users; do not confuse it with proof of identity |
| ECO-01 | Bilateral bonds may limit losses | Accounting simulation with an honest actor and an attacker | Balance conservation; bounded losses; record false positives and incentives |
| ARB-01 | A quorum limits conflicting certificates | Compare 2/3, 4/5, 5/7, 7/10 and a single arbitrator; combinatorial intersection | Distinguish intersection, capture, blocking and actual consensus; do not confuse with implemented BFT |
| ARB-02 | A majority can be wrong | Ambiguous-evidence and collusion tests | Do not equate majority with reality; document appeal mechanisms |
| DLC-01 | Multiple attesters may condition settlement | Reading, formal design and future Regtest outcome test | No release outside agreed outcomes; expiry and refund defined |

## Test template

```text
ID:
Date and version:
Machine / environment / network: personal, regtest
Hypothesis:
Preconditions:
Steps performed:
Test balances before:
Test balances after:
Evidence (no credentials):
Result: PASS | FAIL | NOT TESTED
Limitation / interpretation:
Next action:
```

### Bond comparison

Synthetic units only; do not set definitive percentages until merchant cost, buyer risk, probability of false arbitration, capital lockup and appeal cost are measured. Do not punish honest minority opinions for dissent. If data cannot resolve the dispute, abstain/escalate under agreed rules.

## Executable economic model

See [economics.md](economics.md) and [arbitration-research.md](arbitration-research.md).
The CSV files compare buyer and seller bonds, fee and opportunity costs,
Sybil selection, capture/collusion, fabricated disputes, availability and binary
evidence outcomes with synthetic assumptions. Principal settlement is a calculation,
not a signed PSBT. Correlated scenarios, real selection and appeals remain
unimplemented. Do not pass off a mathematical model as an end-to-end test.
