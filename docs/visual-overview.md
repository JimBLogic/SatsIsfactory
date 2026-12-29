# SatsIsfactory: visual overview

[Home](../README.md) · [Evidence map](evidence-map.md) · [Run safely](start-here.md) · [History](history/README.md)

**Research overview — updated 29 December 2026 (original SVGs dated 26 December).** All funds and roles are synthetic. This guide is responsive Markdown with zoomable SVG illustrations; the older [B1 presentation](presentation/B1-gallery.md) is a dated snapshot.

## 1. What are we investigating?

[![Proposed buyer, seller and reviewer workflow; separate information, principal and reward layers.](../assets/diagrams/overview-three-layers-2026-12-26.svg)](../assets/diagrams/overview-three-layers-2026-12-26.svg)

Alice buys from Bob. Both sign the terms and agree on a recovery path. Bitcoin principal and the Lightning review budget are separate; an event signature does not establish that a parcel was delivered or that a voter is honest. The diagram is a **design**, not a claim of a deployed marketplace.

- Buyer and seller can cooperate or seek review on agreed terms.
- Nostr signed events can bind information to a case.
- Bitcoin spending conditions govern principal. Lightning may compensate eligible reviewers.
- The system has no independently verified real-world arbitration, human participants or production authority.

[Open commerce and trust](open-commerce-and-trust.md) · [Payment architecture](bitcoin-payment-architecture-comparison.md) · [Privacy design](privacy-v2.md).

## 2. What happened in one measured case?

[![N01: 50 million synthetic sats principal, 50,000 review budget, seven payments of 7,142 sats and 6 unused.](../assets/diagrams/overview-n01-2026-12-26.svg)](../assets/diagrams/overview-n01-2026-12-26.svg)

**ACTUAL LOCAL REGTEST — one fixed Linux case (N01).** A 50,000,000-sat synthetic agreement with a 5/7 threshold linked signed case terms and closed review to a confirmed Core payout and seven separate LND reward receipts. The 50,000-sat budget was the **total**, not an amount per reviewer. The measured included direct cost was **0.104662098%** for this one case; it excludes channel setup and closure, liquidity, labor and hosting costs. No general market fee or physical delivery claim.

[Read the exact N01 evidence](satsisquorum-n01.md). Older percentage-budget 50m/100m cases, including no-quorum cases, are **distinct historical experiments**, not new N01 results. [Follow the sats](visual-walkthrough.md).

## 3. What have we actually verified?

[![Evidence tree showing actual local Regtest, local signed fixtures, simulations and untested research targets.](../assets/diagrams/overview-evidence-tree-2026-12-26.svg)](../assets/diagrams/overview-evidence-tree-2026-12-26.svg)

This dated evidence tree shows the earlier research branches. The live evidence map and the interruption section below record later findings. The branches have different meanings; their counts cannot be combined into a security score.

- **Actual Regtest:** Core/LND operations on a private test chain. Not mainnet.
- **Local wire/cryptographic fixtures:** actual loopback messages, synthetic signatures and media checks. Not independent humans or public relays.
- **Offline models:** deterministic economic scenarios and same-host registry checks. Not market adoption or distributed consensus.
- **Pending:** integrated inconclusive/new 7/10 cases, authenticated coordinator recovery, funded-state Docker recovery, 500 simultaneous actual channels and human/real-world validation.

[Detailed evidence map](evidence-map.md) · [Research frontier](history/README.md#current-frontier).

## 4. How far did the scale test go?

[![Separate 20 and 30 actor WSL2 runs, 500 coinbases in one wallet, 500 synthetic Nostr keys, and modeled channel counts.](../assets/diagrams/overview-scale-2026-12-26.svg)](../assets/diagrams/overview-scale-2026-12-26.svg)

Two actual WSL2 Regtest runs used **21 and 31 distinct LND nodes respectively**, including one router in each. 20 and 30 payments were verified, with 2.52 and 3.54 GiB peak owned-process RSS. They were not concurrent. The 500 mature coinbases were produced in a **single** wallet, then associated with 500 synthetic Nostr keypairs; 1,000 distinct signed events verified and 500 tampered allocations were rejected. The reserve/liquidity split is accounting, not funding of 500 channels.

[Native transport](../experiments/satsisquorum-native/README.md#ubuntu-wsl2-reproduction--26-december-2026) · [Mining & identities](satsisquorum-500.md) · [Docker20 stop/resume](../experiments/satsisquorum-docker/README.md#windows-docker-desktop-20-actor-continuity--26-december). The Docker20 test started/resumed an **empty** separate network, with 21 matching identities and 22 retained volumes, zero channels.

## 5. What can go wrong during a payment restart?

[![Four separate actual Regtest restart experiments: two stopped with retained reservations, two verified after drain.](../assets/diagrams/overview-regtest-restart-2026-12-29.svg)](interruption-roundtable-2026-12-29.md)

**ACTUAL REGTEST — F2b, separate from N01.** The returned payment response
was discarded by the test application, then the sender was stopped and
restarted. Two later read-only observations agreed, but a channel was still
not fully reconciled.

```mermaid
flowchart LR
 S["Sender: SUCCEEDED<br/>1,234 sats"] --> R["Router: one pending HTLC<br/>1,235 sats unsettled"]
 R --> T["Receiver: SETTLED<br/>1,234 sats"]
 S --> H["Both payment histories match"]
 T --> H
 R --> P["Channel balances not reciprocal"]
 H --> Z["STOP: preserve reservation;<br/>do not resend"]
 P --> Z
```

The **1,235-sat unsettled balance is an observed state of one side of the
channel**, not an extra payment or loss to add to the principal. The fee
recorded in the payment history was 1,001 msat. This test proves why the
software must distinguish endpoint records from fully reconciled transport.
The earlier F2 result did not reach independent dual readback at all.

A distinct [F2c planned-maintenance case](payment-fault-readback-f2c.md)
waited for two matching, fully drained observations before stopping each
owned process. After four sequential restarts, all eight pre/post-drain
gates passed on the same complete reference. Its 3,210-sat test payment and
1,003-msat fee were independently observed; both funded outputs remained
unspent. This did not repair the earlier cases and does not prove that
pre-drain is possible during an unexpected outage. A fourth, distinct
[F2d case](payment-fault-readback-f2d.md) used 4,321 sats and abruptly stopped
the owned sender after drain; the complete state matched on restart. That
is process-crash continuity, not power-loss or in-flight recovery.

[F2](payment-fault-readback-f2.md) · [F2b](payment-fault-readback-f2b.md) · [F2c](payment-fault-readback-f2c.md) ·
[Recovery decisions and remaining risks](interruption-roundtable-2026-12-29.md).

## 6. Where do I go next?

- **Developer:** [Offline-first quickstart](start-here.md).
- **Researcher:** [Evidence and reproduction map](evidence-map.md).
- **Reviewer:** [History and pending hypotheses](history/README.md#current-frontier).
- **Contributor:** [Contribution guide](../CONTRIBUTING.md).
- **Visual archive:** [B1 presentation and earlier slides](presentation/README.md).

[Back to home](../README.md).
