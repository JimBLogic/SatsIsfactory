# N02-C: inconclusive evidence, coordinator interruption and liability reconciliation

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

**24 December 2026 — verified independent offline models and local-file readback.**
No real funds, custody, authentic evidence, public relays, human jurors, personal
data or payment authority. No claim that a real coordinator has failed over.

N02-A/B established known synthetic media redaction, local sequence integrity
and individual private envelopes. The next question is what happens if evidence
becomes unavailable, consent changes, or a coordinator stops assisting. The
protocol, privacy, economics and independent critic reviewed this boundary.
The two new Rust crates have no external dependencies and remain distinct.

[![N02-C fixed synthetic referral: modeled handoff and 23-record journal; separate neutral principal and bounded accounting.](../assets/diagrams/satsisquorum-n02c-handoff.svg)](../assets/diagrams/satsisquorum-n02c-handoff.svg)

## What was actually exercised

| Group | Verified result (standard-library Rust on native Linux) |
|---|---|
| Local policy model | **41/41** named assertions (32 state-policy, 9 journal matrix). This is an assertion count, not 41 separate Rust unit tests. Two unit tests execute the matrices. |
| Selected reviewers and time | Wrong case/context/dossier, noneligible recipient, revoked/expired grant, access after consent withdrawal and new backdated grant rejected. Query ticks are fixture inputs; only state-changing ticks advance logical state. |
| Acknowledgment | Receipt acknowledgment never sets acceptance. Incomplete evidence, interruption or conflict can yield only referral/no-quorum. A 5/7 inconclusive quorum explicitly refers. |
| Coordinator | Model admits bilateral planned handoff or bilateral replacement after simulated outage; rejects stale epochs and unilateral or stale-revision handoff. Preserves prior completion, votes, dossier, grants, revocation and logical state. |
| Local file readback | Generated 23 typed synthetic records, write + sync, then separately re-read in a new local process. Epoch 1, `ReferEvidence`, 28,568 modeled review entitlement, 21,432 unused review budget. No actual coordinator process migrated or network store used. |
| Broken journal controls | Seven disposable file variants (missing middle/close, duplicate, reordered, stale epoch, wrong case, truncated tail) refused by CLI. Existing output directory refused; original file hash unchanged. |
| Independent accounting model | **11/11** Rust tests, including no-quorum, inconclusive, evidence insufficient despite five votes, coordinator loss, duplicate/conflicting modeled confirmations, short reserve, fee cap and odd-sat refund. Two separate example cases produce exact arithmetic. |
| Formatting / lint | Locked offline builds/tests, format checks and strict Clippy all-targets passed for both crates. Native Windows offline reproduction passed 25 December; actual Docker integration remains a separate gate. |

The journal records only fixture predicates and typed event fields; it is **not
a signed or hash-chained authoritative history**. The writer compares entire
state with the in-memory fixture. Independent CLI readback validates transition
and expected terminal constraints, not external authenticity or identity. A
self-consistent replacement log requires independent trust anchors. This
proves local readback, not disk crash durability, hostile storage integrity,
distributed consensus, private actual media delivery or recipient behavior.

The ledger uses separate case-local seat indices, trusted evidence sufficiency
and synthetic confirmation inputs. Closure is caller-triggered in the model,
not proof of a deadline or appeal resolution. A failed coordinator cannot
create new review liabilities or close an open case. Previously recorded,
hypothetical confirmation receipts of a closed case can be reconciled in the
model; deduplication is by fixture seat and same amount, not real invoice
replay protection.

## Exact amounts, all synthetic and not spend authority

The accounting fixture borrows N01's 50,000,000-sat principal and 50,000-sat
review budget. Seven equal review credits floor to 7,142 sats per completed
review, leaving six unassigned if all complete. The model separately budgets
70 sats routing and 2,000 other network allowance, illustrative not measured
LND fees, and two illustrative locked bonds of 100,000 sats each. Total
review+network reserve is 52,070 sats from two equal 26,035 contributions.
The 0.1% applies to this example, not a production commission guarantee.

| Independent four-review evidence referral | Modeled sats |
|---|---:|
| Principal unchanged and locked | 50,000,000 |
| Bonds unchanged and locked | 200,000 |
| Review credits accrued (4 × 7,142) | 28,568 |
| Two hypothetical confirmations before outage | 14,284 |
| Remaining unpaid liability (inside reserve) | 14,284 |
| Reserve remaining at that point (after 20 route) | 37,766 |
| Unused review budget after full reconciliation | 21,432 |
| Unused network allowance after 40 route and 2,000 modeled network cost | 30 |
| Total refundable reserve | 21,462 |
| Refund per original contributor | 10,731 |

No refund is permitted while an earned liability remains pending. Confirmation
and cost amounts are modeled integers, not observed Lightning msat. Seven
completed reviews with 4–3 disagreement still earn 49,994 sats in this
separate example; modeled fees consume the illustrative allowance, leaving
6 sats refundable, 3 each. No automatic 50/50 of the principal, no adjudication
by absence, and no operator authority.

The local journal's 28,568/21,432 reviewed/unused figures **match** the separate
accounting example, but these are independent model outputs. No shared case
adapter, selected seat identity, authenticated event or custody proof joins them.

[Machine-readable exact result](evidence/satsisquorum-n02c-linux.json) ·
[23-row synthetic journal](evidence/satsisquorum-n02c-synthetic-journal.txt) ·
[Handoff crate](../experiments/satsisquorum-handoff-policy/README.md) ·
[Inconclusive ledger crate](../experiments/satsisquorum-inconclusive-ledger/README.md).

## Roundtable decisions and next choices

| Role | Decision |
|---|---|
| Protocol | Keep case/round/grants/review and principal distinct; add explicit inconclusive referral and preserve prior eligible credits. A subsequent authenticated portable log must establish the exact scope of the handoff. |
| Privacy | Prioritize a separately verified authenticated handoff with independent local processes, encrypted synthetic artifacts and scoped grants. Revocation prevents new permission but cannot erase old plaintext copies; do not claim anonymity or authenticity. |
| Economics | Exact liabilities, confirmed amounts, unused reserve and neutral principal reconcile. Test crash-point liability recovery and bounded agreed exit before any actual Regtest transfer. |
| Critic | Approved for publication within the independent model boundary after corrections; learn from missing/corrupt evidence and false assumptions. Do not equate time, receipt, a vote count or a completed local model with financial authority. |

**Option A — recommended:** authenticated case handoff and encrypted object
fixture between two separately controlled **local** processes, with verified
canonical state, scoped grants, independent readback, restart/checkpoint and
explicit unresolved conflict. Bind case/round/roster/entitlements; distinguish
known storage loss from an actual disputed delivery. No external recipients,
real media, funds or publicly accessible host.

**Option B:** stronger cross-model adapter and neutral settlement intent:
same case and canonical seat IDs; exact review liabilities even with an
inconclusive assessment, jointly agreed bounded recovery option and
explicit time/referral/appeal gates. Offline before an actual isolated
Regtest case. No automatic spend.

**Option C:** Jim's native Windows guided reproduction of the existing
independent milestones, with exact version and one-run logs. Do not rerun
an unknown prior financial attempt. Keep the historical Windows tests and
new Linux-only proofs distinct.

Actual independent coordinator failover, transport/storage interoperability,
human evidence adequacy and economic behavior, authenticated ledger
confirmations, real recovery and production security remain open.

**Fresh exact-published reproduction:** [main 7144f86, both offline crates and a new byte-identical synthetic journal](evidence/satsisquorum-n02c-published-reproduction.json) passed again on Linux. No third-party service or wallet was involved.
