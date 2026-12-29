# F2b — payment history versus channel readiness

**Actual isolated Regtest, stopped conservatively.** [F2](payment-fault-readback-f2.md) lost the test application's acknowledgement and could not reach dual readback because a channel remained unsettled after restarting its sender. F2b tests the next hypothesis in a **different fresh Regtest network**, with new wallets, node identities, channel funding and a different 1,234-sat payment. F2's journal and node data were not reused or modified. No real funds, public peers or payment retries.

## Hypothesis and result

A successful payment record and a healthy channel are different facts. Query the authenticated local sender and receiver records as soon as the restarted sender's RPC is ready, without waiting for all channels to report zero pending HTLCs. Then check matching chain, funding, reciprocal balances and active channels separately. Only classify the experiment as fully reconciled if both evidence classes agree.

```mermaid
flowchart TD
    A["Fresh Regtest; one 1,234-sat attempt"] --> B["Discard application response"]
    B --> C["Gracefully restart owned sender"]
    C --> D["Read-only payment histories"]
    D --> E["Sender SUCCEEDED; receiver SETTLED"]
    E --> F["Check channel state separately"]
    F --> G["1 router-side pending HTLC; nonreciprocal balance"]
    G --> H["Wait 30s; repeat history readback"]
    H --> I["STOP: matching history, transport pending"]
    I --> J["Keep reservation; never resend"]
```

| Observed on the Linux trial | Value |
|---|---:|
| Confirmed channels / distinct local LND nodes | 2 / 3 |
| Total confirmed capacity | 200,000 sats |
| Reserved/dispatched payment RPCs | 1 |
| Sender payment history (including incomplete records) | One, SUCCEEDED |
| Receiver invoice history | SETTLED |
| Sender value / receiver invoice amount | 1,234 / 1,234 sats |
| Recorded routing fee | 1,001 msat |
| Actor-side sender debit / receiver credit | 1,236 / 1,234 sats |
| Identical dual history observations | 2 |
| Channel-state samples | 33 |
| Router-side sender channel, final pending HTLC count | 1 |
| Router-side sender channel, final unsettled balance | 1,235 sats |
| Channel gate | NOT READY (nonreciprocal balances) |
| Full balance/transport reconciliation | **Not confirmed** |
| Additional payment RPCs | 0 |
| Owned daemons stopped | All |
| Runtime | 46.868 seconds |

The sender's channel returned to an active state, but after the 30-second polling deadline (individual RPCs also have timeouts) the router still reported one pending HTLC and a nonzero unsettled balance on that channel. Neither the observed payment records nor exact actor balance deltas justify assuming the channel is healthy or ready for further transfers. The cause of the unsettled state is not established by this experiment. The application reservation remained `ATTEMPT_RESERVED`.

Final status: **`STOP_F2B_NO_RETRY`**, outcome `MATCHING_DUAL_HISTORY_TRANSPORT_PENDING`. The independent saved-report verifier returned `RECORDED_F2B_STOP_NO_RETRY` (exit 2, not PASS), and twelve offline policy tests passed. [Sanitized evidence and precise source hashes](evidence/payment-fault-readback-f2b-linux-2026-12-29.json).

The [optional strict schema reader](native-f2b-saved-report-schema.md) also independently classified the same original recorded report as STOP, exit 2.

## Mitigation: separate planned-drain test

[F2c](payment-fault-readback-f2c.md) now passes a distinct fresh planned-maintenance case; that does not change this stopped result.

For planned maintenance, check that the channel is actually quiescent (no pending HTLCs or unsettled satoshis, matching reciprocal balances) before gracefully stopping a node. Keep the durable single-attempt reservation and query both histories after a restart. If a node stops unexpectedly or a channel is unsettled, classify transport separately, retain the attempt, and require controlled reconciliation without resubmitting. A pre-shutdown drain cannot protect against surprise interruption. A stopped report grants no payment, retry or release authority.

## Reproduce safely (Linux or WSL2)

Use a fresh private directory **outside** the checkout. Follow [upstream archive and extracted binary verification](../experiments/satsisquorum-native/README.md#preparation-linux-x86-64-python-312-recommended), copying these four files. The original F2 runner is imported only for common local infrastructure; F2b never invokes its payment flow or its result directory.

```sh
umask 077
WORK=$(mktemp -d)
cp experiments/satsisquorum-native/native2.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback.py "$WORK/"
cp experiments/satsisquorum-native/native_fault_readback_b.py "$WORK/"
cp experiments/satsisquorum-native/readback_fault_b.py "$WORK/"
cd "$WORK"
# Prepare exact pinned archives using the linked upstream instructions.
python3 native_fault_readback_b.py --verify-only
# Only with adequate resources and a disposable test-only environment:
python3 native_fault_readback_b.py --yes-regtest
# Exit 2 means recorded incomplete reconciliation, NOT success:
python3 readback_fault_b.py actual-f2b-history-first/report.json
```

Retain the original directory on any stop; never delete it to replay a payment. Share only sanitized evidence and hashes, not private wallet directories, invoices, RPC credentials or logs. This test deliberately simulates dropping an application response, not network packets. It does not test receiver or Core restarts, forced power loss, disk failure, public nodes, escrow settlement, production readiness, or mainnet. The saved-report verifier checks consistency, not live authenticity.
