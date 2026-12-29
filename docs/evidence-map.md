# Evidence map: what is proven, and what is not

[Home](../README.md) · [Visual overview](visual-overview.md) · [Run safely](start-here.md) · [Chronological record](history/README.md)

**Current through 29 December 2026 (draft research branch).** Evidence classes:

- **ACTUAL REGTEST** = observed operation on private upstream Core/LND, synthetic funds.
- **LOCAL WIRE / LOCAL CRYPTO** = actual local message, signature or media operations under fixtures, not a public relay or human validation.
- **OFFLINE VERIFIED** = deterministic computation or state-machine fixture, not economic behavior.
- **STATIC / DOCS** = configuration or documentation only; **PENDING** = not yet tested.

Do not add different units or sum overlapping reproduction runs into a security/coverage score. Exact scope, source revision and results live in the linked reports.

## Actual settlement and rewards

| Evidence | Verified scope | Limit |
|---|---|---|
| [Phase 3: Rust escrow](rust-phase3.md) | 9 confirmed Regtest settlements, 45 invalid candidates rejected, 41 valid alternatives accepted; Windows reproduced after reconnect fix. | Historical fixture, not N01. |
| [Independent jurors](independent-jurors.md) · [Phase 5](phase5-ladder.md) | Historical Windows/Docker: 7 standalone payments to distinct LND nodes plus 38 payments across seven Phase 5 scenarios, with zero in the invalid-proof scenario. | Eight distinct runs, not one service; 27 percentage-budget payments are included in the 38. |
| [Percentage rewards](percentage-rewards.md) · [Visual walkthrough](visual-walkthrough.md) | Four 50m/100m cases, 0.1% total jury budget, 7/7 + 10/10 + 4/7 + 6/10 settled recipient payments; two pre-agreed recoveries. Linux/Windows semantic parity. | Not a general tariff; separate network and channel setup cost. |
| [M14 signed case boundary](satsisquorum-case-integration.md) | Signed intent and terminal accounting; separate actual native transport. | Not the new integrated workflow. |
| [N01](satsisquorum-n01.md) | One native Linux 50m/5-of-7 case linked to confirmed payout and 7 distinct LND reward receipts; 49,994 paid, 6 unused. Measured direct included cost 0.104662098%. | N01 Windows/Docker runtime pending, synthetic case, excludes channel set-up, liquidity and operating costs; no real delivery. |

[Original stress cases](visual-walkthrough-legacy.md) · [Windows 25–26 December consolidated evidence](windows-verification-2026-12-25.md) · [Historical escrow report](evidence/phase4-native-aggregate.json).

## Local evidence and coordination

| Evidence | Verified scope | Limit |
|---|---|---|
| [Private coordination laboratory](satsisquorum-lab.md) | 200 synthetic participants in loopback Nostr wire fixture. | Not real accounts or public relays. |
| [N02-A media](satsisquorum-n02-redaction.md) | Known opaque masks, still-image metadata controls, 48/48 generated video frames; Windows and Linux including explicit caption scan. [Receipt](evidence/n02a-caption-compatibility-2026-12-26.json) | Not automatic redaction, real privacy assurance or generic media. |
| [N02-B continuity](satsisquorum-n02b-continuity.md) | 45/45 local assertions matched expectations (16 expected true, 29 expected false), four signed modeled receipts, seven selected local private-envelope decryptions and seven unselected rejections. [Windows receipt](evidence/n02b-windows-2026-12-26.json) | No remote recipient, live stream, physical continuity or production access control. |
| [N02-C referral](satsisquorum-n02c-handoff.md) | 41 policy assertions, local 23-record journal readback, 11 accounting tests; Windows/Linux. | Model, no actual case-linked settlement or authenticated external handoff. |

[Linux exact-published N02 reproduction](evidence/satsisquorum-n02-published-reproduction.json) · [Privacy roundtable](satsisquorum-physical-evidence-privacy.md) · [Review policy](satsisquorum-review-gates.md).

## Portable agreements and economic models

All entries are **OFFLINE VERIFIED**. Windows 11 reproduction passed on 25 December; see the [consolidated receipt](evidence/windows-2026-12-25-aggregate.json).

| Milestone | What was tested |
|---|---|
| [A1](portable-agreement-a.md) | Five signed event records, four synthetic roles, copied-bundle readback. |
| [A2](portable-handoff-a2.md) | Owned local subprocess stops, replacement coordinator verifies retained agreement; nonfinancial continuation. |
| [A3](portable-evidence-a3.md) | Fresh scoped grant for replacement coordinator, encrypted evidence and signed receipt, no verdict. |
| [B1](standby-market-b1.md) | 8,000 seeded policy/economic trajectories, credit/sponsorship and unused balances. |
| [B2](standby-market-b2.md) | 96,000 paired synthetic rows, bounded reoffers and accounting configurations. |
| [B3](dynamic-standby-b3.md) | 64,000 logical-time synthetic rows, admission, replacement and readiness. |
| [B4](availability-slots-b4.md) | 244,800 synthetic attempts, exclusive logical reservations and capacity comparison. |
| [B5](fair-queue-b5.md) | 244,800 synthetic rows and 32 actual same-host overlap races. Local registry only. |

B1–B5 sum **657,600 reported rows**; B2–B5 seven hashes match across Windows and Linux. Different profiles and paired results are not independent volunteers. [Other incentive/lifecycle models](satsisquorum-policy-comparison.md) · [Exact economic model](economics-v2.md).

## Transport and scale

