# Interruption and recovery research — 29 December 2026

[Project home](../README.md) · [Evidence map](evidence-map.md) · [Next Windows session](windows-next-session-2026-12-29.md) · [History](history/README.md)

## Review roles and changes

Six parallel AI review tracks were used for this research candidate: local
journal and real OS write refusal; synthetic payment observations and replay;
signed case/referral boundaries; native Core/LND restart experiments;
cross-platform offline runner; independent critical review. The evidence
below comes from the actual commands and saved assertions, not a vote by
the reviewers. Independent critique exposed the full-journal-plus-pending
edge and limited saved-report schema, both tracked as explicit follow-ups.
These are AI-assisted engineering reviews, not an external financial or
security audit.

## Why this matters

A service can lose a response even though an underlying action completed. A
crash is not evidence that a transfer failed, that money is free to spend, or
that another coordinator owns a reservation. The objective is to preserve
the original evidence, read independently observed state, and avoid a
second effect. This work is restricted to synthetic fixtures and isolated
Bitcoin Regtest; nothing is an operational recovery authorization.

[![F2 through F2d: four actual isolated Regtest cases, two safe stops and two post-drain passes.](../assets/diagrams/overview-regtest-restart-2026-12-29.svg)](../assets/diagrams/overview-regtest-restart-2026-12-29.svg)

The four cases each used a fresh chain and one distinct synthetic payment request. No extra payment was dispatched; the two stopped results were preserved.

## Operator decision tree

The following is a conservative **design**, not an implemented distributed
recovery protocol.

```mermaid
flowchart TD
 A["Unexpected stop or missing response"] --> B["Freeze new operations; retain original state and logs"]
 B --> C{"Known quiescent synthetic run?"}
 C -- No --> X["STOP: unavailable or uncertain; no mutation"]
 C -- Yes --> D["Read existing intent, journal, committed roster and receipt metadata"]
 D --> E{"Complete and matching observations?"}
 E -- No --> X
 E -- Yes --> F{"Local reservation or network payment?"}
 F -- Reservation --> G["Read-only B6 observation; detached fixture is not ownership"]
 F -- Payment --> H["Read status independently at sender and receiver"]
 H --> I{"Exact matching settlement observation?"}
 I -- No --> X
 I -- Yes --> J["Record confirmation once; no resend"]
 G --> K["Preserve evidence for explicit independent reconciliation"]
 J --> K
 X --> K
 K --> L["No unlock, payout, reassignment or automatic retry authorized"]
```

| Observed state | What to preserve | What must not follow from the observation alone |
|---|---|---|
| Writer interrupted before publishing | Original lock, pending bytes, exact intended record | Unlock, overwrite or a new claim |
| Writer interrupted after publishing | Committed record, lock, expected case and allocation | Reassigning ownership |
| Detached copy incomplete or stale | Original evidence, staged copy and receipt | Treating a partial directory as authoritative |
| Acknowledgement missing, delayed or contradictory | Original attempt, reserved amount, sender and recipient observations | Resending, releasing money, clearing prior discrepancies |
| Roster/readback incomplete | Original complete plan, omitted allocations | Treating missing entries as unallocated balance |
| Node unavailable | Existing node identity, chain, persistent database and journal | Assuming failed settlement or automatic retry |
| No valid quorum | Review credits, agreed recovery, principal state | A directional award, automatic split or proof of guilt |

## Evidence discipline

* **Offline** means a fixture or local model; it does not imply network truth.
* **Actual Regtest** means observed operations on isolated upstream daemons
  with valueless test funds. Report exact run scope and distinguish graceful
  process stops from physical power loss or a real in-flight connection loss.
* **Read-only** means an observation of retained state, not permission to
  mutate, resubmit or migrate authority.
* **Pending** means not demonstrated. Specific missing evidence remains
  visible regardless of how many other tests pass.

Keep one sanitized aggregate per new scenario, exact source revision,
platform, tool versions, stage, expectation and observed result. Preserve
failed attempts separately rather than hiding them by rerunning. Never upload
raw wallet databases, macaroon credentials, private keys or real identities.

## Recorded Linux checkpoints

