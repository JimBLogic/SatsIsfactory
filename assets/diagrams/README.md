# Diagram provenance and interpretation

These are self-contained vector diagrams of the actual lab, not AI-generated
screenshots, product mockups or proof of mainnet readiness. They are summaries
of repeatable code and named test evidence; the underlying evidence/limitations
remain authoritative if a graphic ever differs.

## Maintenance at every verified breakthrough

Treat each visual as an explanation of a specific claim, not decoration.
Review the current-state figures when source evidence, policy, amounts, test
scope, or verification status changes. Update in the same milestone PR;
for unrelated changes, record why figures remain valid. Keep uncertainty
visible and the original evidence authoritative. Historical graphics retain
their original scope; label superseded views and link to their replacements.

For affected visuals:

1. Identify its audience question, source report, milestone/commit, and exact
   factual change. Prefer an existing diagram over a redundant new figure.
2. Reconcile all displayed values and statuses against evidence; use units
   and scope labels (actual Regtest, local wire, offline, design, pending).
3. Render the SVG, inspect readability at normal and small sizes, keep an
   accessible text alternative and a zoom link, and check relative references.
4. Review the surrounding prose, navigation and presentation when relevant.
   Record the outcome in the [milestone entry](../../docs/history/template.md).

| Graphic | Evidence and implementation |
|---|---|
| `satsisquorum-n01-linked.svg`, `learn-01-three-layers-n01.svg` | [N01 actual synthetic result](../../docs/satsisquorum-n01.md), [aggregate](../../docs/evidence/satsisquorum-n01-native-aggregate.json). One local case, no real-world privacy or human review. |
| `learn-06-runner-n01.svg` | [N01 common offline evidence](../../docs/evidence/satsisquorum-common-offline-n01-linux.json). Supersedes the seven-suite overview, not the historical results. |
| `learn-n02-evidence-flow.svg` | [Privacy roundtable](../../docs/satsisquorum-physical-evidence-privacy.md). Proposed evidence access design only, no real media or KYC processing. |
| `learn-01-three-layers.svg` | [Research question](../../README.md#the-research-question), [historical actual walkthrough](../../docs/visual-walkthrough.md), [M14 limits](../../docs/satsisquorum-case-integration.md). Conceptual roles; not a new experiment. |
| `learn-02-evidence-privacy.svg` | [Proposed privacy and evidence design](../../docs/satsisquorum-lab.md#privacy-and-evidence-quality). No physical evidence verified. |
| `learn-03-scale-evidence.svg` | [500 allocations](../../docs/satsisquorum-500.md), [lab evidence](../../docs/evidence/satsisquorum-lab-aggregate.json), [blocked resource preflight](../../docs/evidence/satsisquorum-500-preflight.json). Counts belong to separate experiments. |
| `learn-04-finite-balances.svg` | [Finite ledger report](../../docs/evidence/satsisquorum-finite-ledger.json), [fixed trace analysis](../../docs/satsisquorum-policy-comparison.md#b-individual-finite-balances). Neutral hold, 1,000 sats per actor, four penalty rates. |
| `learn-05-case-boundary.svg` | [M14 signed case](../../docs/evidence/satsisquorum-settlement-intent.json), [finite book](../../docs/evidence/satsisquorum-settlement-boundary.json), [separate native transport](../../docs/evidence/satsisquorum-native2-aggregate.json). No linked new payout. |
| `learn-06-test-path.svg` | [Common runner guide](../../experiments/satsisquorum-offline-runner/README.md), [Linux evidence](../../docs/evidence/satsisquorum-common-offline-linux.json). Windows later passed 42/42: [25 December evidence](../../docs/windows-verification-2026-12-25.md). |
| `learn-07-quorum.svg` | [Signed review receipt evidence](../../docs/evidence/satsisquorum-review-receipt.json), specifically cases A1, B1, D and E. No actual payments or independent human review. |
| `satsisquorum-coordination.svg`, `satsisquorum-mined-economy.svg` | [Private coordination experiments](../../docs/satsisquorum-lab.md), [500 participant economy](../../docs/satsisquorum-500.md), [sanitized aggregate](../../docs/evidence/satsisquorum-lab-aggregate.json). Actual local wire/receipt and Core mining results are deliberately distinguished from modeled jury, budget and channel accounting. No public social engagement or mainnet. |
| `budget-50m-seller-win.svg`, `budget-1btc-seller-win.svg`, `budget-50m-no-quorum.svg`, `budget-1btc-no-quorum.svg` | [Current visual walkthrough](../../docs/visual-walkthrough.md), [actual percentage-budget aggregate](../../docs/evidence/percentage-rewards-native-aggregate.json). The participant labels are illustrative, grouped by vote/participation. Direct cost combines recorded funding, payout, routing and rewards, excluding channel setup and other economic costs. |
| `percentage-rewards.svg` | [Actual percentage-budget results](../../docs/percentage-rewards.md), [sanitized aggregate](../../docs/evidence/percentage-rewards-native-aggregate.json). Each bar represents selected juror seats in the reward pool, not the principal. |
| `experiment-1.svg`, `experiment-2.svg`, `experiment-3.svg` | [Historical stress-test walkthrough](../../docs/visual-walkthrough-legacy.md), [Phase 5 aggregate, scenarios 1–3](../../docs/evidence/phase5-native-aggregate.json), [`jury_v2.py`](../../scripts/jury_v2.py), [`phase5.py`](../../scripts/phase5.py). Juror labels are illustrative, grouped by vote or participation rather than actual node keys. |
| `experiment-transport.svg` | [Phase 4 aggregate](../../docs/evidence/phase4-native-aggregate.json), [independent-juror experiment](../../docs/independent-jurors.md), [`independent_jurors.py`](../../scripts/independent_jurors.py). |
| `architecture.svg` | [Phase 5 ladder](../../docs/phase5-ladder.md), [Phase 5 aggregate](../../docs/evidence/phase5-native-aggregate.json), [`phase5.py`](../../scripts/phase5.py), [`escrow_v2.py`](../../scripts/escrow_v2.py), [`beneficiary_proofs.rs`](../../rust-core/src/beneficiary_proofs.rs) |
| `phase4-transport.svg` | [Independent-juror experiment](../../docs/independent-jurors.md), [Phase 4 aggregate](../../docs/evidence/phase4-native-aggregate.json), [PR 5 second exact-checkout reproduction](https://github.com/JimBLogic/SatsIsfactory/pull/5), [`independent_jurors.py`](../../scripts/independent_jurors.py) |
| `phase5-ladder.svg` | [Actual 3-level aggregate](../../docs/evidence/phase5-native-aggregate.json), [detailed tests and limits](../../docs/phase5-ladder.md) |
| `payment-gate.svg` | [Phase 5 aggregate, level 3](../../docs/evidence/phase5-native-aggregate.json), [`phase5.py`](../../scripts/phase5.py), [durable reward guard](../../docs/reward-replay-guard.md) |

Protocol terminology is grounded in the upstream [BIP141 (P2WSH)](https://github.com/bitcoin/bips/blob/master/bip-0141.mediawiki),
[BIP68 (relative lock-time)](https://github.com/bitcoin/bips/blob/master/bip-0068.mediawiki),
[BIP112 (CHECKSEQUENCEVERIFY)](https://github.com/bitcoin/bips/blob/master/bip-0112.mediawiki),
[NIP-01 event encoding and signature](https://github.com/nostr-protocol/nips/blob/master/01.md),
[pinned LND v0.21.8-beta SignMessage implementation](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/rpcserver.go),
and [LND receiving-payment documentation](https://docs.lightning.engineering/lightning-network-tools/lnd/receiving).
Those upstream specifications describe protocol mechanisms; they do not prove
that SatsIsfactory implements a production-safe commercial protocol. The
actual test evidence is isolated local Regtest or separate local fixtures. Windows/Docker Phase 3, independent jurors, Phase 5 and all four percentage-budget cases passed; [25 December evidence](../../docs/windows-verification-2026-12-25.md). N01 linked-case Windows/Docker adapter is still pending. On 26 December WSL2 20/30, mining500, native Windows Nostr association and empty Docker20 continuity also passed. All nodes and
selected jurors are synthetic and controlled by one lab operator. Do not infer
independent humans, real-market incentives, atomic transfer across layers or
mainnet readiness from any of the diagrams.

The three PNGs in [n02-synthetic-preview](n02-synthetic-preview/) contain only planted fictional media, extracted from frame 20 of [N02-A actual local offline test](../../docs/satsisquorum-n02-redaction.md). Metadata-free explanatory copies, not the original hashed media.

`satsisquorum-n02b-continuity.svg`: [actual local synthetic continuity/envelope test](../../docs/satsisquorum-n02b-continuity.md), [recorded result](../../docs/evidence/satsisquorum-n02b-continuity-linux.json). No actual stream or independent witness.

`satsisquorum-n02c-handoff.svg`: [actual local synthetic policy, journal and separate ledger model](../../docs/satsisquorum-n02c-handoff.md), [recorded result](../../docs/evidence/satsisquorum-n02c-linux.json). No authenticated or distributed recovery.

`payment-architecture-decision.svg`: [24 December primary-source decision comparison](../../docs/bitcoin-payment-architecture-comparison.md); conceptual choices, not a benchmark, live feature or verification.

## 26 December visual overview

The four `overview-*-2026-12-26.svg` files are compact mobile-readable educational supplements, not new runtime evidence. See [visual guide](../../docs/visual-overview.md) and [evidence map](../../docs/evidence-map.md). Sources: [N01](../../docs/satsisquorum-n01.md), [N02-A](../../docs/evidence/n02a-caption-compatibility-2026-12-26.json), [N02-B](../../docs/evidence/n02b-windows-2026-12-26.json), [WSL2 rings](../../docs/evidence/native-wsl2-rings-2026-12-26.json), [mining and Nostr](../../docs/evidence/mining500-wsl2-nostr-windows-2026-12-26.json), and [Docker20](../../docs/evidence/docker20-continuity-windows-2026-12-26.json). No proof is inferred from graphic design.


## 29 December restart overview

`overview-regtest-restart-2026-12-29.svg` is a mobile-readable visual summary
of four distinct actual isolated Regtest fault experiments. Sources:
[F2](../../docs/payment-fault-readback-f2.md),
[F2b](../../docs/payment-fault-readback-f2b.md),
[F2c](../../docs/payment-fault-readback-f2c.md),
[F2d](../../docs/payment-fault-readback-f2d.md).
The two stopped results remain stopped; the two passes only demonstrate
same-data restart after a verified drain. The 1,235-sat unsettled channel
state is not a second payment or an amount lost. All requests and funds
are synthetic. This graphic adds no new execution or security proof.
