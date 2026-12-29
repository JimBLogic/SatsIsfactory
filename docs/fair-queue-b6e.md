# B6e — Real local OS write refusal (Linux)

**Actual local Linux process / synthetic records.** No network, wallets,
payments, shared-disk exhaustion or elevated privileges. This supplements
[B6d](fair-queue-b6d.md); the Rust suite count is unchanged.

A small disposable journal already contains one committed reservation.
An owned child is limited to writing a file of zero or four bytes using
Linux's per-process file-size resource limit. The kernel refuses the write
with EFBIG (errno 27); this exercises an actual I/O error, rather than a
mock exception. The original committed bytes and writer lock are kept.

| Limit | Pending bytes | Actual writer exit | Inspector | Later reserve |
|---:|---:|---:|---|---|
| 0 bytes | 0 | 1, EFBIG | Refused | Busy, unchanged |
| 4 bytes | 4 | 1, EFBIG | Refused | Busy, unchanged |

Both limits passed in debug and release (four executions, two distinct
conditions). The two sanitized JSON outputs are byte-identical with SHA-256
`183c10cf09629d266050d7a63f4a1c500d8917053b314b50d7e9fd75cdafeb46`.
No new committed record exists. The blocked invocation is a deliberate
test of the ordinary synthetic entrypoint, not an actual automatic retry.

This test is Linux-only. Python's standard-library harness limits the Rust
CLI child; the writer itself remains Rust. Windows native is not applicable
to this resource-limit mechanism; a separate Windows-specific safe write
failure would need its own evidence. Real disk-full ENOSPC, I/O hardware
failure, power loss, remote filesystem durability and distributed authority
are not tested.

[Reproduction instructions](../experiments/satsisquorum-fair-queue/README.md#optional-linux-os-file-size-failure-check)
· [Sanitized result](evidence/fair-queue-b6e-linux-write-limit-2026-12-29.json).