| Checkpoint | Observed outcome | Evidence |
|---|---|---|
| B6d local storage | 39 tests per profile; exact B5 reference; full/pending boundary stops | [B6d](fair-queue-b6d.md) |
| B6e actual local OS write refusal | Two file-size limits in both profiles return EFBIG, incomplete state preserved, no shared-disk exhaustion | [B6e](fair-queue-b6e.md) |
| F1b complete-plan snapshot | 16 tests per profile; 8,000 paths and 128 omission masks; no retry | [F1b](payment-observation-f1b.md) |
| F1c bounded replay | 22 cumulative tests per profile; whole synthetic history re-folded, incomplete sequence rejected | [F1c](payment-observation-f1c.md) |
| N02-D signed case | 240 signed complete-panel fixture executions, incomplete state stops, no native referral payout | [N02-D](satsisquorum-n02d-referral-gate.md) |
| F2 actual Regtest restart | One synthetic request; sender restart reached RPC readiness, unsettled channel blocked independent end-to-end reconciliation. STOP_NO_RETRY. | [F2](payment-fault-readback-f2.md) |
| F2b actual Regtest | Distinct 1,234-sat request, exact matching endpoint history after sender restart, router channel still pending. STOP_F2B_NO_RETRY. | [F2b](payment-fault-readback-f2b.md) |
| F2c planned drain | One distinct payment, pre/post-drain gates, all four local graceful restarts, unchanged complete reference. | [F2c](payment-fault-readback-f2c.md) |
| F2d quiescent abrupt process exit | One distinct payment, exact owned sender process killed after complete drain, post-restart matching complete snapshot; no resend. | [F2d](payment-fault-readback-f2d.md) |
| F2b strict reader | 21 synthetic tests and original recorded STOP independently verified, no node query. | [Strict reader](native-f2b-saved-report-schema.md) |
| Recovery-only runner | Eight stages passed; one deliberate format failure and two owned group interruptions did not show complete or overwrite older reports | [Runner receipt](evidence/recovery-offline-runner-linux-2026-12-29.json) |

[Consolidated sanitized receipt](evidence/recovery-roundtable-2026-12-29.json) · [Independent clean-checkout reproduction](evidence/recovery-clean-checkout-linux-2026-12-29.json). Counts describe distinct test scopes, not a financial or security score.

## Limits that still matter

An ordinary process restart or simulated I/O error cannot establish behavior
under abrupt power loss, real storage exhaustion, host or filesystem failure,
backup restoration, network partitions, chain reorganizations, a stale
remote peer or independent coordinator takeover. A local fixture cannot
establish human truth, evidence authenticity, demand for arbitration or a
mainnet safety guarantee. These require separate scoped experiments and
external review. No automatic retries or production usage are authorized.

## Prioritized progression

1. Preserve accounting across missing/partial readback and bound local
   storage consistently. Reproduce the candidate on Windows offline.
2. F2/F2b exposed uncertainty after immediate restart. F2c/F2d verified
   planned maintenance and abrupt process exit **after drain**. The next
   distinct case is unexpected interruption with a pending synthetic payment,
   independent observability and a retained one-attempt journal.
3. Examine a separate fresh inconclusive review with no unsupported
   principal disposition; review-credit observations and principal evidence
   remain distinct.
4. Only then design authenticated continuation, backup recovery, and
   resource-bounded larger networks. Do not equate copied state with
   independent authority.

No previous successful or uncertain payment experiment should be repeated
solely because this guide changed.

## Upstream protocol and API references

The distinction between outgoing payment history, invoice receipt and current
channel state follows the separate official interfaces: Lightning Labs
[ListPayments](https://lightning.engineering/api-docs/api/lnd/lightning/list-payments/),
[LookupInvoice](https://lightning.engineering/api-docs/api/lnd/lightning/lookup-invoice/)
and [ListChannels](https://lightning.engineering/api-docs/api/lnd/lightning/list-channels/).
The first can include pending/failed outgoing records and an independent total
count; the second reports the receiver's invoice; the third exposes pending
HTLCs and channel balances. These references are not substitutes for live
observations of the pinned daemon versions.

The Lightning [BOLT #2 peer protocol](https://github.com/lightning/bolts/blob/master/02-peer-protocol.md)
specifies commitment-state acknowledgement exchanges. That is a reason to
distinguish recorded payment results from both peers' channel state; it does
not diagnose the cause of the unsettled state observed in F2/F2b. Bitcoin
Core's [gettxout RPC](https://bitcoincore.org/en/doc/32.0.0/rpc/blockchain/gettxout/)
separately reports an output that remains unspent, unlike proof that a
transaction output once existed. The fresh Regtest experiments do not
establish upstream vulnerabilities or general mainnet behavior.

## Backup and disaster-recovery boundary (not tested)

A restart on the same local data directory is not a backup restoration. The
official Lightning Labs [failure planning](https://docs.lightning.engineering/lightning-network-tools/lnd/recovery-planning-for-failure),
[disaster recovery](https://docs.lightning.engineering/lightning-network-tools/lnd/disaster-recovery)
and [node safety](https://docs.lightning.engineering/lightning-network-tools/lnd/secure-your-lightning-network-node)
guides distinguish static channel backup recovery from continuing a live
channel's latest commitment state. In particular, outdated channel databases
can endanger funds, and a static channel backup is intended for recovery of
funds via channel closure, not transparent restoration of the previous live
channel. Never start multiple copies of the same node identity against live
peers or treat copied files as safe current channel authority.

Bitcoin Core also has a documented wallet backup
[RPC](https://bitcoincore.org/en/doc/32.0.0/rpc/wallet/backupwallet/); an on-chain
wallet backup is not a Lightning or application-journal backup. The three
layers need independent recovery policies. A future backup test must use
disposable Regtest only, keep the old state offline, define the expected
closure/recovery behavior before starting, and report any unreconciled
balance. None of these recovery paths has been verified by the F2 sequence.
Do not place real backups, seeds or credentials in GitHub or the test logs.
