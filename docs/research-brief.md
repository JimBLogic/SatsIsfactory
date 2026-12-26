# SatsIsfactory — original research proposal (historical)

> This is the initial plan, not the current implementation or execution record. For the living project explanation see the [26 December visual overview](visual-overview.md) and [evidence map](evidence-map.md).

Experimental research lab — Bitcoin Core Regtest, Lightning, Nostr and decentralised commercial dispute resolution. No token, real funds, public channels, paid cloud services or GitHub Actions. Educational research only; not production-ready or a marketplace deployment.

## First milestone: reproducible local network

Use [Lightning Polar](https://lightningpolar.com/) and Docker on a personal computer. Create one Bitcoin Core regtest backend and four Lightning nodes: buyer, seller, router, adversarial test actor. Create fresh local credentials, mine regtest blocks, fund test wallets, open channels, confirm on regtest, send a small test invoice, record routing success and local/remote liquidity, then stop and restart the network to verify persistence. Do not copy real wallet seeds or connect to mainnet/testnet. Do not bind RPC to public interfaces. Pin supported versions when actually building; record versions and hashes. The setup is a plan, not an executed test.

## Research tracks

1. Baseline: routing and channel liquidity under failures. Compare direct payments, temporary held invoices and expiry/failure behaviour. No indefinite HTLC locks.
2. Market identities: Nostr public keys, signed listings (NIP-99), modest NIP-13 proof-of-work against spam. Assess unequal hardware costs and identity churn; signatures prove control of keys, not real identity.
3. Economic incentives: bilateral refundable deposits in BTC test units. Limit total exposure and measure honest trade cost vs fraud gain. Review collusion, false complaints, replay and reputation manipulation.
4. Arbitration: model independent jurors, pre-agreed evidence rules, randomly selected panels and 5-of-7 quorum; appeal with independent larger panels. A quorum only certifies agreement, not truth. Do not punish an honest minority simply for dissenting; test objectively provable misconduct separately. No arbitrary confiscation, no production custody.
5. Settlement: short test cases with Lightning hold invoices; prolonged disputes use regtest on-chain multisig or research DLCs with pre-agreed outcomes and independent attestations. No claim that threshold-signing alone implements PBFT or prevents theft.

## Threat model and measurable outcomes

- Participants: honest buyer/seller, fake identity, colluding buyer and juror, compromised coordinator, offline jurors, unreliable oracle, high-resource attacker.
- Metrics: BTC-at-risk in simulated sats, capital lock time, disputes and false convictions, quorum/timeout success, worst-case loss, median fee, routing failures and liquidity, cost of appeal, reproducibility after restart.
- Security boundaries: test only local instances controlled by the owner; never expose keys, wallet databases, cookies, tokens, credentials or sensitive evidence. Use fresh dummy identities and fake transaction data. No external publication, mainnet, purchase, public endpoints or production deployments without explicit separate authorization.

## Work order

- [ ] Document actual local versions and verify regtest only.
- [ ] E2E: open channel, pay invoice, verify balances and restart.
- [ ] Failure path: insufficient liquidity and expired hold invoice; assert no unexpected loss.
- [ ] Dependency-free deterministic simulator of bilateral deposits and jury corruption, with invariants and test report; distinguish simulation from actual Lightning execution.
- [ ] Evaluate DLC / Bitcoin script feasibility and constraints; compare custody and economic incentives with RoboSats, Bisq and Kleros.

## Primary references

- Polar: https://github.com/jamaljsr/polar
- Lightning docs, HTLC: https://docs.lightning.engineering/the-lightning-network/multihop-payments/hash-time-lock-contract-htlc
- RoboSats fidelity bonds: https://github.com/RoboSats/robosats/blob/main/docs/_pages/docs/03-understand/04-bonds.md
- Bisq contracts: https://bisq.wiki/trade-protocols/
- Nostr NIP-13: https://github.com/nostr-protocol/nips/blob/master/13.md
- Nostr NIP-99: https://github.com/nostr-protocol/nips/blob/master/99.md
- Practical BFT (Castro & Liskov): https://pdos.lcs.mit.edu/6.824/papers/castro-practicalbft.pdf
- Kleros dispute resolution: https://docs.kleros.io/concepts/dispute-resolution
- Multiple-oracle DLC specification: https://github.com/discreetlogcontracts/dlcspecs/blob/master/MultiOracle.md

## Collaboration

Public research source; local tests only. One small verifiable milestone per iteration, with evidence of before and after, reproducible commands, actual pass/failure and outstanding limits. No paid workloads, scheduled tasks or automated deployment. Preserve experimental artifacts, never overwrite wallet data. No use of real keys or funds.
