# F1 — Uncertain payment acknowledgements: offline observation model

**Linux verified; Windows pending.** A separate standard-library Rust
experiment, with no RPC, invoices, transactions, keys, sockets or spend
operations. This is not a replacement for N01 or N02 and does not change
their adapters, policies, actual receipt verification or funds. All
identifiers, amounts and observations are synthetic.

The native N01 adapter deliberately stops when sender/receiver readback is
missing and forbids automatic retries. What should the accounting layer
report when a payment outcome may be unknown after an interruption?
F1 distinguishes a known confirmation, unknown/failed observation, and
inconsistent evidence rather than treating a timeout as a failed payment.

| Observed condition | Safe model response |
|---|---|
| Missing acknowledgement, pending or no receiver response | Retain unresolved allocation; no retry |
| Sender reports success but receiver report missing | Not confirmed; retain allocation |
| Sender/receiver report conflicting status, amount or IDs | Flag inconsistent; retain allocation |
| Fee exceeds agreed cap | Reject confirmation; retain allocation |
| Exact sender and receiver match | Confirm the synthetic observation once |
| Missing subsequent readback after prior confirmation | Retain prior confirmed accounting, label observation incomplete |
| Contradictory later readback or changed fee | Preserve previously recorded amount and flag disputed confirmation |
| Repeated/duplicate seat, attempt or invoice ID, wrong case | Reject batch, not a second payment |
| Sum exceeds available budget or integer overflows | Refuse batch without changing any balance |

The original raw batch helper summarizes only the supplied rows. [F1b](payment-observation-f1b.md) adds a complete-plan snapshot for missing readbacks; never treat omitted rows as newly available sats.

The prior-confirmation input is a trusted **abstract fixture**, not proof of
an authenticated LND receipt. The model cannot establish real network
truth and cannot issue or repeat a payment. A failed observed attempt is
not permission to release/reuse its reserved amount. Only later independent
reconciliation of actual state could justify a separate policy decision.

## Exact synthetic accounting

Twenty sender/receiver combinations include exactly one matching confirmation.
All twenty have no retry authority. A seven-seat 50,000-sat budget with
four matching dual observations, one missing receiver readback, one reported
failure and one conflicting receipt yields:

| Accounting category | Sats |
|---|---:|
| Confirmed synthetic observations | 28,568 |
| Unresolved allocated amount | 21,426 |
| Never allocated / remainder | 6 |
| Total budget | 50,000 |

Observed routing fees on the four matching synthetic observations: 4,028 msat
(separate, illustrative input). No funds actually moved. Repeating the pure
readback gives identical totals. The principal is outside this model; a
review-reward observation never changes or authorizes principal disposition.

8/8 tests in both debug and release, 20 combinations and explicit wrong
identity, fee, amount, budget, overflow, prior confirmation and repetition
checks. Formatting and strict Clippy PASS on Rust 1.100.1 Linux. No third-party
dependencies.

[Sanitized result](evidence/payment-observation-f1-linux-2026-12-29.json) ·
[Standalone crate](../experiments/satsisquorum-payment-observation/) ·
[Windows queue](windows-next-session-2026-12-29.md).

## Next genuine Regtest gate

Perform an isolated, fresh N02 case; use a one-attempt journal and verify
actual sender and receiver states without reissuing a payment after
an ambiguous observation. A real fault test must deliberately interrupt
only its own test process and retain its original synthetic state. Do not
reuse completed experiments or infer actual payment authority from F1.