| Evidence class | Result | Scope |
|---|---|---|
| **ACTUAL REGTEST** [native transport](../experiments/satsisquorum-native/README.md) | 20 and 30 actors in distinct WSL2 runs, 20/30 channels, 20/30 verified payments, 2.52/3.54 GiB owned peak RSS. [Receipt](evidence/native-wsl2-rings-2026-12-26.json) | 21 and 31 nodes including router; not 50 concurrent. |
| **ACTUAL CORE + LOCAL CRYPTO** [500 allocations](satsisquorum-500.md) | 600 blocks, 500 mature coinbases in one wallet. Windows Rust: 500 Nostr associations, 1,000 verified events, 500 tampered rejected. [Receipt](evidence/mining500-wsl2-nostr-windows-2026-12-26.json) | 20/80 modeled allocation, no on-chain split, spend ownership or 500 actual funded channels. |
| **OFFLINE VERIFIED** [500/1500 models](satsisquorum-500.md) | Separate 500-actor star and sparse peer model. | Not funded LND networks. |
| **ACTUAL LOCAL INFRASTRUCTURE** [Docker20](../experiments/satsisquorum-docker/README.md) | 21/21 node keys unchanged, 22 volumes retained, same genesis tip, zero channels, all stopped. [Receipt](evidence/docker20-continuity-windows-2026-12-26.json) | Graceful empty-state continuity only. Docker30, mining500 Docker and funded-state restart remain pending. |

## Interruption and acknowledgement research (29 December)

| Evidence class | Verified result | Limit |
|---|---|---|
| **OFFLINE LOCAL PROCESS** [B6](fair-queue-b6.md) · [B6b](fair-queue-b6b.md) · [B6c](fair-queue-b6c.md) | Four controlled writer stops, detached-copy check and seven controlled copy stops (six refused, one complete readback). | Local trusted test directories only, no takeover or automatic unlock. |
| **OFFLINE LOCAL STORAGE** [B6d](fair-queue-b6d.md) | Writer and inspector share the same 4,096-record and 8,192-byte bounds. New reservation at capacity refused; damaged state preserved. 39 tests per profile including earlier interruption tests. | No physical disk exhaustion or power loss; Windows pending. |
| **ACTUAL LOCAL OS FAILURE** [B6e](fair-queue-b6e.md) | Two per-child file-size limits, four executions, kernel EFBIG; pending bytes and lock preserved. | Not ENOSPC, power loss or Windows. |
| **ACTUAL REGTEST — NEGATIVE RESULT** [F2](payment-fault-readback-f2.md) | One 10,000-sat application request; response discarded; sender restarted; unsettled channel after bounded wait. STOP, no resend. | No independent confirmation, no receiver/Core restart, no automatic recovery. |
| **ACTUAL REGTEST — PARTIAL OBSERVATION** [F2b](payment-fault-readback-f2b.md) | Distinct 1,234-sat request, two matching history readbacks after restart (sender SUCCEEDED, receiver SETTLED); 1,001 msat fee; channel remained nonreciprocal with one pending HTLC. STOP, no resend. | Matching endpoint history is not fully settled transport; no diagnosis of protocol defect or loss. |
| **ACTUAL REGTEST — PLANNED MAINTENANCE PASS** [F2c](payment-fault-readback-f2c.md) | Distinct 3,210-sat request, 1,003-msat fee; stable pre/post-readback on sender, receiver, router and Core restarts. Two unspent funding outputs, zero pending/unsettled and exact reciprocal balances. | One drained local case, no surprise interruption or atomic principal settlement. |
| **ACTUAL REGTEST — QUIESCENT PROCESS CRASH PASS** [F2d](payment-fault-readback-f2d.md) | Distinct 4,321-sat request, 1,004-msat fee; owned sender abruptly terminated after drain and restarted on same data. Matching complete state, two confirmed unspent outputs and no extra send. | Not a spontaneous in-flight crash, host/power loss, backup restore or production proof. |
| **OFFLINE REPORT VALIDATION** [F2b strict schema](native-f2b-saved-report-schema.md) | 21 invented-fixture tests and original saved STOP readback, no live RPC. | Shape/consistency, not authenticity. |
| **OFFLINE CASE BINDING** [N02-D](satsisquorum-n02d-referral-gate.md) | 240 signed fixture executions: 20 seller, 20 buyer, 200 referral; incomplete snapshots stop and no native referral payout authority. | Complete-panel synthetic schema, no actual chain or payment. |
| **OFFLINE MODEL** [F1](payment-observation-f1.md) · [F1b](payment-observation-f1b.md) · [F1c](payment-observation-f1c.md) | 22 tests per profile, 8,000 sequences, 128 omission masks; bounded replay of a complete recorded synthetic log. | Complete plan supplied by caller, no authenticated/persistent journal or actual payment. |

[Interruption decision tree and remaining risks](interruption-roundtable-2026-12-29.md) · [Recovery-only runner: Linux entrypoint and controlled interruption receipt](evidence/recovery-offline-runner-linux-2026-12-29.json) · [F1c integrated rerun](evidence/recovery-offline-runner-f1c-linux-2026-12-29.json).

## Next gates and archive

[B6 and N01–N06 current frontier](history/README.md#current-frontier) · [Verification queue](verification-queue.md) · [Raw sanitized JSON index](evidence/) · [Dated presentation archive](presentation/README.md) · [Historical 24 December research snapshot](research-status-2026-12-24.md).

No real funds, honest independent human jurors, authentic physical evidence, market adoption, privacy guarantees or production readiness are established by these experiments.
