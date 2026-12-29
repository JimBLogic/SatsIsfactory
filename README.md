# SatsIsfactory

> **Draft research candidate (PR #48).** Main is a different revision. Linux evidence is recorded; Windows validation of the new recovery suite remains pending. Use the pinned candidate source below, not the moving main branch.

**Can strangers trade in bitcoin with a credible, inexpensive path for disputes?**

SatsIsfactory is an open-source research laboratory exploring how buyers and sellers could sign agreed terms, protect the principal under Bitcoin spending conditions, and compensate reviewers in sats when evidence is disputed. No new token or mandatory platform is assumed as a design goal.

> [!WARNING]
> **Research only. Regtest and synthetic fixtures.** This is not a marketplace, wallet, exchange, production escrow, arbitration service or financial product. Cryptography can verify signatures and spending conditions, not delivery, quality or honest human judgment.

**[Understand the idea](docs/visual-overview.md)** · **[See the evidence](docs/evidence-map.md)** · **[Run safely](docs/start-here.md)** · **[Contribute](CONTRIBUTING.md)** · **[Glossary](GLOSSARY.md)**

## The research question

[![Conceptual workflow: agreed terms, separately protected principal, signed evidence review and bounded Lightning rewards.](assets/diagrams/overview-three-layers-2026-12-26.svg)](docs/visual-overview.md)

*Select the illustration to explore the current visual guide. This is a proposed workflow, not a deployed service.*

1. **Agree:** buyer and seller sign terms in sats, evidence requirements, limits and recovery rules.
2. **Protect:** Bitcoin escrow enforces agreed spending conditions. A receipt is not acceptance of product quality.
3. **Review:** signed Nostr-style statements carry case information; reviewers can be compensated through Lightning for eligible participation, not for voting for a particular party.

[Architecture and assumptions](docs/arbitration-research.md) · [Open commerce and trust](docs/open-commerce-and-trust.md) · [Payment architecture comparison](docs/bitcoin-payment-architecture-comparison.md).

## Current evidence and limitations

**Updated 29 December 2026.** The rows below describe separate experiments, not one end-to-end commercial service.

| What has run | What this proves (and does not) |
|---|---|
| **Actual Regtest settlement** | One linked 50m-sat 5/7 Linux case: confirmed Core payout and seven distinct LND reward receipts. Older Windows/Docker Phase 5 cases separately verified. [N01](docs/satsisquorum-n01.md) · [Windows evidence](docs/windows-verification-2026-12-25.md) |
| **Local evidence and identities** | 48/48 synthetic media frames; 45/45 continuity/envelope assertions; 200 local wire participants. No physical delivery or human identity proof. [Evidence](docs/evidence-map.md#local-evidence-and-coordination) |
| **Offline policy/economics** | 657,600 reported B1–B5 synthetic rows; 32 same-host registry races in B5. No real reviewer demand or distributed reservation guarantee. [Models](docs/evidence-map.md#portable-agreements-and-economic-models) |
| **Actual local scaling** | Two separate WSL2 networks with 20 and 30 actors, 50 test payments in total; 500 mature coinbases in one wallet and 500 local Nostr associations. Not 500 actual funded channels. [Scale](docs/satsisquorum-500.md) |
| **Local interruption** | Four controlled writer stops and seven controlled copy-process stops; bounded local journal and read-only inspection. No automatic recovery or payment. [B6–B6d](docs/fair-queue-b6d.md) |
| **Docker infrastructure** | 21/21 LND identities and 22 volumes retained after graceful stop/resume; chain at genesis, zero channels. No funded-state recovery. [Continuity](experiments/satsisquorum-docker/README.md#windows-docker-desktop-20-actor-continuity--26-december) |

[Evidence tree, exact receipts and limitations](docs/evidence-map.md) · [Chronological history](docs/history/README.md).

### What is next?

- **B6 (Linux verified, Windows pending):** [read-only interruption evidence](docs/fair-queue-b6.md) at four real local writer checkpoints. B6b preserves two records in a detached local test copy. B6c tests its readiness gate under seven interruptions. B6d aligns writer and inspector capacity. [B6b](docs/fair-queue-b6b.md) · [B6c](docs/fair-queue-b6c.md) · [B6d](docs/fair-queue-b6d.md). No automatic reconciliation, unlock, payout or retry.
- **F1 (offline verified, Windows pending):** [uncertain payment acknowledgements](docs/payment-observation-f1.md); [F1b](docs/payment-observation-f1b.md) retains allocations when readback is incomplete; [F1c](docs/payment-observation-f1c.md) adds bounded replay. Abstract accounting never authorizes reissue.
- **F2 (actual Regtest negative result):** [payment acknowledgement and restart](docs/payment-fault-readback-f2.md); one request dispatched, sender restarted, channel-readiness deadline expired, reservation held; no resend. [F2b](docs/payment-fault-readback-f2b.md) observed matching payment history while transport remained pending. [F2c](docs/payment-fault-readback-f2c.md) verified four planned daemon restarts after confirmed channel drain; [F2d](docs/payment-fault-readback-f2d.md) verified one abrupt sender process stop after drain. Neither proves in-flight interruption tolerance.
- **N02/N03:** [N02-D signed referral boundary](docs/satsisquorum-n02d-referral-gate.md) passed offline; integrated inconclusive or 7/10 case, agreed recovery and actual earned-credit accounting remain pending.
- **N04/N05:** N01 Windows/Docker adapter, funded-state recovery and staged scale with resource guards.
- **N06:** consented human review, authentic evidence, privacy and market viability. No mainnet use.

[Interruption and recovery roundtable](docs/interruption-roundtable-2026-12-29.md) · [Full research frontier](docs/history/README.md#current-frontier).

## Reproduce the research

For the next Windows session, use the [reviewed candidate ZIP (`246ba477`)](https://github.com/JimBLogic/SatsIsfactory/archive/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b.zip) or the pinned Git workflow in the [Windows queue](docs/windows-next-session-2026-12-29.md). The implementation receipt references its recorded parent revision; the candidate ZIP includes that implementation and the reviewed documentation. A ZIP has no Git metadata: record the exact download URL and verify an independent digest when available; Git pinning is preferred. The [stable main ZIP](https://github.com/JimBLogic/SatsIsfactory/archive/refs/heads/main.zip) is a different, older research snapshot and does not include these candidate-only recovery instructions.

Start with the **offline**, guided Rust suite. It neither starts Docker nor makes payments. Prepare the locked dependency cache explicitly; see the [first-time guide](experiments/satsisquorum-offline-runner/README.md).

| Terminal | Check prerequisites only |
|---|---|
| Windows PowerShell | `& .\Run-SatsIsquorum-AllOffline.cmd --check` |
| Windows CMD | `Run-SatsIsquorum-AllOffline.cmd --check` |
| Linux / WSL2 Bash | `./Run-SatsIsquorum-AllOffline.sh --check` |

Then follow the [guided offline procedure](docs/start-here.md). Windows and Linux passed the 42-step suite. The [next Windows session](docs/windows-next-session-2026-12-29.md) groups new tests; a [narrow recovery-only runner](experiments/satsisquorum-recovery-runner/README.md) avoids repeating that historical suite. The [verification queue](docs/verification-queue.md) distinguishes completed, read-only and pending checkpoints.

**Do not replay completed or uncertain Regtest payouts, delete volumes, or reuse real wallet data.** Actual tests have their own distinct projects and journals. Share sanitized reports only.

## Where the code lives

| Path | Purpose |
|---|---|
| [`rust-core/`](rust-core/) | Rust policy, signature verification, experimental transaction builder |
| [`experiments/`](experiments/) | Isolated Rust fixtures, native transport and Docker profiles |
| [`scripts/`](scripts/) · [`tests/`](tests/) | Historic Python orchestration and regression reference |
| [`docs/`](docs/README.md) | Navigable documentation, history and receipts |

## Contribute

You can help without running nodes: review a diagram, independently check report arithmetic, or reproduce an offline fixture. Negative results are welcome. [Pick a contribution](CONTRIBUTING.md#choose-a-first-contribution) or [open an issue](https://github.com/JimBLogic/SatsIsfactory/issues/new/choose). Report sensitive security issues privately, following the security policy.

For research changes, record revision, environment, expected and actual outcomes, scope and limitations. Keep historical evidence intact; a documentation edit is not a new experiment.

[Contributing](CONTRIBUTING.md) · [Security scope](SECURITY.md) · [Upstream sources](docs/upstreams.md).

## Presentation archive and license

[**Current visual overview (29 December)**](docs/visual-overview.md) · [Historical B1 slideshow (24 December)](docs/presentation/B1-gallery.md) · [Editable PowerPoint](docs/presentation/SatsIsfactory-research-B1.pptx) · [Presentation archive](docs/presentation/README.md).

[MIT](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md).

CypherLab is the historical name. Some local schema, command and Compose identifiers intentionally retain it for reproducibility. This project uses existing Bitcoin and Lightning implementations and is not their protocol fork.
