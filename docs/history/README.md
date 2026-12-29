# SatsIsfactory research history

**Start here for chronological progress.** [25 December Windows reproduction](../windows-verification-2026-12-25.md). Research verification through 29 December 2026; see [26 December cross-platform follow-up](2026-12-26.md) and the exact linked evidence below. Earlier experiments retain their original scope.
All monetary amounts are synthetic Regtest sats or offline modeled sats.
No real funds, live commercial disputes, public account automation or
production readiness. This index does not replace the original reports.

## Evidence classes

- **ACTUAL REGTEST:** upstream Core or LND observed a real operation on a private test chain.
- **OFFLINE VERIFIED:** reproducible math, state-machine or signature fixture, with no network transfer.
- **LOCAL WIRE:** authenticated messaging over a private loopback fixture; not a public Nostr network.
- **STATIC / DOCS:** configuration analysis or explanation only; no new runtime proof.
- **BLOCKED / PENDING:** an actual test was not performed, failed a prerequisite or awaits reproduction.

Test counts overlap between milestones or are different units. Never add
checks, simulated scenarios, signed assertions, coinbases and network payments
into a single security or coverage score.

## Chronological index

IDs follow merged pull request numbers where available, with M00 marking the
initial research release. Dates and times in UTC; follow links to the original
evidence and the exact code revision.

