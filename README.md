# SatsIsfactory

**Bitcoin-native commercial agreement research.** An MIT-licensed laboratory
exploring how two strangers can agree a price and safeguards in satoshis,
retain control of principal and resolve disputes without depending on a
single mandatory intermediary. Open listings, portable reputation and agreed
protection are design goals, not deployed features. [Open commerce and trust](docs/open-commerce-and-trust.md) · [Payment architecture comparison](docs/bitcoin-payment-architecture-comparison.md).

> [!WARNING]
> **Experimental software. Bitcoin Regtest only.** Synthetic identities, evidence
> and funds. This is not a wallet, exchange, production escrow or financial service.

[![SatsIsfactory research presentation – current B1 research snapshot](docs/presentation/SatsIsfactory-research-B1-cover.png)](docs/presentation/B1-gallery.md)

**[Open the presentation (mobile-friendly)](docs/presentation/B1-gallery.md)** · [PDF](docs/presentation/SatsIsfactory-research-B1-preview.pdf) ·
**[Download the editable PowerPoint](docs/presentation/SatsIsfactory-research-B1.pptx)** ·
**[Follow the research history](docs/history/README.md)**

[Research status, hypotheses and next tests](docs/research-status-2026-12-24.md) · [Latest B5: bounded queue and local reservations](docs/fair-queue-b5.md) · [B4: scheduled availability and competing cases](docs/availability-slots-b4.md) · [B3: dynamic enrollment and standby readiness](docs/dynamic-standby-b3.md) · [B2: standby sensitivity and reoffers](docs/standby-market-b2.md) · [B1: standby market and sponsor splits](docs/standby-market-b1.md) · [A3: scoped encrypted evidence](docs/portable-evidence-a3.md) · [A2: local coordinator interruption](docs/portable-handoff-a2.md) · [A1: portable signed agreement (local fixture)](docs/portable-agreement-a.md) · [Latest N02-C results and diagram](docs/satsisquorum-n02c-handoff.md) · [N02-B results](docs/satsisquorum-n02b-continuity.md) · [Fresh exact-published Linux reproduction](docs/evidence/satsisquorum-n02-published-reproduction.json).

## Start here

