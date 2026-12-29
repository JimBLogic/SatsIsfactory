# F2c — verified channel drain before planned maintenance

**Actual isolated Regtest PASS, planned maintenance only.** F2 and F2b stopped when a channel remained unsettled after immediately restarting the sender. [F2b](payment-fault-readback-f2b.md) separately established matching sender/receiver history, but not fully reconciled channel state.

F2c is a new local Regtest chain, new wallets/channels, and one new **3,210-sat** fictional payment. It tests a mitigation for *planned* maintenance: after discarding the application acknowledgement, first wait for complete and stable dual history and channel state. Restart only one owned process at a time, checking two identical complete snapshots before and after each stop. Old F2/F2b data and reservations remain untouched.

```mermaid
flowchart TD
    A["Fresh Regtest, one 3,210-sat attempt"] --> B["Discard application response"]
    B --> C["Read history, funding, channel balances"]
    C --> D{"Two consecutive identical complete snapshots?"}
    D -->|No by deadline or conflicting evidence| E["STOP; preserve reservation"]
    D -->|Yes| F["Gracefully restart one owned node"]
    F --> G["Read two matching complete snapshots"]
    G -->|Conflict or not ready| E
    G -->|Matches original| H{"All four restarts done?"}
    H -->|No| C
    H -->|Yes| I["Confirm recorded test; never authorize retry"]
```

The check requires matching sender/receiver history (including exact value and fee), expected identities/chain/funding points, active channels, no pending HTLCs, zero unsettled satoshis, exact reciprocal balances, and exact observed sender/recipient channel deltas. Core's read-only `gettxout` additionally checks that both confirmed funding outputs remain unspent. Any history disagreement against a prior complete reference outranks transport pending.

## Actual Linux result (2026-12-29)

| Observation | Result |
|---|---:|
| Confirmed channels / distinct local LND nodes | 2 / 3 |
| Total confirmed channel capacity | 200,000 sats |
| Reserved/dispatched application payment requests | 1 |
| Matching sender / receiver history | SUCCEEDED / SETTLED |
| Sender value / receiver invoice amount | 3,210 / 3,210 sats |
| Recorded routing fee | 1,003 msat |
| Actor sender debit / receiver credit | 3,212 / 3,210 sats |
| Pending HTLCs / unsettled sats in stable snapshots | 0 / 0 |
| Confirmed unspent funding outputs in stable snapshots | 2 |
| Graceful sequential restarts | Sender, receiver, router, Core |
| Stable gates (two per restart) | 8 |
| Complete snapshot samples recorded | 17 |
| Identical consecutive complete snapshots asserted | 16 |
| Prior chain/identity/funding and complete snapshot | Matched |
| Additional payment RPCs | 0 |
| All owned processes stopped | PASS |
| Runtime | 38.985 seconds |

All eight gates reached two consecutive identical complete snapshots. The same complete reference was retained throughout; the sender's post-restart gate required three samples rather than two. The remaining seven gates needed two samples each. Final `PASS_REGTEST_F2C_PLANNED_DRAIN`: one test payment fully reconciled after four planned restarts, no resubmission. [Sanitized evidence and precise source hashes](evidence/payment-fault-readback-f2c-linux-2026-12-29.json).

The independent recorded-report checker produced `PASS_RECORDED_F2C_ASSERTIONS_ONLY`. Eighteen offline policy and typed-verifier tests passed. It checks final recorded consistency and stable-count assertions, not all live raw snapshots or authenticity. The runtime compares consecutive complete snapshots; the saved report stores first/last snapshots and counts, not all intermediate samples. Its conservative first-read requirements can reject valid runs where a first endpoint history is not available.

## Practical lesson

**Before a planned node shutdown**, stop accepting new work for the affected channel, verify both histories and full channel drain, then restart and read back. If a node stops unexpectedly or a channel is unsettled, do not infer payment failure and do not resubmit. Keep the reservation and perform controlled read-only reconciliation. F2c does not eliminate the F2/F2b uncertainty pattern: a pre-shutdown drain cannot protect against unexpected interruption or physical power failure. This experiment uses one local case, no real funds and no proof of mainnet readiness. A distinct controlled quiescent sender process-crash test is recorded in [F2d](payment-fault-readback-f2d.md).

## Reproduce safely (Linux or WSL2)

Use a fresh private directory **outside** the checkout. Follow [upstream archive and extracted binary verification](../experiments/satsisquorum-native/README.md#preparation-linux-x86-64-python-312-recommended), copying these five files. Imported F2/F2b modules are common local infrastructure only; F2c never invokes their payment flows or output directories.

```sh
umask 077
WORK=$(mktemp -d)
cp experiments/satsisquorum-native/native2.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback_b.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback_c.py "$WORK/"
cp experiments/satsisquorum-native/readback_fault_c.py "$WORK/"
cd "$WORK"
# Prepare exact pinned archives using the linked upstream instructions.
python3 native_fault_readback_c.py --verify-only
# Only with adequate resources and a disposable test-only environment:
python3 native_fault_readback_c.py --yes-regtest
python3 readback_fault_c.py actual-f2c-planned-drain/report.json
```

The polling target deadline is 45 seconds per gate, checked between complete snapshots; bounded RPC durations mean this is not a strict wall-clock maximum. On any failure, retain the original directory and reservation; never delete it to replay a payment. Share only sanitized evidence and file hashes. This is not a forced process crash test, TCP packet-loss simulation, disk failure test, public peer or escrow settlement test.
