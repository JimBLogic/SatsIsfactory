# SatsIsfactory glossary

[Home](README.md) · [Visual overview](docs/visual-overview.md) · [Evidence map](docs/evidence-map.md)

The vocabulary below describes the laboratory, not a standardized commercial protocol.

| Term | In this project |
|---|---|
| Satoshi (sat) / millisatoshi (msat) | 100,000,000 sats = 1 BTC. 1 sat = 1,000 msat; Lightning fee accounting can use msat. |
| Principal | The agreed purchase amount protected by the research transaction; separate from fees, reserves and rewards. |
| Regtest | A private Bitcoin testing chain whose blocks the experiment controls. Test coins have no mainnet value. |
| Escrow / spending conditions | Experimental Bitcoin output rules that constrain who can authorize a spend. They cannot establish the truth of delivery evidence. |
| Settlement | A disposition of the principal. Actual Regtest confirmation is distinct from a signed intent or an offline plan. |
| Nostr identity / npub | A public-key identity, not proof of a unique human. Local signed events in this lab do not establish public reputation. |
| Evidence receipt | A commitment to received evidence or its derivative, not proof the contents are truthful or the buyer accepted the item. |
| Reviewer / juror | A proposed volunteer evaluating a dispute. A simulated role or distinct LND node does not demonstrate an independent human. |
| Panel / quorum | Panel = enrolled seats; quorum = threshold of qualifying agreement (e.g. 5 of 7). Missing quorum is not a verdict. |
| Standby / review reward | Modeling of compensation for availability and active review, not for favoring either party. |
| Recovery / referral | Explicitly agreed path if the normal decision cannot be reached. A referral alone does not authorize spending. |
| Attempt journal | Local durable record preventing an uncertain attempt from being blindly repeated in its supported scope. It is not distributed exactly-once proof. |
| Ring / channel | A test topology or payment channel. Separate networks, keys, channels, payments and participants are different units. |
| Synthetic / offline / actual Regtest | Distinct evidence classes: fictional modeled inputs, verified local calculations/signatures, or an observed operation on the isolated test chain. |

For protocol terminology, start with the actual [Bitcoin and Lightning upstream sources](docs/upstreams.md) and [Nostr NIPs](https://github.com/nostr-protocol/nips). Local names are not claims of interoperability.