| I want to… | Go to |
|---|---|
| Understand the idea and its limits | [Research brief](docs/research-brief.md) · [Presentation](docs/presentation/README.md) |
| See the actual experiments | [N01: one linked case](docs/satsisquorum-n01.md) · [N02-A: synthetic media privacy](docs/satsisquorum-n02-redaction.md) · [N02-B: continuity and local private envelopes](docs/satsisquorum-n02b-continuity.md) · [N02-C: modeled referral and local journal](docs/satsisquorum-n02c-handoff.md) · [Verified settlement and reward walkthrough](docs/visual-walkthrough.md) · [Historical stress tests](docs/visual-walkthrough-legacy.md) |
| Follow each milestone, fix and next gate | [Chronological evidence and milestone history](docs/history/README.md) |
| Run tests on Windows or Linux | [Guided offline runner](experiments/satsisquorum-offline-runner/README.md) · [Cross-platform verification queue](docs/verification-queue.md) |
| Help improve the research | [Contributing](CONTRIBUTING.md) · [Current frontier](docs/history/README.md#current-frontier) · [Security scope](SECURITY.md) |

## The research question

[![Three roles and three separate layers: Nostr information, Bitcoin principal and Lightning compensation.](assets/diagrams/learn-01-three-layers-n01.svg)](assets/diagrams/learn-01-three-layers-n01.svg)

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

**25 December Windows milestone:** [42/42 offline steps, A1–A3, B1–B5, Nostr local wire, and eight actual isolated Regtest runs verified](docs/windows-verification-2026-12-25.md). B2–B5 produced seven SHA-256 matches with Linux; all three Phase 5 scenarios passed, including expected stop with zero payments. All four percentage-budget cases also passed on Windows with identical reward/routing results to Linux.

Snapshot through **25 December 2026**, including the distinct 24 December Linux experiments and 25 December Windows reproduction. These are distinct experiments;
do not add counts or combine them into a single claimed end-to-end result.

| Verified layer | What the evidence supports |
|---|---|
| Actual Core escrow | Nine Rust-built confirmed Regtest settlements, 45 invalid candidates rejected and 41 valid alternatives accepted; Windows 11 Phase 3 reproduced after reconnect fix. [Phase 3](docs/rust-phase3.md) |
| Actual Lightning and linked historical cases | Distinct receiver nodes and real confirmed local payments. Four native 50m/100m principal cases with a 0.1% total jury budget and 27 eligible receivers, including two pre-agreed recovery cases. [Phase 5](docs/phase5-ladder.md) · [Percentage rewards](docs/percentage-rewards.md) |
| Private coordination and scale | 200 local participant Nostr keys; native transport with 20 and 30 actors/channels, separately 500 mature distinct Core coinbases in one controlled wallet. [Private lab](docs/satsisquorum-lab.md) · [500 allocations](docs/satsisquorum-500.md) |
| Media privacy preparation | Two still container cases and 48/48 synthetic video frames passed known opaque masks, with source unchanged. [N02-A offline test](docs/satsisquorum-n02-redaction.md) |
| Continuity and private envelope research | 45/45 local assertions: 48 decoded frames, simulated signed receipts, actual encrypted file and seven local NIP-17 envelopes. [N02-B](docs/satsisquorum-n02b-continuity.md) |
| Coordinator/evidence referral model | 41 policy assertions, local 23-record journal readback, 11 independent accounting tests. Scope only local models and file reconstruction. [N02-C](docs/satsisquorum-n02c-handoff.md) |
| Portable agreement A | Five signed event records, four synthetic roles, 17 unit tests and separate copied-bundle readback. [A evidence](docs/portable-agreement-a.md) |
| Local coordinator interruption A2 | A stopped before B imports the retained agreement, B signs an awaiting-evidence state; independent public readback. [A2 evidence](docs/portable-handoff-a2.md) |
| Scoped encrypted evidence A3 | Fresh owner-signed NIP-44 v2 grant to replacement B after interruption; signed receipt without a verdict. [A3 evidence](docs/portable-evidence-a3.md) |
| Standby market B1 | 8,000 seeded policy/economic trajectories, inclusive review credits, exact buyer/seller contributions and unused balances. [B1 evidence](docs/standby-market-b1.md) |
| Standby sensitivity B2 | 96,000 paired synthetic trajectories, 384 accounting configurations, bounded reoffer scenarios; no human participation. [B2](docs/standby-market-b2.md) |
| Dynamic standby B3 | 64,000 synthetic logical-time trajectories; explicit enrollment, pre-freeze replacements and bounded review. [B3](docs/dynamic-standby-b3.md) |
| Fair queue B5 | 244,800 paired synthetic attempts and 32 actual local subprocess overlap races. [B5](docs/fair-queue-b5.md) |
| Scheduled availability B4 | 244,800 synthetic attempts, exclusive logical reservations and capacity comparison. [B4](docs/availability-slots-b4.md) |
| Offline incentive and lifecycle research | 250 lottery cases plus different finite-balance, policy, appeal and common-outage experiments. [Comparisons](docs/satsisquorum-policy-comparison.md) · [Review gates](docs/satsisquorum-review-gates.md) |
| Latest integrated case | One 50m-sat synthetic 5/7 case linked from signed terms through confirmed Core payout to seven distinct LND reward receipts. 49,994 sats paid; direct measured cost 0.104662098% (excludes channel setup and other costs). [N01 evidence](docs/satsisquorum-n01.md) · [Historical M14](docs/satsisquorum-case-integration.md) |

**Not yet demonstrated:** an actual inconclusive or 7/10 case using the new
case-linked workflow, 500 simultaneous actual LND nodes/channels,
independent human jurors, authentic physical evidence, real economic
viability or mainnet security. Remaining Windows/Docker profiles are listed in the [current reproduction queue](docs/verification-queue.md). [Next verification gate](docs/history/README.md#current-frontier).

## Reproduce the research

Use a fresh private test directory, Rust toolchain as pinned in each crate
and Python 3.12 for the historical orchestration scripts. No real wallet,
seeds, funds or public network endpoints. Preserve original test journals.
Do not rerun an uncertain payout.

### 1. Offline first (Windows and Linux)

The common SatsIsquorum runner checks the same eight locked Rust research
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

**Verified:** common Linux and Windows 11 execution passed (42/42 steps). Linux reported 106 suite tests and 3 runner tests; Windows confirmed all step exit codes. Use a short checkout path on Windows and explicitly fetch locked dependencies before offline tests. GitHub Actions are not required. [Windows evidence and setup fixes](docs/windows-verification-2026-12-25.md).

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
commercial case. The new [N01 native case](docs/satsisquorum-n01.md) has its own Linux evidence. On Windows or Linux Docker, do not claim a profile is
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

1. Extend the verified N01 case to a safe inconclusive outcome and a typed contract/evidence workflow. [Next design](docs/satsisquorum-contract-design-next.md) · [Privacy roundtable](docs/satsisquorum-physical-evidence-privacy.md).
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
