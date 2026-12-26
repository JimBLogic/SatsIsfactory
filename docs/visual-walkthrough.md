# Follow the sats: 50 million and 100 million sats

**Start here.** Four actual native Linux Regtest experiments now demonstrate
large test principals with a **maximum total jury budget of 0.1%**. Each diagram
follows the same sequence: pseudonymous test juror votes, Bitcoin Core principal
payout, then separate Lightning rewards. All participants and votes are
synthetic; the Bitcoin and Lightning processes are real local upstream software.
No mainnet money, public Nostr relay or independently operated human jury.

## What the labels mean

- Person = synthetic public-key identity; server = actual local LND node.
  The J1–J10 labels are explanatory, grouped by vote and participation, not
  published node keys or the original mapping.
- Orange arrows = confirmed Bitcoin principal, funded by the local test wallet.
  Green arrows = confirmed Lightning rewards. Gray lines = no reward sent.
- The 0.1% is the **whole selected panel's maximum compensation**, divided into
  equal integer-sat amounts before voting. Unspent seats and rounding residue
  are not redistributed. Funding, escrow payout and Lightning routing fees are
  separate; channel setup, liquidity, labor and hosting are not included.

## 1. 50,000,000 sats (0.5 BTC): 5-of-7 seller verdict

![50 million test sats, five votes for seller, 7 distinct nodes receive 7,142 sats each, 49,994 sats rewards under the 50,000-sat budget](../assets/diagrams/budget-50m-seller-win.svg)

**Actual result:** 5 matching votes; 50,000,000 sats paid to the seller on-chain.
All seven participating jurors (including the two dissenting votes) received
7,142 sats each. Maximum pool: 50,000 sats; actual reward: 49,994 sats
(0.099988%); six sats unspent. Lightning routing: 7.049 sats.

## 2. 100,000,000 sats (1 BTC): 7-of-10 seller verdict

![One fictional BTC, seven votes for seller, ten distinct nodes each receive 10,000 sats, total reward 0.1 percent](../assets/diagrams/budget-1btc-seller-win.svg)

**Actual result:** the signed jury rule changes to seven matching votes out of
10, not five out of seven. Seller payout: 100,000,000 sats. Ten distinct nodes
received 10,000 sats each, total 100,000 sats (0.1%); routing 10.1 sats.
All three dissenting eligible voters received the same reward as the majority.

## 3. 50,000,000 sats: 4-of-7 votes, no quorum

![50 million sats; four valid votes, three absent; six-block delayed 25m/25m split and four nodes paid 28,568 sats total](../assets/diagrams/budget-50m-no-quorum.svg)

**Actual result:** one vote short of the required five. Early recovery was
rejected, then the agreed 25,000,000 / 25,000,000-sat split confirmed after
six blocks. Four participants received 7,142 sats each; the three absent
nodes gained zero. Total reward 28,568 sats (0.057136%); 21,432 sats unspent,
not transferred to the attending jurors. Routing: 4.028 sats.

## 4. 100,000,000 sats: 6-of-10 votes, no quorum

![One fictional BTC; six valid votes, four absent; six-block delayed 50m/50m split; six nodes paid, four receive zero](../assets/diagrams/budget-1btc-no-quorum.svg)

**Actual result:** one vote short of the required seven. Early recovery was
rejected; the agreed 50,000,000 / 50,000,000-sat split confirmed after six
blocks. Six jurors each received 10,000 sats, total 60,000 (0.06%); the four
absent seats remained unpaid, leaving 40,000 sats unspent. Routing: 6.06 sats.
The recovery split is a specific pre-agreed test template, not an automatic
rule for real disputes or a finding of fairness.

## Compare costs

![Four verified reward budgets, paid seats and measured direct transaction costs](../assets/diagrams/percentage-rewards.svg)

At 1–5 sat/vB for both confirmed on-chain transactions, the full 0.1% reward
budget plus the observed Lightning routing fees gives these modeled seller-case
ranges:

| Principal | On-chain vB (measured) | Direct cost at 1 sat/vB | Direct cost at 5 sat/vB |
|---|---:|---:|---:|
| 50,000,000 sats | 501 | 0.101016% | 0.105024% |
| 100,000,000 sats | 563 | 0.100573% | 0.102825% |

See the [five-rate cost table and measured fees](percentage-rewards.md) and
[actual four-scenario aggregate](evidence/percentage-rewards-native-aggregate.json).
For scale only, a 10,000,000-sat principal would give a 10,000-sat nominal pool
and 1,428 sats per eligible juror on a seven-seat panel, leaving four sats after seven payouts.
**That is arithmetic, not an executed 10m Regtest trial.**

## What earlier tests showed (not the current fee policy)

The initial 100,000-sat stress-test cases proved technical mechanisms with
intentionally exaggerated 10,000-sat per-seat rewards. One wrong beneficiary
signature stopped all seven Lightning rewards after Bitcoin Core had confirmed
the principal. This is a separate unresolved availability problem; it was not
retested at the larger amounts above. The standalone Lightning experiment
previously confirmed seven distinct recipient nodes without escrow/Nostr
binding. See the [historical illustrated walkthrough](visual-walkthrough-legacy.md)
and [Phase 5 evidence](evidence/phase5-native-aggregate.json).

The larger trials establish exact test-budget accounting and local protocol
execution, not real commercial willingness to arbitrate, security of real
assets, independent human identities or mainnet readiness. The four Windows/Docker percentage-budget cases passed on 25 December, with semantic reward/routing parity; see the [Windows evidence](windows-verification-2026-12-25.md#4-percentage-budget-windows-reproduction-completed-later-the-same-day). The native direct-fee measurements remain historical measured figures, not a new Windows measurement. [Diagram provenance](../assets/diagrams/README.md).
