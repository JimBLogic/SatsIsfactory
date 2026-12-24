# Signed case, finite accounting and actual transport: integration boundary

**Historical M14 boundary.** [N01 later linked one actual synthetic case](satsisquorum-n01.md); the following preserves the original M14 evidence.

**Experimental, isolated Regtest or offline fixtures only.** No real assets,
public relays, human identity verification or evidence truth. Three separately
verified components do not establish end-to-end authorization. In particular,
a Nostr signature authenticates a statement, not Bitcoin spend authority.

[![Independent signed and ledger fixtures agree at 49,994 credited and 6 unused; separate real Regtest transport sent two test payments. The case-linked payout remains pending.](../assets/diagrams/learn-05-case-boundary.svg)](../assets/diagrams/learn-05-case-boundary.svg)

*The dotted connections are comparisons or pending work, not a financial integration. Select the diagram to zoom.*

## 1. Signed case-to-intent fixture — verified

```sh
cargo run --manifest-path experiments/satsisquorum/Cargo.toml --locked --offline --bin settlement_intent
```

Two participant signatures per contract bind principal, 0.1% total jury
budget, case and round, roster, threshold and coordinator. Signed dossier,
review and ballot fixtures bind these terms, and a synthetic closure snapshot
is required before an intent can be accepted. A directional 5/7 or 7/10
quorum may produce a **proposed** principal intent, never a transaction or
spend authorization. Insufficient quorum, inconclusive or split without an
approved allocation cannot produce a principal intent. A closure flag is
not external deadline or appeal evidence.

| Case | Review credit (sats) | Unused budget (sats) | Principal intent fixture |
|---|---:|---:|---|
| 50m, 7 completions, 5/7 directional | 49,994 | 6 | Yes |
| 50m, 4 completions, no quorum | 28,568 | 21,432 | No |
| 100m, 10 completions, 7/10 directional | 100,000 | 0 | Yes |
| 100m, 10 completions, 6/10 directional | 100,000 | 0 | No |
| 100m, 10 completions, inconclusive | 100,000 | 0 | No |
| 100m, 10 completions, split | 100,000 | 0 | No |

Floor per-seat reward matches the published historical percentage policy:
`floor(floor(principal/1000)/seats)`; unallocated sats remain unspent. All
listed amounts are credit calculations, not payments. Twelve contract
signatures across six cases, six signed dossiers, 51 accepted signed reviews
and 51 ballots, two accepted intent fixtures, four blocked outcomes, and
14 negative fixture categories rejected. [Aggregate](evidence/satsisquorum-settlement-intent.json).

## 2. Finite accounting boundary and cross-report comparison

A separate Rust book reconciles the supplied abstract lifecycle outcomes
with per-actor deposits, credit liabilities, remaining budget, principal
reserve and a separate illustrative fee reserve. It verifies conservation
and duplicate prevention. The independent critic identified one premature-proposal bug: the accounting book could propose a principal result before terminal reviewer states. The corrected model requires explicit case closure, terminal dispositions for every selected seat, zero unresolved commitment reserves, and freezes the ledger against later records. The regression tests verify rejection without mutation. The closure is an unsigned abstract snapshot, not an external attestation. Review credits are modeled accruals, not executed
Lightning transfers. Conditional fee assumptions are not a full accounting
of reward disbursement costs; the example principal proposal uses 500 sats
of on-chain fee and 15 sats of routing allowance from a 1,000-sat reserve.

Three independently generated fixture aggregates must agree on review
counts, threshold, principal proposal eligibility and integer-sat totals:

| Fixture | Signed intent report credit / unused | Finite book credit / unused |
|---|---:|---:|
| 50m / 7 completed | 49,994 / 6 | 49,994 / 6 |
| 50m / 4 completed | 28,568 / 21,432 | 28,568 / 21,432 |
| 100m / 10 completed | 100,000 / 0 | 100,000 / 0 |

An independent Rust test compares these published aggregate records;
it does **not** make the ledger verify signed events or prove that
the independent fixtures represent a single executed case. No actual
signature authority, principal release or payment is granted. A
conservative terminal closure for an unresolved appeal refunds in this
particular accounting candidate; an interim pending appeal is still a hold
in the separately verified lifecycle.

Twelve finite-book unit tests, one cross-report test and one signed-intent unit test pass; strict formatting and Clippy pass, with exact aggregate reproduction.

[Finite book and reproduction](../experiments/satsisquorum-settlement-boundary/README.md)
· [Aggregate](evidence/satsisquorum-settlement-boundary.json).

## 3. Fresh actual native transport — verified

