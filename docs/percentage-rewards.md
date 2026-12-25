# Percentage-budget Regtest experiments

**Experimental. Regtest only. Never use real funds.** The 100,000-sat Phase 5
principal and seven 10,000-sat rewards were intentionally stress-test amounts,
not a recommended 70% fee. This increment investigates a fixed percentage of the
principal; it does not validate real-market willingness to arbitrate.

## Candidate policy: a maximum 10 basis points (0.1%)

Use integer satoshis only. The percentage is a **total jury reward budget**, not
a per-juror fee; the Bitcoin funding/settlement fees and Lightning routing fees
are accounted for separately. No operator commission is included. This is a
research hypothesis, not a production tariff.

- `budget_sat = floor(principal_sat * 10 / 10000)`
- `per_seat_sat = floor(budget_sat / jury_size)`; the integer rounding remainder
  remains unspent. The same fixed amount is embedded in the signed jury policy
  used by the linked escrow; every completed eligible signer earns that amount.
- Absence or a missing quorum does not raise an attending juror's reward. The
  unpaid seats remain unspent. A vote against the verdict does not lower a
  valid participant's compensation. This does not yet test actual bonds,
  compensation for being on standby, or incentives against collusion.
- The verifier retains its 100,000-sat batch cap; a larger budget is not
  silently accepted. The fixed topology accepts only the named laboratory
  profiles, with a separate chain, journal, project and shared attempt marker.

## Exact amounts (planned)

| Scenario | Principal (sats) | Quorum | Seats completed | Maximum budget | Per eligible seat | Planned paid | Planned unspent |
|---|---:|---|---:|---:|---:|---:|---:|
| `50m-seller-win` | 50,000,000 | 5/7 | 7 | 50,000 | 7,142 | 49,994 | 6 |
| `50m-no-quorum` | 50,000,000 | 5/7 | 4 | 50,000 | 7,142 | 28,568 | 21,432 |
| `1btc-seller-win` | 100,000,000 | 7/10 | 10 | 100,000 | 10,000 | 100,000 | 0 |
| `1btc-no-quorum` | 100,000,000 | 7/10 | 6 | 100,000 | 10,000 | 60,000 | 40,000 |

The 1 BTC case follows the existing signed jury rule at 100,000,000 sats:
seven matching votes among ten jurors, not five out of seven. Its new topology
uses one Core node, one buyer LND, one router LND and ten recipient LND processes
(13 services, 11 funded channels); the existing seven-recipient network is
unchanged. All payment assertions verify the exact per-seat amount at decode,
receipt, reservation, confirmation and balance reconciliation.

For research comparison only, 1, 5 and 10 basis points correspond to these
floor-divided amounts. These are arithmetic alternatives, not extra executable
payment scenarios:

| Principal | Budget at 1 bp | Budget at 5 bp | Budget at 10 bp |
|---|---:|---:|---:|
| 50,000,000 sats, 7 seats | 5,000 (714/seat) | 25,000 (3,571/seat) | 50,000 (7,142/seat) |
| 100,000,000 sats, 10 seats | 10,000 (1,000/seat) | 50,000 (5,000/seat) | 100,000 (10,000/seat) |

A small absolute fee can still be insufficient to compensate human work. The
benchmarks must eventually compare service effort, dispute rate, availability,
collusion and liquidity, without guessing probabilities or converting to fiat.

## Reproduction order (offline first)

With the existing Rust release binary and Python environment:

```cmd
.venv\Scripts\python.exe scripts\phase5.py --scenario 50m-seller-win
.venv\Scripts\python.exe scripts\phase5.py --scenario 1btc-seller-win
.venv\Scripts\python.exe scripts\phase5.py --scenario 50m-no-quorum
.venv\Scripts\python.exe scripts\phase5.py --scenario 1btc-no-quorum
```

These are offline plans, not proof of settlement. To run a particular isolated
Docker Regtest experiment only when ready, add the explicit `--regtest --yes-regtest` pair. Run exactly one fresh scenario once; use `--status` to read
its saved result. Never reset a journal, delete volumes or repeat an uncertain
payment. The ten-recipient profile needs more memory than the original. Each
case writes `results/budget-<scenario>-ledger/report.json`. Preserve previous
Phase 5 evidence and Windows queues.

## Actual native Linux verification — 24 December 2026

[Follow the participants, votes, Bitcoin payouts and distinct Lightning nodes in all four experiments](visual-walkthrough.md).

![Four actual reward-budget scenarios: paid seats and unused budget](../assets/diagrams/percentage-rewards.svg)

All four scenarios **PASS actual Regtest** on official checksum-matched Bitcoin
Core 32.1 and LND v0.21.8-beta loopback processes. Each ran on a fresh isolated
chain with distinct public node keys. The local native adapter used Bitcoin RPC
polling, explicit loopback TLS addresses and, for the later trials, a shorter
local gossip interval. It did not use Docker or change consensus rules.

