# A · NIP-99 discovery to portable signed agreement

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

[![From signed listing to independently readable agreement](../assets/diagrams/portable-agreement-flow.svg)](../assets/diagrams/portable-agreement-flow.svg)

## Hypothesis

A signed listing should not become an obligation until both parties accept
the same explicit terms. A replacement coordinator should be able to check
those terms without the original coordinator's private key or interpretation.
This is the smallest offline artifact experiment, not yet authenticated
distributed state recovery.

The [NIP-99 draft](https://github.com/nostr-protocol/nips/blob/master/99.md)
defines addressable classified listings; this fixture freezes the exact event
ID, not the mutable address. [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md)
defines signed events. Application-specific synthetic statements are not new
NIPs or production protocols. The SAT price tag is a restricted local profile.

| Role | What it signs |
|---|---|
| Seller | Listing and bilateral acceptance |
| Buyer | Identical canonical agreement |
| Coordinator A | Export binding both approval event IDs |
| Coordinator B | Acknowledgment binding the export event ID |

## Illustrative policy (no balances moved)

| Field | Explicit value |
|---|---:|
| Principal | 50,000,000 sats |
| Total reviewer budget (0.1%) | 50,000 sats |
| Separate fee cap | 3,000 sats |
| Each party's refundable bond assumption | 100,000 sats |
| Review threshold | 5 of 7 |
| Review window | 24 hours (terms only) |

A referral on inconclusive evidence is not a payment or finding of fault.
The signed fixture explicitly has no funding authorization. The numbers are
test parameters, not fee quotes, insurance, or economic guarantees.

## Evidence and scope

Linux, Rust 1.100.1, pinned Nostr 0.44.8 and serde_json 1.0.157.
[Code and reproduction commands](../experiments/satsisquorum-portable-agreement/README.md).
The separate readback uses the original synthetic expected terms and copied
public bundle; no signer private key is exported.

**Observed on Linux:** 17 new unit tests passed, including a valid replacement
listing signed by the same seller being refused under the original agreement.
Formatting, strict Clippy and build passed; 14 earlier N02-B/C unit tests
also passed. The exported 7,035-byte fixture was copied to a fresh directory
and a separate executable process verified it using the retained anchor.
The reports were byte-identical; the original bundle hash was unchanged.
Four additional CLI checks stopped as expected: changed review budget,
changed price, duplicate JSON field and existing output directory.
[Machine-readable report](evidence/portable-agreement-a-linux.json).

The reviewer identified the limit of the constant synthetic case identifier,
application-specific canonical JSON and fixed verification tick (20).
Multiple simultaneous real cases, interoperable canonicalization and unique
event coordinates, a trusted clock, and independently provisioned anchors
remain untested. The replacement listing test was added after the review.

The remaining gates are: externally authenticated consent/context, real
independent coordinator endpoints, encrypted transport, persistent
anti-replay state, a flexible typed contract schema with explicit negotiated
recovery, and an isolated Core/LND adapter. No public marketplace,
real-time expiry, payment, custody, human identity, privacy guarantee,
physical delivery, or mainnet readiness is established by this fixture.

**Follow-up:** [A2 local subprocess interruption and signed continuation](portable-handoff-a2.md) addresses the same-process limitation, not independent operator or network trust.
