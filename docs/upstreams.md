# Pinned sources and licenses

Metadata and reference review date: 2026-12-22. Pinned references are reproducible links; they are not included as submodules or runtime dependencies. The original licenses and rights are preserved.

| Path | Commit | Use |
|---|---|---|
| `upstream/polar` | [`69edccd2a7a7`](https://github.com/jamaljsr/polar/commit/69edccd2a7a7880416c5743f877bbeba2a50ba38) | MIT · release v4.0.0 · operational tool |
| `upstream/nips` | [`6de9d2415411`](https://github.com/nostr-protocol/nips/commit/6de9d2415411fbaf8f6fa808eb0332d643392479) | NIP-13, NIP-17, and NIP-99 · design specifications, not executables |
| `upstream/dlcspecs` | [`9cd9148938c6`](https://github.com/discreetlogcontracts/dlcspecs/commit/9cd9148938c616690c79d99ec6f330e213c246c5) | CC-BY-4.0 · draft DLC specifications, not a certification |
| `upstream/robosats` | [`3073bddac8db`](https://github.com/RoboSats/robosats/commit/3073bddac8dbbec7fa1fb4f0b31505aad6532457) | AGPL-3.0 · reference for deposits and disputes; do not integrate or deploy without reviewing the license |

- Do not download the references to run the lab. Polar is used through the official installer; its source remains available for understanding and debugging. Specifications are consulted before designing. RoboSats is an AGPL technical reference, not a runtime dependency or a reused codebase without license review.
- Nostr: consult the specific license and attribution of each contribution before distributing derivative material.
- DLC: this snapshot is old and its specifications are research material; it is not presented as a validated implementation.
- [Polar MCP](https://github.com/jamaljsr/polar-mcp) may be of interest for controlling the lab through agents. It has not been connected or authorized: its tools, permissions, and node exposure would first need review, with a requirement for local Regtest only. Do not install it now.
- [Lightning Labs documentation](https://docs.lightning.engineering/lightning-network-tools/taproot-assets/polar) and [Polar manual](https://github.com/jamaljsr/polar/blob/v4.0.0/README.md).
- [Bisq: security deposits](https://bisq.wiki/Security_deposit/) and [arbitration risk](https://bisq.wiki/arbitration/).
- [Kleros: arbitration](https://docs.kleros.io/concepts/dispute-resolution) and [PBFT, Castro and Liskov](https://pdos.lcs.mit.edu/6.824/papers/castro-practicalbft.pdf).

Before updating a pin, check upstream, the license, advisories, compatibility, and the lab tests. Never use `latest` automatically in reproducible environments.
