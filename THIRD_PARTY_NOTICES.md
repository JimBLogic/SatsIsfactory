# Third-party components and references

This independent laboratory source is released under MIT. This does not
relicense third-party software or claim affiliation or endorsement.

Runtime dependencies, obtained separately:
- Bitcoin Core 32.1: [upstream MIT license and release](https://github.com/bitcoin/bitcoin/tree/v32.1). The community Docker image is not an official Bitcoin Core distribution.
- Lightning Network Daemon v0.21.8-beta: [upstream license and release](https://github.com/lightningnetwork/lnd/tree/v0.21.8-beta).
- coincurve 21.0.0: [MIT OR Apache-2.0](https://github.com/ofek/coincurve/tree/v21.0.0), wraps libsecp256k1 (separate upstream notice).
- qrcode 8.2: [BSD-style license](https://github.com/lincolnloop/python-qrcode/tree/v8.2).
- colorama 0.4.6 (Windows only): [BSD-style license](https://github.com/tartley/colorama/tree/0.4.6).

References are not vendored, bundled, or execution dependencies: Polar (MIT),
[Nostr NIPs](https://github.com/nostr-protocol/nips) (repository README states
public domain), DLC specifications (CC-BY-4.0), RoboSats (AGPL-3.0).
See [pinned research references](docs/upstreams.md). These projects retain their
own licenses and attribution; no third-party implementation is included.
