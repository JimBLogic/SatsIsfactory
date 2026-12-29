# B6c — Copy completion boundary and interruption faults

**Linux verified, Windows pending. Test-only synthetic fixtures.** This new
round hardens the B6b detached-copy experiment. It does not expose a copy,
unlock, takeover or payment API. The original journal always stays locked.

In B6b, a stopped copy process could leave a partially populated destination
directory. The previous orchestrator only called its child after the helper
returned successfully, but directory existence alone was insufficient proof
that a detached copy was complete. This is a local recovery risk, not a
claim of a production incident or vulnerability.

B6c stages the fresh copy separately, keeps a construction lock, checks
canonical committed bytes against the original frozen fixture, and records
a separate exact-byte completion receipt before removing only the copy's
construction lock. The readiness check rejects missing, extra, changed or
stale evidence. It does not authenticate identities or grant authority. The
original writer's lock is never removed. The copied journal and receipt
are for trusted local fixtures; no hostile concurrent writers or shared
network filesystems are claimed safe.

## Actual interruption matrix

An owned synthetic writer A is stopped after a committed record; a different
owned copy process is then terminated at each controlled checkpoint. After
waiting for termination, a read-only readiness check classifies the
observations. The second fixture is never reused. Each case checks that a
new preparation attempt is refused and the original's bytes and lock are
unchanged.

| Copy process interruption | Readiness | Mitigation |
|---|---|---|
| Staging directory created | Refused | Separate staged path, no final receipt |
| Construction lock created | Refused | Incomplete stage retained |
| First record synced | Refused | Missing remaining data and receipt |
| Complete directory promoted, locked | Refused | Lock prevents B5 reservation on promoted copy |
| Partial receipt written | Refused | Pending receipt and construction lock |
| Receipt published, lock still present | Refused | Readiness requires complete receipt AND no copy construction lock |
| Copy ready, process stopped before return | Exact ready observation | Read-only proof of complete synthetic copy, not permission to retry or pay |

An injected write error after the first synced record also leaves the staged
directory intact and blocks retry. This is a simulated I/O error, **not an
actual full disk**. Six independent evidence mismatches are rejected:
missing record, changed record, extra record, partial receipt, lost receipt,
and a divergent original snapshot. A copied destination that existed before
preparation is never overwritten. The prior B6/B6b cases remain passing.

```mermaid
flowchart LR
 A["Frozen source: original lock stays"] --> B["Staging + copy lock"]
 B --> C["All canonical records verified"]
 C --> D["Promoted directory, still locked"]
 D --> E["Complete exact-byte receipt"]
 E --> F["Remove only copy's construction lock"]
 F --> G["Read-only readiness check"]
 B --> H["Stop on any uncertainty"]
 C --> H
 D --> H
 E --> H
```

## Verification

Rust 1.100.1, Linux x86_64; 34/34 top-level debug tests and 34/34 release
tests (previous 30 plus four new B6c entries, one harness). Seven actual
copy-process interruptions per profile, 6 not ready and 1 complete
readback; one synthetic I/O failure and six stale/incomplete evidence checks
per profile. Prior B5 simulation remains exactly 244,800 rows with the same
historical SHA-256. Strict Clippy and formatting passed. No Docker, Bitcoin,
Lightning, external data, real funds or signing keys were used.

[Sanitized result](evidence/fair-queue-b6c-linux-2026-12-29.json) ·
[Unified Windows queue](windows-next-session-2026-12-29.md).

## What remains unproved

- Real ENOSPC, permissions errors, hardware failure, power loss, OS-specific
  directory sync and rename behavior. Windows reproduction is pending.
- Atomic transfer of a live single-writer epoch between independent operators;
  a local completion receipt is not authenticated authority, and copying a
  journal is not a distributed consensus protocol.
- A lost network acknowledgement after an actual payment, inconsistent
  transport observations, duplicate payment IDs, and escrow/reward
  independence. [F1](payment-observation-f1.md) explores these in a pure
  abstract observation model; actual isolated Regtest fault injection is
  still pending.
