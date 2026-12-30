# Third-party components and references

**English (default)** · [Español](THIRD_PARTY_NOTICES.es.md)

This independent laboratory source is released under [MIT](LICENSE). This does
not relicense third-party software, data, documentation, brands or media,
or claim affiliation or endorsement. The laboratory is research-only (local
Regtest and synthetic fixtures), not a production or financial service.

## Runtime dependencies, obtained separately

- Bitcoin Core 32.1: [upstream release tree](https://github.com/bitcoin/bitcoin/tree/v32.1) · [MIT COPYING](https://github.com/bitcoin/bitcoin/blob/v32.1/COPYING).
- Lightning Network Daemon v0.21.8-beta: [upstream release tree](https://github.com/lightningnetwork/lnd/tree/v0.21.8-beta) · [LICENSE](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/LICENSE).
- The lab uses the community Bitcoin Docker image, not an official Bitcoin Core distribution: [32.1 image recipe](https://github.com/willcl-ark/bitcoin-core-docker/blob/master/32.1/Dockerfile). The LND image is separately obtained from its publisher; see that release's license and image-specific notices before redistribution.
- coincurve 21.0.0: [upstream MIT OR Apache-2.0 and compiled-artifact NOTICE](https://github.com/ofek/coincurve/blob/v21.0.0/NOTICE), including separate CFFI and libsecp256k1 notices.
- qrcode 8.2: [upstream BSD-style LICENSE](https://github.com/lincolnloop/python-qrcode/blob/v8.2/LICENSE).
- colorama 0.4.6 (Windows only): [upstream BSD-style LICENSE](https://github.com/tartley/colorama/blob/0.4.6/LICENSE.txt).

Python version pins are in [requirements-commerce.txt](requirements-commerce.txt).

## Rust direct dependency inventory

The 30 December 2026 documentation review examined the 21 Cargo manifests on
the default branch. The following table indexes separately fetched direct
dependencies; it is not a full transitive inventory or a declaration that all
package artifacts or dependency combinations have been licensed for redistribution.
Respect the actual notices and licenses delivered with each package, including
native code and transitive dependencies.

| Direct dependency | Source and declared licensing |
| --- | --- |
| [rust-bitcoin 0.32.103](https://crates.io/crates/bitcoin/0.32.103) | CC0-1.0; secp256k1 bindings/native library retain their own licenses. |
| [serde_json 1.0.157](https://crates.io/crates/serde_json/1.0.157) | MIT OR Apache-2.0. |
| [serde_core 1.0.230](https://github.com/serde-rs/serde/blob/v1.0.230/serde_core/Cargo.toml) | MIT OR Apache-2.0 (tag metadata). |
| [rand 0.8.8](https://docs.rs/crate/rand/0.8.8) | MIT and Apache-2.0 license files; see release documentation. |
| [nostr 0.44.8](https://github.com/nostr-net/rust-nostr/blob/master/LICENSE) | Upstream MIT; exact packaged release notice remains unverified. |
| [sha2 0.10.9](https://docs.rs/crate/sha2/0.10.9) | MIT OR Apache-2.0 (release documentation). |
| [chacha20poly1305 0.10.1](https://docs.rs/crate/chacha20poly1305/0.10.1) | MIT OR Apache-2.0 (release documentation). |
| [futures-executor 0.3.31](https://github.com/rust-lang/futures-rs/blob/0.3.31/futures-executor/Cargo.toml) | MIT OR Apache-2.0 (tag metadata). |
| [hex 0.4.3](https://docs.rs/crate/hex/0.4.3) | MIT OR Apache-2.0 (release documentation). |
| [tokio 1.55.0](https://docs.rs/crate/tokio/1.55.0) | MIT (release documentation). |
| [tokio-tungstenite 0.26.2](https://github.com/snapview/tokio-tungstenite/blob/v0.26.2/Cargo.toml) | MIT (tag metadata). |
| [futures-util 0.3.34](https://docs.rs/crate/futures-util/0.3.34) | MIT OR Apache-2.0 (release documentation). |

Versions for tokio and futures-util are taken from the [wire experiment lockfile](experiments/satsisquorum-wire/Cargo.lock), since its manifest uses version ranges. No package artifacts were downloaded for this documentation review; the precise packaged notice for nostr 0.44.8 remains pending. Before distributing a binary or container, review the actual resolved lockfiles, bundled notices and licenses, and image contents for that build.

## Protocol specifications, research citations and fixture data

- [Bitcoin Improvement Proposals (BIPs)](https://github.com/bitcoin/bips): individual proposals have their own licensing terms. The BIP340 public 32-byte-message verification vector subset is derived from [test-vectors.csv](https://github.com/bitcoin/bips/blob/master/bip-0340/test-vectors.csv). [BIP340](https://github.com/bitcoin/bips/blob/master/bip-0340.mediawiki) credits Pieter Wuille, Jonas Nick and Tim Ruffing, and lists separate document licensing (BSD-2-Clause) and code licensing (BSD-2-Clause OR MIT OR CC0-1.0). The laboratory uses the public vector subset under the previously documented CC0-1.0 code-license choice, excluding all secret keys and auxiliary randomness.
- [Lightning BOLT specifications](https://github.com/lightning/bolts/blob/master/README.md): CC-BY-4.0 as declared by the upstream README. Distinct from LND software.
- [Nostr NIPs](https://github.com/nostr-protocol/nips/blob/6de9d2415411fbaf8f6fa808eb0332d643392479/README.md#license): the pinned README states that NIPs are public domain. The Nostr protocol specifications and the Rust implementation are separate sources.
- [Pinned research sources and licenses](docs/upstreams.md): Polar (MIT), DLC specifications (CC-BY-4.0), RoboSats (AGPL-3.0). These are reference sources, not vendored, bundled or runtime dependencies. Respect each original license and attribution.
- Other synthetic transcript fixtures were generated locally for this laboratory; they contain no private keys, real funds, personal data or public relay content.

## Visual evidence, media and fonts

- [Diagram provenance and interpretation](assets/diagrams/README.md) connects diagrams to research claims, original protocol specifications and dated evidence. Translated overview diagrams preserve the same source claims and limitations; they are not new test results.
- The [branding avatar](assets/branding/SatsIsfactory-avatar.svg), [banner](assets/branding/SatsIsfactory-banner.svg) and [profile banner](assets/branding/SatsIsfactory-profile-banner.svg) use self-contained SVG shapes/text as project marks. The examined artwork uses Bitcoin-inspired visual cues, not a statement of endorsement.
- The three demonstration images in [n02-synthetic-preview](assets/diagrams/n02-synthetic-preview/) are documented as explanatory copies of synthetic local media. See the [original experiment documentation](docs/satsisquorum-n02-redaction.md).
- [FFmpeg legal information](https://ffmpeg.org/legal.html), [ImageMagick license](https://imagemagick.org/license/) and [DejaVu Fonts license](https://dejavu-fonts.github.io/License.html) are the original sources for separately obtained media tools and fonts. Actual build options and redistribution rights must be checked for any bundled binaries or embedded fonts.
- [Historical presentations](docs/presentation/README.md) retain their dated scope. The additional raster artwork `assets/branding/cooking.png` and `assets/social/satsisfactory-nostr-2026-12-26.png`, and binary presentation assets (including any embedded fonts or media), have not been independently cleared for third-party redistribution in this review. Their complete source/rights records remain to be verified; do not treat the repository MIT license as such clearance.

No new experiments, payments, network services or assets were produced in this attribution review. It is not a legal compliance certification.