| Scenario | Confirmed principal outputs (sats) | Paid jurors | Rewards paid (sats) | Unspent (sats) | Routing (msat) | Direct test cost (sats)* |
|---|---|---:|---:|---:|---:|---:|
| `50m-seller-win` | 50,000,000 | 7 | 49,994 | 6 | 7,049 | 52,331.049 |
| `1btc-seller-win` | 100,000,000 | 10 | 100,000 | 0 | 10,100 | 102,340.100 |
| `50m-no-quorum` | 25,000,000 + 25,000,000 | 4 | 28,568 | 21,432 | 4,028 | 30,902.028 |
| `1btc-no-quorum` | 50,000,000 + 50,000,000 | 6 | 60,000 | 40,000 | 6,060 | 62,336.060 |

*Direct test cost adds the actual escrow funding fee (330 sats), the confirmed
settlement fee (2,000 sats), the actual juror remuneration and exact routing
fees. It excludes Lightning channel establishment/closure, liquidity costs,
capital lockup, human review labor, taxes, hosting and any other operator fee.
The settlement transaction used a fixed fee in these tests, not today's market
feerate.

All 27 eligible recipients across the four separate cases received their exact
amounts, with distinct settled payment hashes. Six- and four-vote panels did not
reach quorum: early recovery was rejected; the pre-agreed equal split was
confirmed after six blocks. All seven missing juror slots across those two
runs were unchanged and not redistributed. Twelve proof mutations and three
live invoice mismatch checks per case were rejected before payment, as was the
duplicate payout claim. Five forbidden spend candidates per case were rejected.
Saved Rust beneficiary proofs and balances were reverified independently;
SQLite claims and confirmed reservations were read back without mutating the
ledger. A first native startup stopped before any funding when automatic LND
TLS interface enumeration was unavailable; its journal was retained and a
fresh separately scoped startup-corrected run passed.

[Sanitized evidence and original report digests](evidence/percentage-rewards-native-aggregate.json).
Offline regression: 1,623 Rust parity PASS; 384 offline checks PASS, zero failures
or skips, 14 optional network checks NOT TESTED in that offline invocation. The
actual live native runs are separate. The checksum-matched official Docker
Compose v2.39.4 parser and strict safety guard passed all seven configured
profiles. **Windows 11 / Docker Desktop reproduction on 25 December: all four profiles PASS.** Neither the
synthetic payout nor the percentages demonstrate commercial viability, human
independence or mainnet safety.

## Windows 11 / Docker reproduction — 25 December 2026

All four separate scenarios reproduced the listed reward amounts, unused budgets, settled receiver counts and exact Lightning routing fees. 27 distinct hashes; 238,562 test sats paid, 27,237 msat routing. Both recovery cases refused early settlement and paid only completed jurors after the agreed recovery delay. [Full Windows report](windows-verification-2026-12-25.md#4-percentage-budget-windows-reproduction-completed-later-the-same-day) · [machine-readable aggregate](evidence/windows-2026-12-25-aggregate.json). The additional Linux funding-fee and virtual-size readback below was not separately reproduced on Windows.

## Five on-chain fee-rate scenarios (1–5 sat/vB)

Bitcoin Core subsequently read back the exact confirmed funding and payout
transaction virtual sizes, with the wallet disabled and unchanged chain tip.
All funding transactions were 165 vB; seller verdict payouts were 336 vB (5/7)
and 398 vB (7/10). Delayed recovery payouts were 276 and 301 vB, respectively.
The numbers below **model** the same virtual sizes at five different feerates;
they do not claim five additional live transfers. Keep the observed routing
fees unchanged and reserve the full nominal 0.1% jury budget (conservatively
including the 6-sat rounding residue for the 50m case).

`total_msat = (principal_sat // 1000 + fee_rate_sat_vb * (funding_vsize + payout_vsize)) * 1000 + routing_fee_msat`

| sat/vB | 50m seller: on-chain fee (sats) | Total cost (sats) | % of 50m | 1 BTC seller: on-chain fee (sats) | Total cost (sats) | % of 1 BTC |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 501 | 50,508.049 | 0.101016% | 563 | 100,573.100 | 0.100573% |
| 2 | 1,002 | 51,009.049 | 0.102018% | 1,126 | 101,136.100 | 0.101136% |
| 3 | 1,503 | 51,510.049 | 0.103020% | 1,689 | 101,699.100 | 0.101699% |
| 4 | 2,004 | 52,011.049 | 0.104022% | 2,252 | 102,262.100 | 0.102262% |
| 5 | 2,505 | 52,512.049 | 0.105024% | 2,815 | 102,825.100 | 0.102825% |

For the no-quorum cases, the bar chart uses the actual paid fraction (four of
seven or six of ten seats); the full budget is not charged to the remaining
jurors. The same 1–5 sat/vB calculations for all four shapes, both nominal
budget and actual eligible rewards, are available in the machine-readable
aggregate above. Actual public-network fees and transaction sizes can differ
with wallet inputs, script, change outputs, fee policy and routing liquidity.
Channel opening/closing costs are not included. No fiat conversion is used.

**Windows closure (26 December, local time):** all four percentage-budget cases returned their expected saved statuses after execution, with 27 confirmed payments and retry forbidden. All four Docker projects were stopped without deleting volumes. The read-only status is not a new live verification. See the [Windows closure record](windows-verification-2026-12-25.md#final-read-only-status-check-26-december-local-time).