| Milestone | UTC | Main change | Evidence |
|---|---|---|---|
| [M00](2026-12-23.md#m00--research-alpha) | Dec 23 17:36 | MIT alpha, exact economics, original Python laboratory | Offline + historical actual Windows Regtest |
| [M01](2026-12-23.md#m01--rust-policy-core) | Dec 23 18:28 | Rust policy parity | Offline |
| [M02](2026-12-23.md#m02--signed-jury-transcripts) | Dec 23 19:45 | Signed synthetic jury verification | Offline, Linux and Windows |
| [M03](2026-12-23.md#m03--rust-built-settlement) | Dec 23 20:04 | Actual Rust escrow and LN reference | Actual native Regtest |
| [M04](2026-12-23.md#m04--windows-resume-repair) | Dec 23 20:24 | Reconnect funded channels after restart | Actual Windows Regtest after repair |
| [M05](2026-12-24.md#m05--independent-beneficiaries) | Dec 24 06:26 | Separate recipients, replay guard and dual-key binding | Actual native Regtest + offline |
| [M06](2026-12-24.md#m06--linked-escrow-and-rewards) | Dec 24 07:19 | Escrow linked to verified juror recipients, recovery and invalid-proof stop | Actual native Regtest |
| [M07](2026-12-24.md#m07--english-documentation) | Dec 24 07:23 | English docs/prompts | Docs |
| [M08](2026-12-24.md#m08--visual-money-flows) | Dec 24 07:31 | Participants, escrow and LN diagrams | Docs, historical evidence |
| [M09](2026-12-24.md#m09--percentage-based-rewards) | Dec 24 07:48 | 0.1% total rewards, 50m/100m | Four actual native Regtest cases |
| [M10](2026-12-24.md#m10--large-principal-visual-walkthrough) | Dec 24 07:54 | Replace stress amounts in main visual guide | Docs, historical evidence |
| [M11](2026-12-24.md#m11--private-satsisquorum-lab) | Dec 24 08:40 | Nostr local, 20/30 real LN actors, 500 coinbases, 250 jury cases | Actual Regtest + local wire + offline |
| [M12](2026-12-24.md#m12--fairness-and-finite-balances) | Dec 24 08:49 | Refund/penalty contrasts, finite balances, explicit commitment | Offline; 500-node run blocked |
| [M13](2026-12-24.md#m13--review-and-appeal-gates) | Dec 24 08:56 | Signed review and ballot, grace/appeal bug fix, outages | Offline |
| [M14](2026-12-24.md#m14--signed-case-and-accounting-boundary) | Dec 24 09:05 | Signed case intent, terminal closure guard, matching report arithmetic, fresh transport | Offline + separate actual Regtest |
| [M15](2026-12-24.md#m15--chronological-research-index) | Dec 24 09:11 | Evidence index and verification queue | Docs |
| [M16](2026-12-24.md#m16--portfolio-presentation-and-readme) | Dec 24 09:26 | Clickable 14-slide presentation, README navigation | Docs, validated presentation artifacts |
| [M17](2026-12-24.md#m17--common-offline-runner) | Dec 24 09:29 (validation) | Guided prerequisites, one Windows/Linux offline entry point | Linux offline verified; Windows pending |
| [M18](2026-12-24.md#m18--visual-learning-round-1) | Dec 24 09:37 (validation) | Seven contextual learning diagrams | Documentation only |
| [M19](2026-12-24.md#m19--visual-maintenance-policy) | Dec 24 | Diagram maintenance discipline | Documentation only |
| [M20](2026-12-24.md#m20--expert-roundtable) | Dec 24 | Next-gate review and launcher checks | Read-only and offline preflight |
| [M21 / N01](2026-12-24.md#m21--n01-linked-native-case) | Dec 24 | One signed 5/7 case through Core and seven LND recipients | Actual local Regtest + offline readback |
| [M22 / N02-A](2026-12-24.md#m22--offline-media-redaction) | Dec 24 | Known fictional image and moving video identifier redaction | Offline actual local tool run |
| [M23 / N02-B](2026-12-24.md#m23--evidence-continuity-private-envelope-fixtures) | Dec 24 | Decoded continuity, signed assertions, encrypted file and private envelopes | Offline local tests + recorded readback |
| [M24](2026-12-24.md#m24--published-reproduction-and-presentation-refresh) | Dec 24 | Exact main reproduction of N02-A/B; 17-slide overview | Offline Linux repeat + docs |
| [M25 / N02-C](2026-12-24.md#m25--inconclusive-evidence-and-coordinator-recovery-model) | Dec 24 | Synthetic policy, local journal readback, distinct accounting | Verified offline Linux |
| [M26](2026-12-24.md#m26--payment-architectures-and-adoption-decisions) | Dec 24 | Public-source payment/commerce architecture comparison | Research and design only |
| [A / M27](2026-12-24.md#a--portable-signed-agreement-fixture) | Dec 24 | Fixed synthetic listing, bilateral terms and coordinator signed bundle | Offline Linux with separate readback |
| [A2 / M28](2026-12-24.md#a2--local-coordinator-interruption) | Dec 24 | Actual owned subprocess interruption and signed non-financial continuation | Offline Linux with separate readback |
| [A3 / M29](2026-12-24.md#a3--scoped-encrypted-evidence) | Dec 24 | Fresh owner grant, ciphertext to B, signed scope-bound receipt | Offline Linux with separate public readback |
| [B1 / M30](2026-12-24.md#b1--standby-market-and-negotiated-sponsorship) | Dec 24 | Seeded reviewer selection, inclusive credit and exact payer splits | Offline Linux with 8,000 case readback |
| [M31](2026-12-24.md#m31--research-formalization-and-b1-presentation) | Dec 24 | Consolidated assumptions, visual findings and next gates | Documentation and validated presentation only |
| [B2 / M32](2026-12-24.md#b2--standby-sensitivity-and-bounded-reoffers) | Dec 24 | 96,000 synthetic case records, multiple reward profiles and reoffers | Offline Linux repeat and readback PASS |
| [B3 / M33](2026-12-24.md#b3--dynamic-standby-enrollment-and-causal-freeze) | Dec 24 | 64,000 logical-time synthetic case records | Offline Linux repeat and readback PASS |
| [B4 / M34](2026-12-24.md#b4--availability-slots-and-competing-cases) | Dec 24 | 244,800 synthetic attempts, overlap prevention and capacity | Offline Linux repeat and readback PASS |
| [B5 / M35](2026-12-24.md#b5--fair-queue-and-local-persistence) | Dec 24 | 244,800 rows, FIFO rebooking and same-host registry | Offline Linux repeat and local subprocess tests PASS |
| [Windows reproduction](2026-12-25.md#windows-cross-platform-evidence) | Dec 25 | Offline, A/B series, local wire, independent jurors and Phase 5 | Windows 11 and eight Docker Regtest cases PASS; remaining gates listed separately |
| [M40–M44](2026-12-26.md) | Dec 26 | N02-A/B, native WSL2 20/30, mining500/500 Nostr associations, Docker20 empty continuity | Local media/crypto, actual isolated Regtest, offline and empty infrastructure |
| [B6](../fair-queue-b6.md) | Dec 29 | Read-only interruption evidence for actual local B5 writer | Linux offline PASS; Windows and explicit reconciliation pending |
| [B6b](../fair-queue-b6b.md) | Dec 29 | Detached local copy after observed interruption, separate test process | Linux offline PASS; no authenticated handoff or payment authority |
| [B6c](../fair-queue-b6c.md) | Dec 29 | Seven actual controlled copy-process interruptions and stale evidence guards | Linux offline PASS; no authenticated authority |
| [F1](../payment-observation-f1.md) | Dec 29 | Abstract uncertain sender/receiver acknowledgement and exact budget accounting | Linux offline PASS; no actual transport |
| [B6d](../fair-queue-b6d.md) | Dec 29 | Consistent bounded journal writer and inspector; capacity and damaged storage regressions | Linux offline PASS; Windows pending |
| [B6e](../fair-queue-b6e.md) | Dec 29 | Actual Linux per-child file-size failure, EFBIG, state preserved | Linux PASS; no ENOSPC or power loss |
| [F1b](../payment-observation-f1b.md) | Dec 29 | Immutable complete synthetic plan; delayed/omitted/conflicting readbacks, exhaustive bounded sequences | Linux offline PASS; no actual transport |
| [N02-D](../satsisquorum-n02d-referral-gate.md) | Dec 29 | Complete signed synthetic panel and referral boundary; incomplete snapshots stop | Offline Linux PASS; native referral settlement pending |
| [F2](../payment-fault-readback-f2.md) | Dec 29 | One planned native Regtest payment, lost app acknowledgement and sender restart | STOP_NO_RETRY; no dual readback, later restarts not attempted |
| [F1c](../payment-observation-f1c.md) | Dec 29 | Bounded ordered replay of complete synthetic observation history | Linux offline PASS; no persistence or authenticated authority |
| [F2b](../payment-fault-readback-f2b.md) | Dec 29 | Separate native Regtest payment; matching endpoint history after sender restart, transport pending | STOP_F2B_NO_RETRY; no second payment request |
| [F2c](../payment-fault-readback-f2c.md) | Dec 29 | Native Regtest planned drain before four daemon restarts | PASS, matching endpoint/transport/funding; one case |
| [F2b strict readback](../native-f2b-saved-report-schema.md) | Dec 29 | Saved-report schema and exact types, original STOP preserved | Offline Linux PASS; no authenticity claim |
| [F2d](../payment-fault-readback-f2d.md) | Dec 29 | Native Regtest abrupt owned sender process exit after verified drain | PASS, matching complete state; no in-flight or power-loss claim |

## Current frontier

[Expert roundtable and prioritized next verification gates (24 December)](../satsisfactory-roundtable-2026-12-24.md).

**N01 passed once in the isolated native Linux laboratory.** B6/B6b/B6c local interruption and detached-copy readiness evidence now pass on Linux. B6d aligns the writer and reader capacity; F1/F1b/F1c add synthetic acknowledgement uncertainty, complete-plan accounting and bounded replay checks. F2 and F2b stopped on pending channel state, while F2c planned drain and F2d deliberate quiescent process exit passed distinct native Regtest cases. The next distinct checkpoints are pending/in-flight observation, authenticated durable continuation and case-linked inconclusive referral/recovery, not more nominal transfers. [N01 actual evidence](../satsisquorum-n01.md) ·
[Contract design](../satsisquorum-contract-design-next.md) · [Privacy roundtable](../satsisquorum-physical-evidence-privacy.md).

| Next checkpoint | Required evidence | Status |
|---|---|---|
| N01: integrated 5/7 case | Latest signed case, closed review, exact confirmed Core payout and independent LND receipts with case binding; one-attempt journal | PASS: one fixed synthetic Linux case only |
| N02: no-quorum / inconclusive | Pre-agreed referral or recovery, no unsupported principal disposition; earned review compensation and appeal separately reconciled; mock receipts and privacy boundaries | N02-A/B/C passed local synthetic Linux and Windows; authenticated external evidence and case-linked inconclusive settlement pending |
| A: portable signed agreement | Fixed synthetic terms and exporter/importer signatures, independent copied-bundle verification | PASS local fixture; independently provisioned trust and transport pending |
| A2: local coordinator interruption | Retained signed export, A stopped, B independently verifies and signs next nonfinancial state | PASS same-host subprocesses; separate operators and authenticated remote transport pending |
| A3: scoped encrypted evidence | Fresh B-specific grant following A interruption, exact unchanged contract and signed receipt | PASS small synthetic NIP-44 fixture; actual private remote transport and independent operators pending |
| B1: standby market | Synthetic availability, activation, substitutions and sponsor accounting | PASS offline; slider quote-only, actual volunteer demand unverified |
| B2: standby sensitivity | Paired thresholds, quote cap, exact payer splits and reoffers | PASS synthetic Linux and Windows; human and Regtest gates pending |
| B3: causal enrollment | Real event order inside synthetic clock, variable admission/response windows | PASS offline; roster readiness bottleneck and human behavior unproven |
| B4: scheduled availability | Pre-confirmation, exclusive logical time reservations, competing cases | PASS offline; fair queue tested separately in B5; distributed state unverified |
| B5: fair queue and local persistence | Bounded FIFO, cancellation, actual local subprocess overlap and restart readback | PASS Linux and Windows, shared local registry only; independent operators pending |
| B6: interrupted local reservation | Observe owned process interruption and durable reconciliation; fail closed on ambiguous state, never infer payout authority | PASS: Linux read-only observation and controlled interruptions; Windows, explicit mutation and distributed recovery pending |
| N03: integrated 7/10, independent substitutes | Same invariants with larger panel, standby eligibility and exact fees; no duplicate claims | Pending |
| N04: Windows/Docker reproducibility | Follow the [chronological queue](../verification-queue.md); preserve original reports and avoid repeating uncertain payments | PARTIAL PASS: [25 December evidence](../windows-verification-2026-12-25.md); N01 native adapter, archived W4 checks, Docker30/mining500 runtime and funded continuity pending; N02-A/B, WSL2 20/30, mining500 and Docker20 empty continuity passed |
| N05: resource scaling | 20/30 WSL2 separate rings verified; 50 actual concurrent and 500 simultaneous usable channels still independent [LDK research goal](../satsisquorum-ldk-scale-plan.md) | PARTIAL PASS: no Docker30 until a global memory guard; 500-channel target untested |
| N06: human/economic validity | Consented accessibility/review study, calibrated behavior, fair appeal, privacy and independent audit | Unverified research |

## Append-only practice

For each new milestone add a dated entry with its stable ID, merged PR/commit,
hypothesis, what changed, test environment, exact outcome (including expected
stops), interpretation, limits, and next gate. Link the original aggregate
and reproduction directions. When a later test fixes an earlier defect,
cross-link both, do not erase the failed attempt. Do not copy real data or
private state to this history. A changed doc or source is not a new verification
unless it was actually exercised.

See the [milestone entry template](template.md).
