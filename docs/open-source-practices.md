# Repository practices: learning from established open source

[Home](../README.md) · [Contributing](../CONTRIBUTING.md) · [Research frontier](history/README.md#current-frontier)

Review date: 26 December 2026. Comparison concerns repository usability and contributor practice, not protocol effectiveness or security equivalence. Based on the primary project pages linked below; no external code copied.

| Reference | Observed practice | SatsIsfactory adoption |
|---|---|---|
| [Bitcoin Core contributing](https://github.com/bitcoin/bitcoin/blob/master/CONTRIBUTING.md) | Focused patch proposals, review and author-explained test evidence | Scope-first contribution instructions and PR verification checklist |
| [LDK / Rust-Lightning](https://github.com/lightningdevkit/rust-lightning) | Separates components, integration responsibilities and glossary | Existing code map retained; new glossary of local research terms |
| [Bitcoin Dev Kit](https://github.com/bitcoindevkit/bdk) | Clear crate purposes and explicit Rust toolchain/build requirements | Preserve pinned Rust, locked cache and one shared cross-platform entry point; no new dependencies |
| [RoboSats](https://github.com/RoboSats/robosats) | Explains a transaction with human roles and links to teaching material | Retain visual case walkthrough, clarify research status; documentation inspiration only, not AGPL code reuse |
| [BTCPay Server](https://github.com/btcpayserver/btcpayserver) | Entry points by audience and a separate security route | Retain progressive homepage, add concrete contributor paths and private reporting guidance |
| [Nostr NIPs](https://github.com/nostr-protocol/nips) | Indexed specifications with selective implementation | Keep research claims separate from upstream protocol requirements; no implied full NIP compatibility |
| [GitHub issue/PR templates](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/about-issue-and-pull-request-templates) | Structured inputs for contributors | Three public issue templates and a PR checklist; security-sensitive reports remain private |

## Baseline and next priorities

The reviewed baseline was main commit [078720e](https://github.com/JimBLogic/SatsIsfactory/commit/078720e159abf5aa4a7eae8a8eb6a73039a2384e). It already had MIT licensing, a security policy, offline Windows/Linux instructions, evidence receipts, a visual overview and dated research history. It had no repository-local .github directory or GitHub Releases. This update adds contributor navigation and community files without moving code, changing payment paths or rerunning experiments.

| Priority | Remaining improvement | Acceptance gate |
|---|---|---|
| High | Repeatable PR CI for offline checks on Windows and Linux | A reviewed, bounded workflow; pinned toolchain and dependencies; least-privilege token; no wallet, Docker payment, public relay or secrets; actual successful CI runs before displaying any badge |
| High | Independent review of the most important unresolved research questions | Small, bounded proposals with sources and reproducible evidence; do not describe maintainer checks as external review |
| Medium | Versioned research snapshots | Exact source revision, evidence index, limits, and platform-specific reproduction guide; no production binaries or mainnet claims |
| Medium | Consistent architecture and terminology | Keep one canonical glossary and history; follow the existing visual review policy instead of copying documentation |
| Later | Repository discovery and community settings | Relevant real topics, optional discussions and verified private reporting channel; maintain only what can be supported |

This is a documentation/community improvement, **not additional technical verification**. No release, CI workflow, badge, settings change or external outreach is being claimed. The [research frontier](history/README.md#current-frontier) remains the source of technical priorities.
