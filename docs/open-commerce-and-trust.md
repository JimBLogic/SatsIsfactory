# Open commerce: reduce mandatory trust, make remaining trust explicit

**Research objective and design choices, not a deployed marketplace or an
insurance service.** SatsIsfactory is intended to explore whether a
pseudonymous seller and buyer who do not already trust each other can trade a
lawful good or service in bitcoin using voluntarily agreed safeguards,
without relying on an established retailer or mandatory single intermediary.

Direct irreversible payment may expose the buyer to non-delivery or
misrepresentation. Sellers also face shipment, withholding, disputed
acceptance, delivery and opportunity costs. Removing one risk does not
remove the others. Before any principal is locked, both parties should be
able to see and agree to the exact terms, risk allocation, limits and a
bounded agreed exit. Bitcoin verifies permitted signatures and transactions,
not whether a parcel contains the promised goods.

## Design direction

- Open discovery: an eligible seller could publish a signed listing under
  their own public key (npub) using the existing [NIP-99 classified listing
  specification](https://github.com/nostr-protocol/nips/blob/master/99.md).
  Compatibility is a goal, not an implemented marketplace. A NIP is a
  protocol proposal, not an identity. A public key identifies an event
  signer; it does not prove a unique human, a merchant's reliability,
  authorization to sell an item, or a lawful transaction.
- Negotiated, versioned terms: description, price in integral sats,
  acceptance evidence, time windows, permitted outcomes, allocation rules,
  optional buyer/seller refundable security deposits, capped reviewer and
  coordinator compensation, routing/miner allowance and bounded recovery
  agreed by both parties. Display exact sats and percentage basis, with
  deterministic rounding, and require explicit affirmative assent.
  No fee drawn from principal unless a specific lawful permitted outcome
  is explicitly pre-agreed. No arbitrary post-funding modification.
- Simplicity before complexity: ordinary low-risk transactions may be
  adequately served by existing reputation and a direct payment, or mutually
  accepted staged payment. A new seller can build a history from modest
  transactions; do not make a consolidated merchant's reputation or our
  approval a compulsory condition of access. For significant irreversible
  obligations consider a proportionate, clearly disclosed evidence and
  recovery policy. **A contractual security deposit is not insurance,** a
  licensed insurer or a guarantee of full recovery.
- Buyer privacy: allow a case-scoped key/reference, collect only necessary
  details, and avoid permanent public linkage of buyers, physical addresses,
  shipment identifiers or private funds. Sellers may voluntarily use a
  stable public identity for reputation; it is not legal identification.
  Reputation should be a portable set of appropriately disclosed and
  verifiable claims, not a centrally assigned truth score. Count, recency,
  independence and scope matter. Collusion, fabricated trades, key
  changes and concentrated reputation issuers remain separate unresolved
  constraints. No compulsory publication of buyer history or raw evidence.
- Make the coordinator replaceable: multiple independent implementations,
  interoperable listing and contract formats, authenticated portable state,
  no single unilateral spending key, pre-agreed recovery, independent
  verification and realistic exit even if an operator ceases service.
  The current tests establish pieces only, not those product guarantees.
- Unresolved evidence is not fault. Physical delivery and quality may require
  consented human witnesses and jurors. Signed statements establish
  provenance of assertions, not the truth of their content. Referral,
  appeal and recovery are explicit, not disguised automatic guilt.

## How to measure decentralization

Discovery (can listings be seen without our server?), contract formation
(can parties verify and sign without our permission?), principal control
(can an operator spend or censor it alone?), evidence (can access and
availability survive an operator change without leaking private data?),
review (can participants choose an operator or panel without vendor lock-in?),
reputation (can claims be checked independently and ported?), and recovery
(can a case exit within the agreed constraints during outage?). Independence
in one layer does not establish decentralization in the others.

## Comparison with payment and P2P systems

- [BTCPay Server](https://docs.btcpayserver.org/FAQ/General/) is open-source
  noncustodial invoicing; merchant receives directly. Refunds are
  merchant-managed, not independent evidence arbitration.
- [RoboSats federation](https://github.com/RoboSats/robosats/blob/main/federation.md)
  demonstrates choice and competition among coordinators for BTC/fiat
  trades. A coordinator nevertheless manages the individual dispute and
  [trade bonds](https://github.com/RoboSats/robosats/blob/main/docs/_pages/docs/03-understand/04-bonds.md).
- [Mostro](https://mostro.network/docs-english/what-is-mostro.html) offers
  Nostr-mediated Lightning exchange, with held invoices, operator selection
  and an [accumulated reputation](https://mostro.network/docs-english/reputation.html).
  Its [dispute documentation](https://mostro.network/docs-english/disputes.html)
  assigns evidence assessment to the node administrator. A decentralized
  set of operators is not equivalent to a trustless individual dispute.

Their published descriptions are architectural references; no independent
production audit or simulated market adoption evidence is established here.
Learn from their portability, invoice status, bounded time and fee rules,
operator competition and reputation, without assuming trust in the
individual operator has disappeared. Do not copy protected code or assume
different software licenses are compatible.

Proposed research order: authenticated portable agreements and selective
evidence access, typed bounded recovery and reviewer liability reconciliation,
controlled local Regtest verification, independent audit and only then
consented user studies. Compliance, privacy, consumer rights and any legally
required identity verification or insurance classification are separate
requirements before any real service. Pseudonymity must not be used to
evade applicable legal checks.

See the [broader payment/escrow architecture decision matrix](bitcoin-payment-architecture-comparison.md) for what to adopt, test separately, or avoid as a mandatory dependency.
