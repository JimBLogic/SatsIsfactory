# F2d — controlled quiescent sender process crash

**Actual isolated Regtest PASS, limited to a quiescent owned process.** [F2c](payment-fault-readback-f2c.md) demonstrated planned graceful restarts after verified channel drain. F2d uses a distinct fresh local chain, wallets, channels and one new **4,321-sat** fictional payment. Only after two consecutive identical complete snapshots does this test deliberately terminate its exact owned local sender process rather than shutting it down gracefully. It verifies the expected signal exit, old RPC unavailability, same owned data restart and read-only state consistency. It never signals an unrelated process or reuses F2/F2b/F2c data.

```mermaid
flowchart TD
    A["Fresh Regtest; one 4,321-sat attempt"] --> B["Discard application response"]
    B --> C["Two identical complete drained snapshots"]
    C --> D["Terminate exact owned quiescent sender"]
    D --> E["Verify signal exit and old RPC unavailable"]
    E --> F["Restart same local sender data"]
    F --> G{"Two identical complete snapshots match reference?"}
    G -->|Yes| H["Recorded quiescent process-crash PASS"]
    G -->|No| I["STOP; preserve reservation"]
```

## Actual Linux result (2026-12-29)

| Observation | Result |
|---|---:|
| Confirmed channels / distinct local LND nodes | 2 / 3 |
| Total confirmed channel capacity | 200,000 sats |
| Reserved/dispatched application payment requests | 1 |
| Matching sender / receiver history | SUCCEEDED / SETTLED |
| Sender value / receiver invoice amount | 4,321 / 4,321 sats |
| Recorded routing fee | 1,004 msat |
| Actor sender debit / receiver credit | 4,323 / 4,321 sats |
| Pending HTLCs / unsettled sats in stable snapshots | 0 / 0 |
| Confirmed unspent funding outputs in stable snapshots | 2 |
| Verified termination | Owned sender only, SIGKILL |
| Graceful exit | No |
| Old RPC unavailable / same local restart | PASS |
| Stable gates (before and after) | 2 |
| Complete snapshot samples recorded | 5 |
| Identical consecutive complete snapshots asserted | 4 |
| Original chain, identities, confirmed funding and snapshot | Matched |
| Additional payment RPCs | 0 |
| All owned processes stopped | PASS |
| Runtime | 22.357 seconds |

Final `PASS_REGTEST_F2D_QUIESCENT_PROCESS_CRASH`. Two snapshots before termination, then three after restart, of which the final two were identical and fully matched the prior complete reference. The independent saved-report verifier returned `PASS_RECORDED_F2D_ASSERTIONS_ONLY`. Twelve additional offline policy and typed-verifier tests passed. [Sanitized evidence and precise source hashes](evidence/payment-fault-readback-f2d-linux-2026-12-29.json).

## Interpretation and limitations

This test proves the designed observation gate can reconcile one controlled local process crash **after the payment and channels were already quiescent**. It does not show what occurs during an actual in-flight payment, a machine/OS crash, power failure, dropped network packets, or incomplete durable writes. The OS and filesystem remained running. F2/F2b's immediate post-acknowledgement interruption concerns remain; no real funds, production or escrow release authority. No automatic retry exists.

The runtime verifies consecutive complete snapshots; the private report stores first/last snapshots and counts, not every intermediate raw sample. The independent readback checks recorded consistency, not live authenticity, and conservatively expects dual history on first snapshot. The 45-second per-gate polling target is checked between bounded RPC snapshots, not a hard wall-clock limit.

## Reproduce safely (Linux or WSL2)

Use a fresh private directory **outside** the checkout. Follow [upstream archive and extracted binary verification](../experiments/satsisquorum-native/README.md#preparation-linux-x86-64-python-312-recommended), copying these six files. Imported modules provide common local read-only and startup infrastructure only; F2d never executes prior payment flows or output directories.

```sh
umask 077
WORK=$(mktemp -d)
cp experiments/satsisquorum-native/native2.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback_b.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback_c.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback_d.py "$WORK/"
cp experiments/satsisquorum-native/readback_fault_d.py "$WORK/"
cd "$WORK"
# Prepare exact pinned archives using the linked upstream instructions.
python3 native_fault_readback_d.py --verify-only
# Only with adequate resources and a disposable test-only environment:
python3 native_fault_readback_d.py --yes-regtest
python3 readback_fault_d.py actual-f2d-quiescent-process-crash/report.json
```

Retain the original directory on any stop; never delete it to replay a payment. Share only sanitized evidence and file hashes, never private wallet directories, invoices, RPC credentials or logs.

## Proposed next gate (design only, not run)

An unexpected interruption while a synthetic payment is genuinely pending is a separate and more demanding hypothesis. Before designing such a test, require a fresh small local Regtest fixture, pinned software, bounded resource guard, supervised ownership of every process and a durable one-attempt reservation that survives interruption. Define objective read-only evidence for a pending operation, independently recorded sender and receiver statuses, and explicit stopped/inconclusive results if either side is unavailable or contradictory. Require channel/funding reconciliation separately from payment history. The test must preserve original data, forbid automatic resubmission, and never infer failure from missing acknowledgement. No public nodes or real funds. The exact pending-payment interruption method and experimental implementation are intentionally not included in this milestone; it remains a future supervised test.
