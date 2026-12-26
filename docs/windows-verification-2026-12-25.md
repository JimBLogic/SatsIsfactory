# Windows 11 reproduction — 25 December 2026

**PASS for the recorded offline and eight isolated Docker Regtest experiments.**
Tested source revision: [`7fc7646`](https://github.com/JimBLogic/SatsIsfactory/commit/7fc7646d6bee29088ac1eb1b8e7b29ee61b7c3d9).
Windows x86_64, Rust 1.100.1, MSVC toolchain, Docker Desktop; Bitcoin Core 32.1 and LND 0.21.8-beta. The user ran the commands on a physical Windows PC and supplied console output and reports. The project reviewed the supplied JSON, compared hashes with the original Linux receipts, and recomputed channel and payment totals. This is recorded local reproduction, not independent remote attestation. Raw workstation paths, logs and synthetic key material are not published.

[Machine-readable sanitized evidence](evidence/windows-2026-12-25-aggregate.json) · [Verification queue](verification-queue.md) · [Prior research history](history/README.md).

## 1. Offline and local-wire verification

| Experiment | Windows result | What it establishes |
|---|---|---|
| Common offline runner | 42/42 steps PASS | Eight locked Rust suites, signed fixtures and independent accounting crosscheck |
| A1/A2/A3 | 18 unit + 2 integration tests per profile; fmt/Clippy PASS; three public readbacks verified | Portable agreement, separate local coordinator processes and scoped encrypted fictional evidence, without spend authority |
| B1 | 8,000 rows, 16 tests per profile, seeded internal readback PASS | Standby and review compensation model |
| B2 | 96,000 rows, 15 tests per profile, both SHA-256 equal to Linux | Exact sensitivity, reoffers, sponsor splits |
| B3 | 64,000 rows, 15 tests per profile, both SHA-256 equal to Linux | Causal enrollment and availability |
| B4 | 244,800 rows, 16 tests per profile, both SHA-256 equal to Linux | Slot capacity and synthetic reservation checks |
| B5 | 244,800 rows, 15 tests per profile, CSV SHA-256 equal to Linux; 32 overlap races with exactly one commit in each | Bounded FIFO and persistent local shared registry |
| N02-C | 41 policy assertions, 2 unit tests, 23-record journal readback, 11 accounting tests | Separate referral, modeled liabilities and non-spend boundaries |
| Nostr local wire | 3 tests PASS, local roundtrip PASS | 200 synthetic participants + 1 fixture bot; 201 metadata, 198 availability records, 35 private messages / 70 envelopes, 17 invitations and acknowledgments |
| Rust core parity | 1,623 labeled PASS, 0 FAIL | Historical reference comparison, not live settlement |
| Combined beneficiary proof | 2 Nostr and 2 LND-format signatures | Proposed 20,000 synthetic sats; not a payment |

**657,600** B1–B5 synthetic rows reproduced. B2–B5 **all seven file hashes** match the recorded Linux results byte-for-byte, and B1's internal seeded readback verified all 8,000 cases. Test counts and simulation records are different units. B5's 32 actual local Windows process races are separate; 29 losers returned Conflict and 3 Busy. No claim of global coordination or independent humans.

![B5 availability and bounded queue](../assets/diagrams/fair-queue-b5.svg)

## 2. Actual isolated Windows / Docker Regtest

![Distinct Lightning recipient topology](../assets/diagrams/phase4-transport.svg)

The standalone network ran one Core and nine LND containers, eight distinct confirmed funding outpoints, 550,000 sats total channel capacity. All recipients had distinct node keys and settled payment hashes. The later Phase 5 cases used separate networks, and each validated a signed jury-linked Bitcoin payout or an expected payment stop.

| Experiment | Bitcoin result | Actual Lightning attempts / settled | Receiver gains (test sats) | Routing (msat) | Payer balance decrease (test sats) |
|---|---|---:|---:|---:|---:|
| Independent jurors | Eight channels funded | 7 / 7 | 70,000 | 7,070 | 70,008 |
| Phase 5 seller-win | Payout confirmed; 5/7 policy, seller verdict | 7 / 7 | 70,000 | 7,070 | 70,008 |
| Phase 5 no-quorum | No verdict; pre-agreed recovery confirmed after six blocks; early recovery refused | 4 / 4 | 40,000 | 4,040 | 40,005 |
| Phase 5 invalid-proof | Confirmed escrow preserved; beneficiary proof rejected | 0 / 0 | 0 | 0 | 0 |

All successful receivers gained exactly 10,000 sats, and the three absent jurors in no-quorum gained zero. The seller/no-quorum cases each rejected 12 invalid proof variants, 3 incorrect invoices and a duplicate payout claim before payment; both had five forbidden Core spend candidates rejected. The invalid-proof case left all seven invoices OPEN, shared payout claim absent, and channel balances unchanged. The standalone status confirmed 7 attempts, 7 payments, retry forbidden and reserved marker. All four separate Docker projects were stopped without deleting volumes.

This reproduces the numerical Linux proof for the standalone and Phase 5 experiments. The test fee amounts are deliberately **stress-test values**, not recommended commercial tariffs. The payout and rewards are distinct layers: a rejected proof after confirmation can leave honest reviewers unpaid. That is a real liveness boundary, not a solved atomic settlement protocol.

## 3. Reproduction fixes discovered

Two initial Windows stops were correctly isolated before the common suite ran:

1. Nested extracted ZIP paths caused MSVC LNK1104 (the failing path was 273 characters). Use a short checkout such as `%USERPROFILE%\\sats`, or clone Git into a short folder, retaining old results. [Microsoft linker documentation](https://learn.microsoft.com/en-us/cpp/error-messages/tool-errors/linker-tools-error-lnk1104).
2. The offline cache was missing `futures-executor`. Explicitly fetch the pinned packages with `cargo fetch --locked` as documented in the [runner setup](../experiments/satsisquorum-offline-runner/README.md), then retry the offline gate. No dependency upgrades, policy bypass or Docker operation needed.

Fresh output directories are required for A-series fixtures. A duplicate-generation attempt refused overwrite; the existing A1/A2/A3 records subsequently verified read-only. Keep raw reports and payment journals intact.

## 4. Percentage-budget Windows reproduction (completed later the same day)

![Four percentage scenarios, paid and unspent budget](../assets/diagrams/percentage-rewards.svg)

Each scenario used its own isolated Core/LND Docker network and immutable attempt journal. The 50m cases used seven recipients (5/7); the 1 BTC cases used ten (7/10). All four reports were read back, distinct hashes and recipient key bindings checked, and balances recomputed.

| Scenario | Paid seats | Paid (test sats) | Unspent (test sats) | Routing (msat) | Payer decrease (test sats) |
|---|---:|---:|---:|---:|---:|
| 50m seller-win | 7/7 | 49,994 | 6 | 7,049 | 50,002 |
| 1 BTC seller-win | 10/10 | 100,000 | 0 | 10,100 | 100,011 |
| 50m no-quorum | 4/7 | 28,568 | 21,432 | 4,028 | 28,573 |
| 1 BTC no-quorum | 6/10 | 60,000 | 40,000 | 6,060 | 60,007 |

**4/4 PASS**, 27 distinct settled payment hashes across these four fresh networks, 238,562 test sats paid and 27,237 msat total routing. Seven absent seats received zero. Both no-quorum cases reported early recovery rejection and confirmed recovery after the agreed six-block delay. Each scenario rejected five unauthorized Core spend candidates, twelve invalid beneficiary proof variants, three invoice mismatches and a duplicate claim before the valid payments. Twenty numeric/status fields per scenario match the [Linux aggregate](evidence/percentage-rewards-native-aggregate.json), including reward, unused budget, fees, payer decrease and confirmation counts. The Windows reports do not separately establish measured funding fee or the read-only virtual-size gate from Linux; the Linux fee-rate table is not presented as a fresh Windows measurement.

All figures are on private Regtest or a comparison of those reports, not real balances, a market tariff, or proof of human independence. See [percentage policy and limits](percentage-rewards.md). Preserve all four reports; do not repeat any of the payments.

### Final read-only status check (26 December, local time)

| Scenario | Saved status | Attempts | Confirmed |
|---|---|---:|---:|
| seller-win | `PASS_REGTEST_LINKED_5_OF_7` | 7 | 7 |
| no-quorum | `PASS_REGTEST_LINKED_NO_QUORUM` | 4 | 4 |
| invalid-proof | `PASS_STOPPED_INVALID_PROOF` | 0 | 0 |
| 50m-seller-win | `PASS_REGTEST_BUDGET_LINKED` | 7 | 7 |
| 1btc-seller-win | `PASS_REGTEST_BUDGET_LINKED` | 10 | 10 |
| 50m-no-quorum | `PASS_REGTEST_BUDGET_NO_QUORUM` | 4 | 4 |
| 1btc-no-quorum | `PASS_REGTEST_BUDGET_NO_QUORUM` | 6 | 6 |

All seven saved reports returned `retry_forbidden: true`, `shared_attempt_reserved: true`, and `source: READ_ONLY_SAVED_REPORT_NOT_LIVE_VERIFICATION`. The latter marker is an attempt reservation, not evidence that the invalid-proof scenario claimed or paid a reward. In total: 38 attempted and 38 confirmed test payments, zero in the invalid-proof case. The final 13-container project was stopped successfully; all seven Phase 5/budget projects have recorded shutdowns with volumes preserved. This closes W5-06, not the remaining independent milestones. No payments were repeated and no live verification is implied by the saved status output.

## 5. Verified follow-ups — 26 December

[Current evidence map](evidence-map.md).

- N02-A/B: 48/48 media frames and 45/45 continuity assertions with signed readback. [N02-A receipt](evidence/n02a-caption-compatibility-2026-12-26.json) · [N02-B receipt](evidence/n02b-windows-2026-12-26.json).
- Native WSL2 20/30: 50 payments across two separate networks. [Receipt](evidence/native-wsl2-rings-2026-12-26.json).
- Mining500 WSL2 and Windows Rust association: 500 coinbases, 1,000 signed events, 500 tampered allocations rejected. [Receipt](evidence/mining500-wsl2-nostr-windows-2026-12-26.json).
- Docker20 empty-network identity continuity: 21/21 keys, 22 volumes, same genesis tip, no channels. [Receipt](evidence/docker20-continuity-windows-2026-12-26.json).

## 6. Genuine remaining checkpoints

- Native mobile and actual external evidence services; authenticated integrated inconclusive and larger-panel trials.
- N01 Windows/Docker runtime adapter. Archived W4-03 report verification, W4-04 original idle lab and dedicated fresh W4-08 baseline remain separate.
- Docker30/mining500 runtime and funded-state recovery; B6 local crash reconciliation.
- Independent operators, human/economic validity and 500 simultaneous actual LND channels.

[Follow the queue](verification-queue.md). Never repeat a recorded or uncertain payment, even from a new ZIP.
