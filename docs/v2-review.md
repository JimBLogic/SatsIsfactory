# CypherLab v2 · red team, falsification and next experiments

## Team assessment

Objective: an open protocol for protecting P2P agreements in sats, applicable to more than one marketplace. It is not intended as an operational service or a substitute for regulation. It remains a laboratory with fictional funds.

The design combines useful properties of other projects without copying their implementations: coordinator competition from [RoboSats](https://github.com/RoboSats/robosats/blob/main/federation.md), Nostr identity from [Mostro](https://github.com/MostroP2P/mostro-cli), on-chain escrow exploration from [TapTrade](https://github.com/RoboSats/taptrade-core), staged resolution from [Bisq](https://docs.bisq.network/trading-rules.html) and panel evaluation from [BitResolve](https://github.com/BitResolve/Bounty-Adjudication-System). No claim is made that the market has accepted the product.

## Exact findings, all conditional

- With 100 eligible keys, 10 malicious keys, 90% honest attendance, a 0.1% common outage and 1% common misleading evidence, the baseline has a conditional-on-dispute error rate of 0.9861% and no-quorum rate of 12.7514% for 5/7; 0.9903% and 9.8750% for 7/10. The real evidence dossier and jurors were not measured. No empirical probability exists in this model.
- With no common evidence error and perfect honest attendance, ten malicious actors out of a hundred still produce 2.167537% no-quorum for 5/7 and 0.921583% for 7/10 when the common failure is 0.1%. Exact threshold on a 1 bp grid for no quorum ≤1%: 5/7 with 0/5/7/10 malicious keys requires 93.19/97.52/99.37%/impossible; 7/10 with 0/5/7/10 malicious keys requires 90.95/95.17/96.97/99.79%. With twenty malicious keys neither reaches that goal. Prior availability is not equivalent to availability during the voting window.
- At 90% independent attendance and 0.1% common outage, inviting 11 for 7 or 15 for 10 exceeds 99% readiness. If the common outage is ≥1%, with individual attendance below 100% no finite size achieves that target. Backups only before committing the keys and funding.
- 100 candidates and seven seats per dispute: 29 disputes/month produce 2.03 expected assignments per key. Probability of zero ≈12.19%. For each key to have ≤10% probability of zero, 32 disputes/month would be needed; for ≥90% probability of at least two, 55. With ten seats, 22 and 38 respectively. Increase legitimate transactions, not disputes artificially.
- Regular payment: 50M sats, operator 2 bp, on-chain 3k/2k, compensation 7×10k, assumed routing 70 sats: 13k cooperative, 85,070 if disputed, 13,720.7 expected with 1% dispute rate. Do not fund only the expectation. A 1 bp operator fee would be 5k on 50M, not a proven sustainable rate.
- Key-based selection does not prevent Sybil attacks; assuming twenty or thirty coordinated keys increases risk; a refunded bond without objective penalties may enable fee farming. Do not reward the majority for detecting supposed absence. Relay failure does not prove bad faith. Keep a legitimate-fee pool funded by participants rather than an exploitable subsidy.

## Gates for a production beta (NOT PASSED)

| Severity | Risk | What must be demonstrated |
|---|---|---|
| P0 | Bot/operator failure locks funds | Export signed by both parties before deposit, clean recovery, cooperative settlement and recovery without operator. |
| P0 | Sybil keys, collusion and manipulated lottery | Roster committed before independent verifiable randomness; no reroll; conflicting/duplicate votes excluded; adversarial coalition/common outage tests. |
| P0 | Genuine post-delivery contract history | Separate preselection, confirmed funding, receipt, evidence and voting stages; current version uses fixture clocks, votes and outpoints. |
| P0 | Jurors collect personal data | Per-contract buyer keys, dossier redacted before transmission, no logistics data on Telegram or public relays, encryption and limited juror access; canary tests and network/chain metadata analysis. |
| P0 | Manipulated physical or bank evidence | Independent issuer verification where available, nonce/serial/seal and contextual evidence. A screenshot or hash does not prove the contents. If it cannot be established, INCONCLUSIVE. |
| P0 | Real liquidity/payments after settlement | Verified outpoint/payout, bound juror signatures, individual invoice, prevention of duplicate payment, reorgs and failures; seven invoices in one LND are not seven independent participants. |
| P1 | Unfair 50/50 recovery or spending race | Fallback deliberately accepted before deposit, concurrency test and fee strategy. Do not treat no quorum as guilt. |
| P1 | Fees and capital lockup erode bilateral profitability | Observe actual comparables and opportunity cost for both sides; reject a case if only one benefits. |

## Priority niche to validate

**An objective digital deliverable** (versioned artifact and deterministic acceptance test) reduces data exposure and ambiguity. Next, physical goods with a serial number and independent proof of receipt. BTC trades with bank settlement form another contractual category: BTC funds are verifiable, but external payment and reversibility must be authenticated independently. Do not automate release based on a screenshot.

No production outcome has been demonstrated. Falsification tests must be reproducible: enforce exactly the agreed distribution, prevent third-party destinations, recover without the operator, fail honestly when certainty is unavailable, log routes and fees, and minimize privacy exposure. If the total cost and risk for **both parties** do not improve compared with a direct agreement or simple arbitration, stop that category of operation.
