# CypherLab — resilient arbitration and experimental comparison

Date: 2026-12-22. Status: research design and verified offline economic simulator ([program and results](economics.md)); no arbitration implementation or end-to-end Docker test yet. Regtest only; no real BTC, Actions or paid services.

## Question and hypothesis

Can a marketplace with BTC/LN payments, BTC bonds and independent arbitrators reduce the expected losses of both merchant and counterparty compared with a single arbitrator without excessive fees, capital lockup or unavailability? Do not promise that consensus verifies physical facts or that the design is infallible.

## Reproducible alternatives

| A | Single arbitrator + LN hold invoices (Mostro/RoboSats as functional references) | Low cost, requires trust in the receiving operator; expiry and liquidity risk. |
|---|---|---|
| B | 2-of-3 on-chain escrow: buyer, seller, mediator | Cooperation without a third party; a third party and either counterparty can collude; measure on-chain cost. |
| C | On-chain escrow with PSBT/Miniscript; cooperative branch and independent-arbitrator quorum branch | Less individual control, higher cost and lockup risk; evaluate 2/3, 4/5, 5/7, 7/10. |
| D | Multi-oracle DLC, with pre-agreed outcomes and amounts plus timelocked refund | Restricts authorizations to contemplated transactions; greater cryptographic and combinatorial complexity. Later phase, not a certified implementation. |

Initial recommendation: C for the main test, A and B as controls. Lightning for fast payments and fees; on-chain escrow whenever dependence on a single hold key must be avoided. Do not claim atomicity between them: any bridge between LN and escrow must be designed and verified separately. D only after testing C. FROST is not essential for the first test: do not assume that an RFC 9591 implementation is compatible with BIP340 or implement custom cryptography.

## Required layers and rules

- Nostr: NIP-99 listings, NIP-01 signed events, NIP-44/17 encrypted messages, NIP-13 PoW as friction, not identity. Local relays independent from the signers.
- The contract specifies before funding: amount in sats, participating keys, fees, outcomes (100% seller, 100% buyer, specific partial split), block-height deadlines and recovery path. Unique case ID, network, UTXO, round and terms/evidence hash.
- PSBT: every independent signer checks inputs, committed destinations, amounts, fee, network and locktime. The quorum must be enforced by the script or a reviewed cryptographic protocol, not merely by an API. Arbitrator multisig alone can authorize arbitrary destinations; to guarantee pre-agreed outcomes, evaluate pre-signed transactions/adaptor signatures and test that no alternative spending path exists. Do not claim Bitcoin knows why a verdict was reached.
- Fast cooperative settlement; dispute: signed verdict, appeal before irreversible settlement with a different jury; do not allow late resolution or promise to reverse a confirmed payment. No quorum: exit path agreed before locking funds, without automatically assigning blame. An automatic buyer refund may be exploitable if goods have been delivered.
- BTC bond and fixed fees: do not confiscate for dissent. Incompatible double signing and demonstrable contractual absence are cases to study, not native automatic Bitcoin slashing; a separate enforcement and verification mechanism is necessary, without unilateral trust in an operator. A signature does not prove bribery or the truth of external evidence. Avoid rewards for agreeing with the majority.
- Transparent selection, diverse keys and operators, conflicts of interest and concentration limits. A lottery with Sybil identities cannot guarantee independence; PoW/bonds increase costs but do not eliminate Sybil attacks. Model correlations among operators.

## Preliminary exact calculation (not empirical data)

n = jurors, q = signatures. n-q+1 absences block a quorum; any two sets of q signatures share at least max(0, 2q-n) signers. All subsets of size q were enumerated in each configuration and the minimum intersection matched that formula. Under the assumption of independence and a 10% individual probability of malicious behavior, the probability of at least q malicious jurors is the binomial tail sum(C(n,k) p^k (1-p)^(n-k), k=q..n). Under a separate assumption of a 10% probability of going offline, apply the tail from n-q+1. Do not add these probabilities or interpret them as actual fraud; correlated corruption, ambiguous evidence and flawed implementation invalidate independence. The minimum size for conflicting certificates does not prove that two confirmed spends of the same UTXO can occur or replace a BFT protocol.

