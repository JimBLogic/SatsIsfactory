# Third-party components and references

This independent laboratory source is released under MIT. This does not
relicense third-party software or claim affiliation or endorsement.

Runtime dependencies, obtained separately:
- Bitcoin Core 32.1: [upstream MIT license and release](https://github.com/bitcoin/bitcoin/tree/v32.1). The community Docker image is not an official Bitcoin Core distribution.
- Lightning Network Daemon v0.21.8-beta: [upstream license and release](https://github.com/lightningnetwork/lnd/tree/v0.21.8-beta).
- coincurve 21.0.0: [MIT OR Apache-2.0](https://github.com/ofek/coincurve/tree/v21.0.0), wraps libsecp256k1 (separate upstream notice).
- qrcode 8.2: [BSD-style license](https://github.com/lincolnloop/python-qrcode/tree/v8.2).
- colorama 0.4.6 (Windows only): [BSD-style license](https://github.com/tartley/colorama/tree/0.4.6).

Rust phase 2 uses separately fetched, checksum-locked Cargo dependencies:
- [rust-bitcoin 0.32.103](https://crates.io/crates/bitcoin/0.32.103), CC0-1.0; its
  secp256k1 bindings and native library retain their own upstream licenses.
- [serde_json 1.0.157](https://crates.io/crates/serde_json/1.0.157), MIT OR Apache-2.0.
- The public 32-byte-message BIP340 verification vector subset is derived from
  [bitcoin/bips/bip-0340/test-vectors.csv](https://github.com/bitcoin/bips/blob/master/bip-0340/test-vectors.csv);
  BIP340 credits Pieter Wuille, Jonas Nick and Tim Ruffing, and offers its code
  under BSD-2-Clause OR MIT OR CC0-1.0. We use the public vectors under CC0-1.0,
  excluding all secret keys and auxiliary randomness.
- Other synthetic transcript fixtures were generated locally for this laboratory;
  they contain no private keys, real funds, personal data or public relay content.

References are not vendored, bundled, or execution dependencies: Polar (MIT),
[Nostr NIPs](https://github.com/nostr-protocol/nips) (repository README states
public domain), DLC specifications (CC-BY-4.0), RoboSats (AGPL-3.0).
See [pinned research references](docs/upstreams.md). These projects retain their
own licenses and attribution; no third-party implementation is included.
