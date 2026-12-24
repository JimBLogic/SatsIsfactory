# Open-source Bitcoin payment architectures: choose the trust trade-off

**Research decision record, 24 December 2026.** This compares representative
major open specifications, public-source implementations and historical
precedents relevant to lawful peer-to-peer BTC commerce. It is not a census
of every wallet or fork, deployment verification, security certification,
financial recommendation or claim that all designs are equally mature.
Official documentation and repository material were consulted; we did not
send transactions, contact operators or test third-party infrastructure.
Published code does not establish a deployed or audited feature.

The key distinction is between **payment rail**, **checkout/discovery**,
**principal control**, **dispute decision**, **reputation** and **recovery**.
A system can decentralize one of these while centralizing another. A
signed Nostr listing is not a wallet or proof of fulfillment. A payment
receipt does not prove goods were delivered. The proposed product direction
is [open commerce and explicit remaining trust](open-commerce-and-trust.md).

[![Decision map: simple payment by default, verified native principal protection when justified, separate private Lightning remuneration, compare other rails without making them compulsory.](../assets/diagrams/payment-architecture-decision.svg)](../assets/diagrams/payment-architecture-decision.svg)

## A. Native payment and settlement building blocks

| Architecture / examples | What it improves | What remains, costs or trade-offs | Decision for this research |
|---|---|---|---|
| **Native Bitcoin direct transfer** ([Bitcoin contracts guide](https://developer.bitcoin.org/devguide/contracts.html)) | A wallet controls its own keys and final settlement is verified on Bitcoin; no required platform custody. | Buyer usually relies on seller delivery/refund. Seller must verify confirmation policy. Miner fees, block confirmation time, keys/recovery and public transaction graph. | **Adopt** as simple cooperative option; never equate paid with delivered. |
| **Lightning direct invoices (BOLT11, BOLT12)** ([BOLT11](https://github.com/lightning/bolts/blob/master/11-payment-encoding.md), [BOLT12](https://github.com/lightning/bolts/blob/master/12-offer-encoding.md), [BOLTs overview](https://github.com/lightning/bolts/blob/master/00-introduction.md)) | Fast payments, own-node/wallet self-custody when actually configured, signed payment requests; Offers and blinded routes can reduce some information disclosure. | Liquidity, routing, wallet backup/availability/fees, potential on-chain force-close; privacy not absolute. A custodial wallet changes the trust model. No merchandise dispute. | **Adopt** for ordinary payments and bounded compensation; optional Offers after implementation compatibility test. |
| **Lightning hold invoice / HTLC** ([LND configuration](https://docs.lightning.engineering/lightning-network-tools/lnd/lnd.conf), [HTLC explanation](https://docs.lightning.engineering/the-lightning-network/multihop-payments/hash-time-lock-contract-htlc)) | Temporarily condition payment settlement on a secret and timeout; useful in short P2P flows, no upfront normal payment to recipient. | Party/service controlling settlement/preimage, routing expiry, reserved liquidity and operational availability. Not proof of delivery and not a universal long-duration commercial escrow. | **Test later**, limited short-term stakes/commitments with explicit expiry and refund policy. No multiweek mandatory holds. |
| **On-chain bilateral 2-of-2 escrow** | Neither party alone can spend the shared output. On-chain signatures give auditable control conditions. | Either party can withhold cooperation; deadlock without reviewed bounded recovery. Setup, funding, exit, state transfer and miner costs. | **Adopt as an option** only with an explicit lawful, reviewed, bounded recovery path before funding. |
| **On-chain 2-of-3 / threshold-controlled escrow** | Permits agreed cooperation or a controlled third-party/panel decision. A single ordinary moderator key need not control a properly constructed policy. | Colluding sufficient signers or lost/unavailable keys can cause incorrect disposition or deadlock. A generic 2-of-3 moderator plus one party could control their outcome. Majority opinions are not proof of truth. More signatures add coordination and cost; prior 5/7 and 7/10 experiments are limited. | **Test reviewed alternatives** with separate cooperative and precisely scoped dispute conditions. Never claim a reviewer assignment alone grants spend authority. |
| **Time locks, PSBT, descriptors and Miniscript/MuSig2** ([BIP65](https://github.com/bitcoin/bips/blob/master/bip-0065.mediawiki), [BIP68](https://github.com/bitcoin/bips/blob/master/bip-0068.mediawiki), [BIP112](https://github.com/bitcoin/bips/blob/master/bip-0112.mediawiki), [Core PSBT](https://github.com/bitcoin/bitcoin/blob/master/doc/psbt.md), [BIP379](https://github.com/bitcoin/bips/blob/master/bip-0379.md), [BIP327](https://github.com/bitcoin/bips/blob/master/bip-0327.mediawiki)) | Reviewed typed signing and time conditions for native BTC; cooperative key aggregation can be compact and reduce script exposure in the happy path. | Tools, not separate rails or arbiters. Timelocks only constrain when an output is spendable; not who deserves it. MuSig2's ordinary aggregation is n-of-n, not automatic 5-of-7 threshold. Signing, backups, fee/recovery policy still matter. | **Adopt concepts/standard tooling after exact version tests.** Do not invent crypto or allow arbitrary editable spending scripts. Compare Taproot later, keep earlier verified P2WSH baseline. |
| **Discreet Log Contracts** ([DLC introduction](https://github.com/discreetlogcontracts/dlcspecs/blob/master/Introduction.md), [oracle spec](https://github.com/discreetlogcontracts/dlcspecs/blob/master/Oracle.md), [multi-oracle](https://github.com/discreetlogcontracts/dlcspecs/blob/master/MultiOracle.md)) | Pre-agreed conditional outcomes settled on Bitcoin, attestation oracle need not be a conventional custodian. Explicit signed oracle commitments. | Trust that oracle(s) attest correctly and on time; unavailable/conflicting attestation and recovery paths. Objective data easier than contested physical goods. Current specs and implementation support must be checked; more cryptographic complexity. | **Future comparator** for objectively attestable milestones, not default physical-delivery adjudication or oracle of truth. |
| **Atomic/submarine swaps (Boltz)** ([public backend](https://github.com/BoltzExchange/boltz-backend), [lifecycle](https://api.docs.boltz.exchange/lifecycle.html), [fees](https://api.docs.boltz.exchange/swap-limits-and-fees.html)) | Exchange BTC between supported layers without simply handing assets to a conventional custodian; explicit state, quote and pending/refund workflows. | Swap liquidity, provider availability, time-limited claim/refund, user retains recovery material, miner/routing/provider fees. Atomic swap exchanges digital values, not the physical delivery of goods. | **Optional adapter later** for layer conversion only when needed. Adopt transparent quotes/statuses, never make a swap service hold commercial principal. |

## B. Open-source commercial coordination and exchange precedents

These projects solve different problems; do not compare a pure payment
processor's fees to a complete trade and review service as if equivalent.

| Project | What it actually adds | Remaining authority and disadvantages | Borrow / avoid |
|---|---|---|---|
| **BTCPay Server** ([documentation](https://docs.btcpayserver.org/FAQ/General/), [invoices](https://docs.btcpayserver.org/Invoices/), [refunds](https://docs.btcpayserver.org/Refund/)) | Open-source noncustodial merchant checkout, direct wallet destination, configurable status and approved new refund payouts. | Merchant manages refund/dispute; invoice confirmation not fulfillment. Software has no imposed percentage, but node/hosting/miner/routing/operations cost. | **Borrow** invoice state, clear exact payment amount, reconciliation, refund UX. **Avoid** assuming checkout means independent buyer protection. |
| **RoboSats** ([federation](https://github.com/RoboSats/robosats/blob/main/federation.md), [bonds](https://docs.robosats.org/docs/bonds/), [fees](https://github.com/RoboSats/robosats/blob/main/docs/_pages/docs/03-understand/13-fees.md)) | P2P BTC–fiat matching, short-term Lightning held invoices, refundable fidelity bonds subject to rules; multiple competing coordinators and shared order discovery. | Chosen coordinator manages actual individual dispute; conditional penalty decisions, expiry/liquidity and fees. Coordinator competition decentralizes provider choice, not necessarily decision in one trade. No universal fee assumed. | **Borrow** provider discovery, explicit fee/lock terms and waiting deadlines. **Avoid** unilateral moderator control and punitive cases based on absence alone. |
| **Mostro** ([protocol](https://mostro.network/docs-english/what-is-mostro.html), [disputes](https://mostro.network/docs-english/disputes.html), [reputation](https://mostro.network/docs-english/reputation.html), [fees](https://mostro.network/docs-english/fees-and-limits.html)) | Nostr-mediated BTC–fiat exchange, held Lightning invoices, independent operators, ratings that accrue across successful trades. | Node administrator evaluates and decides disputes; expiry, optional deposits, node-dependent conditions and fees. Public key/reputation is evidence of claims, not unique human or truth. | **Borrow** interoperable coordination, provider choice, privacy and voluntary reputation. **Avoid** mandatory single-node adjudication and assuming a key proves identity. |
| **Bisq 1** ([trade protocols](https://bisq.network/blog/trade-protocols/), [arbitration](https://bisq.wiki/arbitration/), [trading costs](https://bisq.wiki/wiki/trading-costs/)) | BTC–fiat with bilateral on-chain deposit, security deposits, trader-to-trader negotiation, mediation then escalation. No old-style moderator custody in the later bilateral design. | Deposits/lockup, multiple transactions, DAO-specific delayed payout and compensations, recovery assumptions. Optional BSQ mechanisms not needed here. | **Borrow** dispute escalation hierarchy and adjudicator separation; not its token, DAO-directed default disposition or fixed lockup unexamined. |
| **Bisq 2 Easy** ([Easy](https://bisq.wiki/bisq-easy/), [reputation](https://bisq.wiki/wiki/reputation2/), [disputes](https://bisq.wiki/dispute-resolution-in-bisq-2/)) | Simpler small-volume reputation-based BTC–fiat exchange without the same escrow/deposit burden. | Buyer relies on existing seller reputation, mediation cannot undo direct transfers. Some reputation mechanisms involve economic costs/BSQ. Other Bisq 2 protocol roadmap entries are not presumed deployed. | **Borrow** progressive trust and optional simpler workflows. **Avoid** requiring established reputation for every new seller, or equating reputation with high-value assurance. |
| **Shopstr** ([repo](https://github.com/shopstr-eng/shopstr), [merged ownership separation #512](https://github.com/shopstr-eng/shopstr/pull/512), [merged 2-of-3 Cashu dispute #569](https://github.com/shopstr-eng/shopstr/pull/569), [merged Lightning hold escrow #606](https://github.com/shopstr-eng/shopstr/pull/606)) | Existing Nostr commerce precedent: listings, order/payment UX, reviews and merged source work for Cashu escrow/arbitration and Lightning hold escrow. Nostr identity separated from spending keys. | Cashu uses a mint and configured arbitration, Lightning held settlement uses additional backend authority. Merged source does not establish independently verified deployment or current configuration. [Terms](https://shopstrmarkets.com/terms-of-service) distinguish platform from guarantees/refunds. GPL-3.0 source. | **Borrow** Nostr listing interoperability and key-role separation; do not claim first Nostr escrow. **Avoid** mandatory mint custody, single arbiter and incompatible code copying. |
| **Nostr commerce ecosystem / NIP-99** ([NIP-99](https://github.com/nostr-protocol/nips/blob/master/99.md), [GammaMarkets draft](https://github.com/GammaMarkets/market-spec/blob/main/spec.md), [Plebeian market](https://github.com/PlebeianApp/market), [Conduit](https://github.com/Conduit-BTC/conduit-mono)) | Signed open classifieds, discovery through compatible relays, order/checkout conventions. NIP-15 marked unrecommended in favor of simpler NIP-99. Real public-source commerce projects exist. | Listing author is a key, not seller truth or authorized custody. Draft extension is not a universal dispute standard. Individual implementations differ; source/release ≠ proven deployment or settlement rules. | **Adopt NIP-99 compatibility** in a bounded synthetic adapter rather than build a mandatory marketplace. Inspect existing client compatibility and licenses; no third-party code import by default. |
| **Historical OpenBazaar** ([escrow specification](https://github.com/OpenBazaar/smart-contracts/blob/master/contracts/escrow/EscrowSpec.md), [archived server](https://github.com/OpenBazaar/openbazaar-go)) | Historical physical/digital moderated commerce using 2-of-3 escrow. | Historic implementations archived, not a current deployment claim; individual moderator trust and custody risks. | **Learn** from its case scope/escrow lifecycle; no presumed maintained production code or first-mover claim. |

## C. Additional layers and alternative custody/exit assumptions

| Rail / technology | Benefit | Remaining dependency / trade-offs | Decision |
|---|---|---|---|
| **Cashu** ([official FAQ](https://docs.cashu.space/faq), [docs](https://docs.cashu.space/)) | Blind ecash tokens can reduce linkage between issuance and spending; fungible fee/micropayment credits. | Mint controls backing BTC; bearer token loss, redemption/availability and operator liquidity. A token spending-condition does not turn mint custody into native BTC. | **Optional research** tiny limited credits only, never mandatory custody of commercial principal. |
| **Fedimint** ([federations](https://fedimint.org/guardians/how-federations-work), [architecture](https://docs.fedimint.org/fedimint_docs/architecture/index.html)) | Blind ecash with guardian quorum; shared rather than single mint control, Lightning gateway. | Guardian threshold controls custody; loss of quorum can prevent redemption, gateways and operator metadata/availability. Federation members are not automatically impartial jurors. | **Comparator**, not default principal on an unrelated federation. Privacy benefit may justify a consensual limited alternative, not required. |
| **Ark / Arkade / Bark** ([Ark protocol](https://ark-protocol.org/), [Arkade virtual outputs](https://docs.arkadeos.com/learn/concepts/virtual-outputs), [arkd](https://github.com/arkade-os/arkd), [Bark](https://github.com/ark-bitcoin/bark)) | Virtual off-chain outputs, cooperative batching, conditional unilateral exit through Bitcoin. Lower normal-case cost without user-managed traditional channels. | Operator liquidity/co-signing, expiry/refresh, exit time/fees/dust, availability of required exit data. Out-of-round and implementation-specific assumptions must be validated. | **Future comparison** for high-friction wallet paths only; no claimed native dispute/custody equivalence or production verification. |
| **Spark/statechains** ([Spark open source](https://github.com/buildonspark/spark), [core concepts](https://docs.spark.money/learn/core-concepts), [exit docs](https://docs.spark.money/wallets/unilateral-exit), [Mercury Layer public sources](https://github.com/mercury-layer)) | Off-chain UTXO ownership changes, fast transfers, stated unilateral exit. | Operator honesty threshold/coordination, necessary fresh state/exit data, time-lock and on-chain fee burden. Mercury current deployment not established. | **Future comparator**, test actual exit and operator outage only in isolated environment; not required for initial commerce. |
| **Liquid / L-BTC** ([Elements source](https://github.com/ElementsProject/elements), [technical overview](https://docs.liquid.net/docs/technical-overview), [peg-in/out](https://docs.liquid.net/docs/advanced-pegin-pegout)) | Confidential transactions and sidechain functionality; alternative settlement/asset rails. | Bitcoin held by federation peg, L-BTC is a representation not native L1 BTC. User exit depends on peg and membership/service rules. | **Avoid as mandatory principal** given native Bitcoin requirement. Optional user choice only if scope explicitly expands. |
| **Rootstock / rBTC** ([RskJ source](https://github.com/rsksmart/rskj), [architecture](https://dev.rootstock.io/developers/blockchain-essentials/rootstock-essentials/rootstock-architecture/), [PowPeg security](https://dev.rootstock.io/concepts/foundations/powpeg/security-model/)) | EVM-like richer contract computation and BTC-pegged sidechain asset. | Bridge/PowPeg functionaries, sidechain consensus and code risks, gas and conversion. rBTC is not the native Bitcoin UTXO escrow already tested. | **Avoid default:** extra bridge, asset and execution assumptions conflict with BTC-only goal and simpler native review. |
| **LNbits-style wallet/ledger service** ([open-source repo](https://github.com/lnbits/lnbits), [funding sources](https://docs.lnbits.org/guide/funding-sources-table.html), [operator trust model](https://github.com/lnbits/lnbits/blob/dev/docs/guide/super_user.md)) | Convenient invoice, account and API separation; operator can use own node or choose backend. | An internal account balance and per-wallet API key do not mean the user holds the underlying Bitcoin keys. The hosting/funding operator and backend can retain control, plus distinct insolvency or outage risks. | **Optional service/UX reference**, not a mandatory account custodian. Reconcile independently confirmed payments and keep principal outside operator balances. |
| **Nostr Wallet Connect / Zaps** ([NIP-47](https://github.com/nostr-protocol/nips/blob/master/47.md), [NIP-57](https://github.com/nostr-protocol/nips/blob/master/57.md), [NIP-60](https://github.com/nostr-protocol/nips/blob/master/60.md), [NIP-61](https://github.com/nostr-protocol/nips/blob/master/61.md)) | Wallet interface, optional tips and Cashu wallet interoperability; not independent base payment rails. | Wallet custody and key authorization policy inherited; published zap receipts can correlate identity and payment history, are not universal payment proof. Cashu wallet events retain mint and metadata risks. | **Optional restricted wallet adapter** only with scoped consent. Avoid using zaps/public trade history to remunerate identified jurors or expose buyers. |

## D. Where fees, guarantees and worst-case losses actually come from

Four different quantities must never be conflated:

1. **Irrecoverable cost:** miner fee, Lightning routing fee, service
   commission, withdrawal/swap fee, operating costs and legitimate review labor.
2. **Temporarily locked capital:** principal and refundable deposits; it is
   not a fee but still imposes opportunity cost and failure/exit risk.
3. **Contingent contractual liability:** earned review fees, separately
   reserved before the transaction; cannot be counted twice or refunded early.
4. **Outcome risk:** wrong decision, unavailable recovery, counterparty
   nonperformance, privacy exposure and enforcement costs. No observed
   failure rate is currently established for SatsIsfactory.

We do not quote one universal "percent cost" for BTC payment structures.
Fees vary by provider, route, on-chain fee rate, time, size, number of
transactions, liquidity provision and declared review workload. For context
only, Mostro's [published node fee guidance](https://mostro.network/docs-english/fees-and-limits.html)
describes typical 0.5–1% total node fees and node-specific allocation; the
[Bisq fee wiki](https://bisq.wiki/trading-fees/) describes 1.3% combined
BTC trade fees with additional mining costs, but documentation on minimums
differs and live DAO parameters have not been independently queried.

At 50,000,000 sats these percentages would arithmetically be 250,000–500,000
sats and 650,000 sats respectively, **before** other costs. They describe
different BTC–fiat exchange services, not comparable merchandise escrow
tariffs. The single [N01](satsisquorum-n01.md) Regtest case measured
52,331.049 sats direct cost (0.104662098% of principal) including local
reward payments/funding/payout/routing, excluding operating, channel
setup/closure, liquidity, human labor and market risk. This is not a
real-world price offer or a demonstrated lower-cost competitor.

Use a separately prefunded, pre-agreed cost ceiling in integer sats where
possible. Display refundable capital separately from cost. Percentage
inputs must be converted to exact agreed sats with explicit integer rounding
and checked against budget, not treated as an unlimited commission.
A deposit can form part of contract incentives only under lawful, reviewed
conditions; it is not insurance, a guarantee of delivery, or an invitation
to confiscate assets because a person could not produce evidence.

## E. What to build versus what to leave optional

**Core recommendation:** existing signed Nostr commerce listing standard +
typed bilateral terms + ordinary cooperative payment when sufficient +
reviewed native BTC principal conditions for higher-risk agreements +
private minimized evidence + independent reviewed disposition +
separately bounded Lightning remuneration. No token, mandatory mint,
bridge, singular coordinator, proprietary listing database or compulsory
reputation system.

- **Necessary sacrifices:** meaningful independent human judgment for a
  disputed physical item, real storage/communication maintenance, liquidity
  and fees, and a credible bounded recovery. We cannot cryptographically
  prove physical truth or promise impartial jurors merely through selection.
- **Unnecessary defaults:** all sales must run a jury, force users to an
  L2, rely on a custodial mint, require a centrally scored identity, send
  personal information to public relays, or introduce a proprietary token.
- **Useful optional features:** BTCPay-like invoice/status and voluntary
  cooperative refunds; interoperable NIP-99 discovery; selectable reviewed
  policy and fee limits; provider competition and portability; private
  signed reputation assertions with disclosed source, count and scope.
- **Safe engineering:** assess [Bitcoin Core descriptors](https://github.com/bitcoin/bitcoin/blob/master/doc/descriptors.md),
  [Core BIP support](https://github.com/bitcoin/bitcoin/blob/master/doc/bips.md)
  and [Bitcoin Dev Kit Rust](https://github.com/bitcoindevkit/bdk) to reduce
  bespoke crypto/transaction code. Check exact version compatibility,
  licenses and local verification, not just repository activity. BDK-style
  building blocks do not establish contract correctness by themselves.

Public-source precedents provide concepts and interoperability, not blanket
license to copy source. Preserve the existing MIT project license and check
each dependency or adapter's terms. No externally fetched code was copied
into this research. For GPL/AGPL project implementations, follow licensing
obligations or implement from public standards independently.

## Three candidate contract profiles (product design only)

| Profile | Appropriate when | Sacrifice accepted |
|---|---|---|
| Direct pay / reputation | Both parties expressly accept direct payment exposure; suitable for simple, lower-risk or established trust transactions. | No independent principal protection; refunds require cooperation or other legal remedy. |
| Cooperative protected agreement | Parties want principal visibly committed and a jointly reviewed recovery/dispute path before shipment; normal fulfillment ends cooperatively. | Extra on-chain setup/fees and locked capital; do not make a jury review compulsory in a straightforward successful trade. |
| Enhanced protected agreement | Complex or irreversible delivery and explicit need for independent evidence review. | Pre-agreed proportionate review/guarantee budget, more time and availability risk; disputed evidence may still be inconclusive. |

Profiles are choices, not automatic amounts or claims of safety. Preview
principal **P**, optional refundable buyer and seller deposit caps, capped
reviewer budget **R**, explicit network fee allowance **F**, and declared
operator remuneration separately; show who contributes which amount, the
amount actually at risk, and agreed refund/recovery conditions before any
funding. An agreed percentage in basis points should become an exact bounded
integral-sat amount, e.g. `floor(P × review_bps / 10,000)`, with a disclosed
unspent remainder and rounding rule. No implied pooled insurance, hidden
auto-fee, unilateral editing or default confiscation. A changed term requires
fresh bilateral agreement before funding; after funding only authorized
pre-agreed paths are permitted.

## F. Roundtable priorities; user decision before next major gate

1. **Recommended A: open listing + authenticated portable case.** Build a
   synthetic NIP-99 listing-to-case adapter. Verify distinct party signing
   roles, exact bilateral choice of reviewed outcomes/limits, case-scoped key
   separation, independent local coordinator handoff and preserved explicit
   reviewer grants. Test zero unilateral changes and unresolved conflict:
   no automatic payout. No public social accounts or real trade.
2. **B: native inconclusive Regtest recovery.** First secure an offline
   canonical adapter binding case identity, reviewer entitlements, fee caps,
   jointly agreed allowed outputs and bounded recovery terms; then reproduce
   a single isolated synthetic transaction path using the already verified
   Bitcoin tooling and separate reported LN obligations. No real funds or
   inferred adverse recovery.
3. **C: minimum-market design and reputation experiments.** Compare direct,
   cooperative protected, and juried trade with simulated opt-in economic
   exposure and nonmandatory seller reputation. Measure effort, risk
   assumptions, costs and when protection is unnecessary; no claimed
   empirical fraud rate or real users. Include the pending native Windows
   reproduction as a separate validation gate.

These options follow [N02-C verified independent models](satsisquorum-n02c-handoff.md).
Nothing here renders legal classification, independent human review,
payment/escrow security or production readiness proven.
