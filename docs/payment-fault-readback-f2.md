# F2 — native Regtest payment acknowledgement and restart readback

**Research only.** F1 was an offline pure model. F2 exercises the pinned Bitcoin Core and LND native binaries in a new private Linux x86-64 Regtest environment. Python is orchestration; this is not a Rust transport implementation. Never point it at a real wallet, node, or previous experiment directory.

## What is actually tested

F2 uses the existing pinned [native transport infrastructure](../experiments/satsisquorum-native/README.md) with one private Core instance and three LND identities: sender, router and receiver. The two confirmed 100,000-sat channels have bidirectional liquidity. The test makes exactly one 10,000-sat payment RPC, with a fee cap of 100 sats. It writes the reservation before dispatch, discards the application response deliberately, and never invokes the payment RPC again. Discarding a response models an uncertain application acknowledgement; it is **not** a TCP packet drop or a forced process failure during an HTLC.

The planned recovery sequence is (the actual run stopped at the first restart):

```mermaid
flowchart TD
    A["Fresh Regtest: sender → router → receiver"] --> B["Save one attempt reservation"]
    B --> C["One payment RPC"]
    C --> D["Discard response; keep reservation"]
    D --> E["Stop/restart sender; no resend"]
    E --> F{"Read sender and recipient; same chain and funding?"}
    F -->|Yes| G["Repeat read-only observation"]
    G --> H["Restart receiver, then Core; verify again"]
    F -->|No or timeout| I["STOP, preserve state; no retry"]
    H --> J{"All observations match?"}
    J -->|Yes| K["Recorded dual-readback confirmation"]
    J -->|No| I
```

At each restart, verify the owned process command before SIGTERM; wait for its successful exit and verify its local RPC is unavailable. Restart exactly the same daemon command and data directory. Wait for readiness and active channels, then read the chain tip and confirmed channel funding points, node identities, completed sender payment history, recipient invoice status, amount, fee, route, and channel balance deltas. Repeat those read-only checks. The attempt reservation stays unchanged until all checks pass.

A timeout or failure must stop the run, preserve its private report and logs, and require human review. A timeout is not evidence that a transfer failed. No automatic peer repair or reconnection is commanded by this experiment. No retry or release authority is granted even on a passing report.

## Actual Linux result: STOP, not PASS (2026-12-29)

| Observation | Result |
|---|---|
| Pinned upstream Core 32.1 / LND 0.21.8-beta binaries verified | PASS |
| Fresh local nodes / confirmed channels | 3 / 2 |
| Total confirmed channel capacity | 200,000 sats |
| Reserved/dispatched application payment requests | 1 (10,000 sats) |
| Deliberately discarded application response | Yes |
| Owned sender graceful exit / prior RPC unreachable | PASS |
| Sender restart, RPC and chain readiness | Reached channel-readiness gate |
| Channel readiness | **STOP — unsettled channel remained at the 180-second deadline** |
| Dual sender/receiver observations | 0 |
| Receiver / Core restart | NOT TESTED |
| End-to-end payment reconciliation | **UNCONFIRMED** |
| Additional payment RPC calls | 0 |
| All owned child processes stopped | PASS |
| Runtime | 198.781 seconds |

The runner reached the channel-readiness gate after restarting the sender. The gate requires both sides to report active, reciprocal balances and zero pending HTLCs/unsettled balance, and timed out with the specific reason `unsettled channel`. This is not proof of a protocol defect, a failed payment, or a duplicate debit; the run deliberately stopped before attempting final dual readback.

The independent saved-report check classified the stopped reservation as `RECORDED_STOP_NO_RETRY` (exit 2, not success). Thirteen offline validator tests passed, including incomplete, contradictory and stopped report checks. Source report SHA-256, exact tested runner hashes, sanitized metrics and limitations are recorded in [the evidence summary](evidence/payment-fault-readback-f2-linux-2026-12-29.json). The original private journal retains `ATTEMPT_RESERVED`; no automatic retry authority exists.

### Next bounded improvement (tested separately in [F2b](payment-fault-readback-f2b.md))

Separate payment-history observations from channel readiness. In a future fresh isolated case, collect sender/receiver status as soon as both authenticated local read-only RPCs are available, even if a channel remains unsettled; retain the unresolved reservation and never infer settlement from either single-sided status. Only complete dual evidence and exact balance/funding reconciliation may mark the test confirmed. Keep the local lab's authentication/configuration available in its private directory for controlled read-only recovery, but never export those credentials. Report the precise stage and readiness deadline in the sanitized summary. Do not retry the original transfer, delete its reservation, or start a fresh test on its existing wallet data.

## Reproduce safely (Linux or WSL2)

Use a fresh private directory **outside** the checkout. Follow the [official release archive and executable hash preparation](../experiments/satsisquorum-native/README.md#preparation-linux-x86-64-python-312-recommended), copying these three files rather than the other native profiles:

```sh
umask 077
WORK=$(mktemp -d)
cp experiments/satsisquorum-native/native2.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback.py "$WORK/"
cp experiments/satsisquorum-native/readback_fault.py "$WORK/"
cd "$WORK"
# Prepare and verify the exact pinned release archives per the linked instructions.
python3 native_fault_readback.py --verify-only
# Only with sufficient verified resources and a disposable test-only environment:
python3 native_fault_readback.py --yes-regtest
# Read the saved report (exit 2 means recorded stopped/no retry):
python3 readback_fault.py actual-f2-readback/report.json
```

The test explicitly refuses an existing output directory. Never delete or reset it to retry a paid attempt; retain all local logs. The independent readback tool only checks recorded assertions for consistency. A stopped report with intact post-dispatch reservation has exit code 2, never PASS. It does not independently query live Core/LND, and it does not prove that the provided report was authentically produced.

Share only the sanitized evidence summary and necessary hashes, not the daemon directories, private exception logs, wallet seeds, RPC credentials or invoice values/strings. Relevant old Windows runs should be preserved. Native Windows and Docker recovery are not tested by this WSL2/Linux experiment.

## Limitations

This test does not prove forced power-loss durability, disk-full recovery, network partition tolerance, external peer connectivity, safe rerouting, atomic Bitcoin/Lightning settlement, escrow release, human arbitration, security against hostile nodes, or mainnet readiness. It observes one local fixed payment and planned daemon restarts. Completed payment history is fetched with the existing default LND listpayments call; internal HTLC attempts or incomplete payment records are outside this count. No real funds are used.
