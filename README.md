# SatsIsfactory

**Bitcoin-native commercial agreement research.** An MIT-licensed laboratory
exploring how two strangers can agree a price in satoshis, retain control of the
principal and resolve disputes without depending on a single intermediary.

> [!WARNING]
> **Experimental software. Bitcoin Regtest only.** Synthetic identities, evidence
> and funds. This is not a wallet, exchange, production escrow or financial service.

[![SatsIsfactory research presentation – click to open the 14-slide overview](docs/presentation/SatsIsfactory-research-cover.png)](docs/presentation/SatsIsfactory-research-M14-preview.pdf)

**[Open the presentation (PDF)](docs/presentation/SatsIsfactory-research-M14-preview.pdf)** ·
**[Download the editable PowerPoint](docs/presentation/SatsIsfactory-research-M14.pptx)** ·
**[Follow the research history](docs/history/README.md)**

## Start here

| I want to… | Go to |
|---|---|
| Understand the idea and its limits | [Research brief](docs/research-brief.md) · [Presentation](docs/presentation/README.md) |
| See the actual experiments | [Verified settlement and reward walkthrough](docs/visual-walkthrough.md) · [Historical stress tests](docs/visual-walkthrough-legacy.md) |
| Follow each milestone, fix and next gate | [Chronological evidence and milestone history](docs/history/README.md) |
| Run tests on Windows or Linux | [Guided offline runner](experiments/satsisquorum-offline-runner/README.md) · [Cross-platform verification queue](docs/verification-queue.md) |
| Help improve the research | [Contributing](CONTRIBUTING.md) · [Current frontier](docs/history/README.md#current-frontier) · [Security scope](SECURITY.md) |

## The research question

[![Three roles and three separate layers: Nostr information, Bitcoin principal and Lightning compensation.](assets/diagrams/learn-01-three-layers.svg)](assets/diagrams/learn-01-three-layers.svg)

*Conceptual map, not proof of the complete workflow. Select the diagram to zoom.*

Can strangers trade in sats with a credible, inexpensive path for disputes?

- **Bitcoin Core**: P2WSH principal escrow and pre-agreed recovery, with
  experimental 5/7 and 7/10 jury thresholds.
- **Lightning**: bounded remuneration for eligible reviewers and independently
  checked local payment receipts.
- **Nostr-style signed events**: case, roster, evidence-reference and ballot
  commitments. Signature validity is not proof of human identity, evidence
  truth or Bitcoin spend authority.
- **Economics and governance**: explicitly modeled costs, selection,
  availability, finite balances, meaningful review, privacy and appeal.
  No separate token; no real-world fraud-rate claims.

[Architecture and assumptions](docs/arbitration-research.md) ·
[Exact economic model](docs/economics-v2.md) · [Privacy design](docs/privacy-v2.md).

## Current evidence and limitations

Snapshot through **24 December 2026, M14**. These are distinct experiments;
do not add counts or combine them into a single claimed end-to-end result.

| Verified layer | What the evidence supports |
|---|---|
| Actual Core escrow | Nine Rust-built confirmed Regtest settlements, 45 invalid candidates rejected and 41 valid alternatives accepted; Windows 11 Phase 3 reproduced after reconnect fix. [Phase 3](docs/rust-phase3.md) |
| Actual Lightning and linked historical cases | Distinct receiver nodes and real confirmed local payments. Four native 50m/100m principal cases with a 0.1% total jury budget and 27 eligible receivers, including two pre-agreed recovery cases. [Phase 5](docs/phase5-ladder.md) · [Percentage rewards](docs/percentage-rewards.md) |
| Private coordination and scale | 200 local participant Nostr keys; native transport with 20 and 30 actors/channels, separately 500 mature distinct Core coinbases in one controlled wallet. [Private lab](docs/satsisquorum-lab.md) · [500 allocations](docs/satsisquorum-500.md) |
| Offline incentive and lifecycle research | 250 lottery cases plus different finite-balance, policy, appeal and common-outage experiments. [Comparisons](docs/satsisquorum-policy-comparison.md) · [Review gates](docs/satsisquorum-review-gates.md) |
| Latest integration boundary | Signed case and independent finite accounting agree on three exact reward fixtures. A fresh two-actor Lightning transport run passed separately. [M14](docs/satsisquorum-case-integration.md) |

**Not yet demonstrated:** one actual settlement using the newest signed case
and closed review policy, 500 simultaneous actual LND nodes/channels,
independent human jurors, authentic physical evidence, real economic
viability or mainnet security. New Windows/Docker execution remains pending
where marked. [Next verification gate](docs/history/README.md#current-frontier).

## Reproduce the research

Use a fresh private test directory, Rust toolchain as pinned in each crate
and Python 3.12 for the historical orchestration scripts. No real wallet,
seeds, funds or public network endpoints. Preserve original test journals.
Do not rerun an uncertain payout.

### 1. Offline first (Windows and Linux)

The common SatsIsquorum runner checks the same seven locked Rust research
suites, generates fresh reports and reconciles the signed intent/accounting
fixtures. It does not start Docker or a network.

| Windows CMD | Linux or WSL2 terminal |
|---|---|
| `Run-SatsIsquorum-AllOffline.cmd --check` | `./Run-SatsIsquorum-AllOffline.sh --check` |
| `Run-SatsIsquorum-AllOffline.cmd --guided` | `./Run-SatsIsquorum-AllOffline.sh --guided` |
| `Run-SatsIsquorum-AllOffline.cmd` | `./Run-SatsIsquorum-AllOffline.sh` |

`--check` reports installed tools without running tests. `--guided` offers
official setup instructions, a manual recheck and an explicit Enter-to-run
step; it never installs software or silently downloads dependencies.
Run [the first-time installation and locked dependency preparation guide](experiments/satsisquorum-offline-runner/README.md)
before attempting offline compilation.

**Verified:** common Linux execution passed. Native Windows launcher and
compilation await a real Windows reproduction; older Phase 3 Windows
Regtest success remains separate. GitHub Actions are not required.

For the historical Rust-core/Python parity reference, follow the
[separate Windows and Linux preparation and commands](experiments/satsisquorum-offline-runner/README.md).
The older `Run-SatsIsfactory-Rust.cmd` and `Run-SatsIsquorum.cmd` remain available.

### 2. Isolated Regtest (only after the offline gate)

The historical Windows Docker entry point, with Docker Desktop already
running:

```cmd
Run-SatsIsfactory-Rust-Regtest.cmd --regtest --rewards
```

Follow [Phase 3](docs/rust-phase3.md), then the
[chronological cross-platform verification queue](docs/verification-queue.md).
For native Linux/WSL2 benchmark transport, follow the
[checksum-pinned native harness](experiments/satsisquorum-native/README.md).
The [native2 case](docs/satsisquorum-case-integration.md#3-fresh-actual-native-transport--verified)
and earlier 20/30 profiles are transport tests, not the latest integrated
commercial case. On Windows or Linux Docker, do not claim a profile is
verified unless its actual run has been recorded.

### 3. Inspect and preserve evidence

Every run writes its own local result or offline report. Never commit raw
wallets, secrets, payment preimages, invoices or private journals. Publish
sanitized aggregates, exact version/commit, verification scripts and report
hashes, and record a new dated entry using the [milestone template](docs/history/template.md).
The [evidence index](docs/history/README.md) links to the original reports.

## Where the code lives

| Path | Purpose |
|---|---|
| [`rust-core/`](rust-core/) | Rust policy, signed reports, actual fixture transaction builder, read-only diagnosis |
| [`scripts/`](scripts/) and [`tests/`](tests/) | Historic Python reference, local RPC/test orchestration and regression suite |
| [`experiments/satsisquorum/`](experiments/satsisquorum/) and [wire](experiments/satsisquorum-wire/) | Private coordination, signed receipts/intents, offline economic and selection models |
| [`experiments/`](experiments/) | Isolated native transport, Docker candidates, finite ledger, fairness, lifecycle, outage and accounting boundary |
| [`docs/history/`](docs/history/) | Chronological record of hypotheses, checks, defects and pending work |
| [`docs/evidence/`](docs/evidence/) | Sanitized machine-readable results; no raw private artifacts |

## Contribute

We welcome reproducible negative results and critical reviews, particularly:

1. Link the latest signed case and explicit closed review snapshot to one new actual isolated Core escrow and independently verified LND rewards.
2. Compare no-quorum, inconclusive, refund and appeal behavior without asserting a decision where evidence is insufficient.
3. Reproduce the verified native milestones on Windows/Docker and keep platform-specific differences explicit.
4. Evaluate the resource-bounded LDK alternative with independent keys/state, starting small before the 500-channel target.
5. Study consented reviewer fairness, privacy and economic incentives independently of cryptographic validity.

Open a scoped issue or PR with a hypothesis, exact steps, expected and observed
output, platform/version, test scope and limitations. Preserve historical
failures and existing reports. Use English documentation and code comments.
See [contribution requirements](CONTRIBUTING.md),
[security reporting](SECURITY.md), [upstream references](docs/upstreams.md)
and [verification frontier](docs/history/README.md#current-frontier).

## License and attribution

[MIT](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md).

CypherLab is the historical name. Some local schema, command and Compose
identifiers intentionally retain it for reproducibility. This project uses
existing Bitcoin and Lightning implementations and is not their protocol fork.