An initial resource gate correctly refused to start a new lab. Only
rebuildable Cargo target caches from completed tests were removed; sources,
wallets, reports and historical evidence were not removed. Free space then
exceeded the established >2 GiB and 30% disk threshold. A single fresh
small transport experiment passed without retry.

| Readback | Actual isolated result |
|---|---:|
| Bitcoin Core / LND | 32.1 / 0.21.8-beta |
| Distinct participant nodes / router | 2 / 1 |
| Distinct confirmed funding points | 2 |
| Capacity | 2 × 100,000 sats |
| Payment receipts | 2 × 10,000 sats |
| Aggregate routing fees | 2,020 msat (2.020 sats) |
| Integer participant net delta | −4 sats |
| Elapsed | 15.099 s |
| Peak system RAM use | 46.755% |
| Minimum free disk | 2,236,080,128 bytes |
| Owned processes stopped | All |

No real funds, actual signed-intent link, or new arbitration/escrow proof.
An evidence hash or matching amount does not retroactively link the test to
a different contract. Earlier actual escrow and percentage-payment cases
remain independently documented: [Phase 5](phase5-ladder.md) and
[50m/100m reward cases](percentage-rewards.md).

[Sanitized native aggregate](evidence/satsisquorum-native2-aggregate.json)
· [Pinned binary preflight](evidence/satsisquorum-native2-pin-check.json).

To reproduce the fresh transport only, follow the
[native harness preparation](../experiments/satsisquorum-native/README.md)
in a fresh private Linux directory, copying `native2.py` and `readback2.py`
alongside the verified binaries/archives; run `python3 native2.py --verify-only`
first. Only on a resource-adequate host, explicitly and once run
`python3 native2.py --yes-regtest`; on completion run
`python3 readback2.py actual2-transport/report.json`. Do not retry an uncertain
payment or reuse old wallet state. The portable published script differs
from the actual-run script only in using the script directory as its
binary base; syntax and verify-only pass; no repeated live execution.
Original source SHA-256 `3c2db47bf713d58d80c94e22fe57a8603c079b14e231c53766b6496e1caf1d0e`;
portable source `5bdf7ff935085c3f464a8734c189cd3e4645cc934e4feeb75e1d63ea57572e45`.
Raw private report hash is retained in the sanitized aggregate; no wallet
secrets, actual invoice strings or raw transaction evidence are published.

## 4. Remaining integration gate

The current session has no available Docker engine, historical native Phase 5
adapter or prepared Rust release verifier for that suite. Re-running older
transport alone would not demonstrate the new signed case rules. The next
genuine integration needs one fresh isolated case whose canonical case digest
is bound to the exact approved Bitcoin template before funding, verified
outpoint and confirmed settlement, case-scoped actual LND beneficiary
proofs and receipts, exact fees and balance reconciliation. An independent
readback must establish the causal link rather than compare matching amounts.

If no quorum or unresolved evidence/appeal, keep the principal in the
pre-agreed referral or recovery state rather than treating it as a particular
winner or automatic split. Earlier actual test cases used their own agreed
recovery policy; do not silently change those historical results.

The 500-participant actual-channel target still requires the separate
[LDK scale assessment](satsisquorum-ldk-scale-plan.md).


## 5. Sequential fresh chains and small evidence artifacts

A fresh Regtest chain for each independent outcome is appropriate: new
private work directory, fresh ephemeral keys, same explicit policy and
parameter manifest, unique case/run ID, then graceful shutdown. Vary only the
intended test input. This avoids inherited state and allows the peak resource
budget to be that of one batch rather than several overlapping ones. It does
not reduce the memory required for 500 independent LND nodes to operate
simultaneously. Reuse a ledger only for a separately identified persistence,
liquidity exhaustion or replay/restart experiment.

Before cleanup record whether the attempt completed, stopped, or is
ambiguous; never reset an ambiguous funded attempt or destroy its original
journal. Keep historical private data until its audit/recovery value no
longer requires it. Rebuilding deterministic fixture inputs can reproduce
assertions, not necessarily byte-identical mined blocks or ephemeral keys.

Public GitHub evidence should be small and synthetic: versions, fixture
inputs, exact sums, outcome states, chain/height/funding/payment fingerprints,
resource peaks, hash of original private artifact, and verification code.
Optional sanitized header data or a transaction inclusion proof can establish
a narrower chain claim; headers alone do not prove transaction contents,
Lightning payment state, evidence truth, or independent reviewers.
Do not commit wallet files, LND databases, macaroons, keys, invoices,
preimages or raw private journals. A private compressed artifact may preserve
additional audit state if explicitly required; GitHub is not a wallet backup.
