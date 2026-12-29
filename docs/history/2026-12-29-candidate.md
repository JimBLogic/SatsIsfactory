# 29 December 2026 — recovery research candidate

[Home](../../README.md) · [History](README.md) · [Evidence map](../evidence-map.md) · [Pinned Windows queue](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/windows-next-session-2026-12-29.md)

> **DRAFT, UNMERGED · Linux reference results only.** Research using synthetic fixtures and isolated Bitcoin Core/LND Regtest. No mainnet, human arbitration, security certification or payment retry authority.

The [draft PR #48](https://github.com/JimBLogic/SatsIsfactory/pull/48) records the source implementation `256d179f3d30ebf3444b4d7f6f24ee32e331f770` tested from a clean Linux checkout. Use [the exact reviewed documentation snapshot](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/windows-next-session-2026-12-29.md) (`246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b`) for the next Windows session. The branch and PR head may advance; these links remain immutable.

## What changed, visually

```mermaid
flowchart TD
    A["26 Dec: empty Docker continuity<br/>and previous fixed Regtest cases"] --> B["29 Dec draft: local reservation and recorded evidence checks"]
    B --> C["Four distinct isolated Linux Regtest experiments"]
    C --> F2["F2: no dual observation<br/>STOP"]
    C --> F2B["F2b: matching history, transport pending<br/>STOP"]
    C --> F2C["F2c: planned restarts after verified drain<br/>PASS (bounded)"]
    C --> F2D["F2d: controlled quiescent sender stop<br/>PASS (bounded)"]
    B --> W["Windows offline reproduction<br/>PENDING"]
```

The four results are **not a sequence of retries**: each experiment had its own fresh synthetic attempt. The two STOP results are meaningful negative observations. The two PASS results establish only the tested post-drain conditions.

[Candidate visual overview](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/assets/diagrams/overview-regtest-restart-2026-12-29.svg).

## Evidence table

| Experiment | Readback | What it establishes | What it does not establish |
| --- | --- | --- | --- |
| B6 + F1 | 39 + 22 tests per debug/release profile | Local reservation, bounded record and reconciliation fixtures | Distributed locking or recovery authority |
| B6e | Linux file-size limit, EFBIG | Original bytes and lock retained; no automatic retry/unlock | Full disk, power loss or storage recovery |
| N02-D | 10 tests per profile; one intentionally ignored historical private-report test | Synthetic signed referral gate | Actual no-quorum settlement or human review |
| F2 | **STOP**, 10,000 synthetic sats requested | No dual observation; no resend | Final payment outcome |
| F2b | **STOP**, 1,234 synthetic sats | Matching endpoint history; transport not fully reconciled | Confirmed complete payment or channel readiness |
| F2c | **PASS**, 3,210 synthetic sats | Recorded matching histories and balances after verified drain and four graceful restarts | Unexpected in-flight failure |
| F2d | **PASS**, 4,321 synthetic sats | Recorded matching histories and balances after verified drain and controlled owned sender termination | Power loss, disk failure, backup recovery, in-flight failure |

All four Regtest experiments recorded one reserved application attempt each and no additional payment RPC attempts. All owned child processes stopped. Saved readbacks establish internal recorded consistency, not live authenticity.

## Verify the evidence

- [Clean checkout Linux receipt](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/evidence/recovery-clean-checkout-linux-2026-12-29.json): 8/8 recovery stages, 39 + 22 + 10 tests per profile, 76 Python offline functions, 43 source digest comparisons, 999 relative Markdown links. No new Regtest payments or live daemon queries in the clean-checkout readback.
- [Linux write-limit receipt](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/evidence/fair-queue-b6e-linux-write-limit-2026-12-29.json).
- Regtest readbacks: [F2](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/evidence/payment-fault-readback-f2-linux-2026-12-29.json) · [F2b](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/evidence/payment-fault-readback-f2b-linux-2026-12-29.json) · [F2c](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/evidence/payment-fault-readback-f2c-linux-2026-12-29.json) · [F2d](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/evidence/payment-fault-readback-f2d-linux-2026-12-29.json).
- [Next-session Windows guide](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/windows-next-session-2026-12-29.md). Run only the new offline candidate checks first; retain logs and stop on failure. Optional fresh WSL2 scenarios are separately gated. Native Windows/Docker remains unverified.

No implementation has been promoted into main by this documentation update. The original 23–26 December experiments and totals remain historical and unchanged. Do not repeat earlier successful or uncertain payment attempts, delete data or reuse real wallets.
