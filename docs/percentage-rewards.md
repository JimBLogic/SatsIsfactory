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

## Verification

The four plans and linked signed escrow templates were checked offline using
both the reference implementation and the Rust release binary. The actual
state of native Linux/Windows-Docker execution will be recorded separately in
the evidence section. Offline signatures alone do not prove a Bitcoin Core
confirmation or Lightning payment. See [visual explanations of the earlier
experiments](visual-walkthrough.md).
