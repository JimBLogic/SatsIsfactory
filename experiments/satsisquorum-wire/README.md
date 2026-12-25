# SatsIsquorum: local Nostr wire fixture

**Experimental, synthetic, private loopback only. No public Nostr activity, real users, or funds.**

This executable verifies a small defined subset of Nostr transport using a narrowly scoped, fixture-specific local WebSocket relay and upstream Nostr event parsing/signature/encryption APIs. It does not simulate an entire commercial service. It is intentionally not a configurable bot, relay deployment, account provisioning utility, or load generator.

## Run (Linux, Rust 1.100.1)

From this directory:

```sh
cargo test --locked
cargo run --locked
```

The first build may download pinned Rust dependencies. The executable itself accepts no arguments, starts an in-memory relay bound to IPv4 loopback on an ephemeral port, connects only to that instance, and shuts it down after the fixture. The report is one aggregate JSON line; it never includes private keys, public identities, message contents or raw signed events.

## Evidence produced

| Check | Expected outcome |
|---|---|
| Synthetic participants | 200 distinct ephemeral identities: buyer, seller, 198 candidates |
| Additional bot identity | 1 separate ephemeral identity |
| Wire publication and readback | 201 metadata records and 198 signed availability notes, exact IDs/signatures |
| Private message transport | 35 fixed messages, 70 distinct NIP-17/NIP-59 encrypted envelopes: sender and recipient copies |
| Panel invitation/acknowledgement | Two separate synthetic panels of 7 and 10 disjoint candidates, derived by deterministic ordering of verified availability authors; 17 invitations and 17 acknowledgements, each independently read from its authenticated local inbox |
| Receipt bridge | A signed, encrypted synthetic buyer receipt (case 77) is read back from the relay and verified by the offline case-flow helper: enters `COLLECTING_EVIDENCE`, selects seven fixture jurors, neither starts the review clock nor authorizes funds |
| Identity-bound private inbox | Only the intended local authenticated recipient's explicit gift-wrap query is allowed; unrelated key cannot decrypt the tested envelope |
| Out-of-fixture write gate | One valid but unlisted synthetic note refused |
| Local-only destination guard | Literal `ws://127.0.0.1:<port>` only; no external endpoint argument, DNS lookup, or proxy |

Twenty sequential authenticated WebSocket connections carry the bounded fixture. Two hundred distinct synthetic keys are **not** two hundred concurrent clients, independent human identities, funded wallets or Lightning nodes. Public follows, public relays, public promotional posts, account creation on third-party websites and public messaging are out of scope. Everything is held in memory; no persistence or production privacy, availability, scale, censorship-resistance, economic or security certification is implied. The wire panels use deterministic fixture key ordering, not a random jury lottery or linkage to the separate receipt projection’s selected jurors. The receipt bridge is one transition only: no dossier, quorum verdict, settlement or payment is integrated with the wire fixture. The case helper is not a persistent inbox replay guard. Local transport authentication checks expected synthetic identity, fresh challenge, exact relay URI, signature and bounded timestamp in the specified scenarios only. The relay is not a general Nostr server and does not provide production authorization, live subscription forwarding, discovery or deployment capabilities. Windows local wire passed on 25 December 2026.

### Protocol sources

- [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), client/relay events and subscriptions.
- [NIP-17](https://github.com/nostr-protocol/nips/blob/master/17.md), direct-message format. Tested local delivery only, not public relay list discovery or production interoperability.
- [NIP-42](https://github.com/nostr-protocol/nips/blob/master/42.md), relay authentication challenge/response.
- [NIP-59](https://github.com/nostr-protocol/nips/blob/master/59.md), gift-wrap format, using NIP-44 encryption from pinned upstream library.
- [rust-nostr 0.44.8](https://docs.rs/nostr/0.44.8/nostr/) and [tokio-tungstenite 0.26.2](https://docs.rs/tokio-tungstenite/0.26.2/tokio_tungstenite/). Versions are explicit, with `Cargo.lock` for reproducibility. The yanked nostr 0.44.2 release is not used. An earlier upstream relay-builder candidate was rejected because dependency review found [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) and [RUSTSEC-2026-0237](https://rustsec.org/advisories/RUSTSEC-2026-0237.html); neither relay-builder nor LRU remains in the replacement lockfile. Upstream `instant` is a WASM-only dependency, absent from the evaluated Linux native dependency graph; WebAssembly is unsupported and untested.

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).