| n/q | Malicious jurors needed to control quorum | Absences needed to block | Minimum common signers between certificates | P(total control) | P(no quorum, offline) | Hypothetical cost at 0.10 USD/juror |
|---|---:|---:|---:|---:|---:|---:|
| 1/1 | 1 | 1 | 1 | 10% | 10% | 0.10 USD |
| 3/2 | 2 | 2 | 1 | 2.8% | 2.8% | 0.30 USD |
| 5/4 | 4 | 2 | 3 | 0.046% | 8.146% | 0.50 USD |
| 7/5 | 5 | 3 | 3 | 0.01765% | 2.56915% | 0.70 USD |
| 10/7 | 7 | 4 | 4 | 0.00091216% | 1.27952% | 1 USD |

Do not confuse P(total control) with the probability of an unjust verdict: a smaller coalition may persuade honest arbitrators; p depends on incentives. With q=2 of 3, one common signer can equivocate; with q=4 of 5, q=5 of 7 and q=7 of 10 the minimum intersection is 3, 3 and 4. In a true BFT protocol, safety and liveness require additional assumptions (for these configurations, classical simultaneous tolerance is respectively 0, 1, 2 and 3). The fee example is a sensitivity variable, not an actual rate.

## Laboratory matrix

Test all sizes, not just tentative ranges: 5, 10, 25, 50, 100, 250, 500 USD equivalents, converted once using a common fictional exchange rate; record integer sats. Separate economic simulation from Docker transactions. Preserve the persistent ledger for longitudinal runs; use fresh networks for comparisons. Do not restore isolated snapshots of LN nodes. Each cell begins with the same distribution of funds, evidence and model seeds, not the same production secret key. Vary fees, availability, correlated collusion and bond size. On-chain fees, juror fees and liquidity are separate costs.

Scenarios:
1. Cooperation without dispute; payment and bond refunds.
2. Buyer fraud with unambiguous evidence; safe outcome for seller.
3. Seller fraud with unambiguous evidence; restitution.
4. Partial resolution (agreed 70/30); exact sum of outputs.
5. Insufficient, duplicate, wrong-case or wrong-network signatures, altered amounts/destinations: reject.
6. Coalition of 1, 2, 3, 4 and q arbitrators; measure control and blocking; recognize a corrupted quorum as a failure of trust.
7. Double signing, delayed messages, partition and offline arbitrators: prevent certification of incompatible outcomes under valid assumptions; verify exit at expiry.
8. Ambiguous evidence / honest mistake / unobservable bribery: measure false positives, do not invent proof of truth.
9. Independent appeal before settlement; attempted premature settlement.
10. Channel exhaustion, HTLC expiry and duplicate payment; no unexpected losses, spending and timeouts recorded.

Evidence: expected vs actual, version/digest, public test descriptor and script, case ID and public signatures, TXID/vout/confirmations, mempool rejection evidence, amounts and rates, Lightning route, balances before/after, cost of capital (sats × time), deviation from synthetic ground truth, appeals, simulator network/seed. Never include wallet seeds or private keys in reports. Regtest success does not imply mainnet functionality.

First real protocol test (after the offline economic model): validate the existing up/setup/status/pay commands and their evidence; then B (2-of-3) and C (2/3, 4/5, 5/7, 7/10 quorums), then hold invoice and Nostr; DLC only if it provides measurable value. Do not modify main/master or add workflows.

## Primary references

- Bitcoin escrow: https://developer.bitcoin.org/devguide/contracts.html
- Miniscript: https://github.com/bitcoin/bips/blob/master/bip-0379.md ; Bitcoin Core support: https://github.com/bitcoin/bitcoin/blob/master/doc/bips.md
- Descriptor multi_a: https://github.com/bitcoin/bips/blob/master/bip-0387.mediawiki
- PSBT, official tests: https://github.com/bitcoin/bitcoin/blob/master/test/functional/rpc_psbt.py
- LN and HTLC: https://docs.lightning.engineering/the-lightning-network/multihop-payments/hash-time-lock-contract-htlc ; https://docs.lightning.engineering/lightning-network-tools/lnd/lnd.conf
- Mostro: https://mostro.network/protocol/other_events.html ; RoboSats: https://learn.robosats.org/docs/escrow/
- Bisq proposal (not confirmed implementation): https://github.com/bisq-network/proposals/issues/416
- Fedimint federations: https://fedimint.org/guardians/how-federations-work
- Nostr: https://github.com/nostr-protocol/nips
- Multi-oracle DLC: https://github.com/discreetlogcontracts/dlcspecs/blob/master/MultiOracle.md
- PBFT: https://systems.cs.columbia.edu/ds2-class/papers/castro-pbft.pdf
- FROST: https://datatracker.ietf.org/doc/rfc9591/
