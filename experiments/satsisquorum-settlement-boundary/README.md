# Synthetic lifecycle–settlement accounting boundary

Standalone offline Rust fixture. It maps explicit abstract lifecycle statuses to exact proposed accounting in finite synthetic balances. It does **not** integrate the separate signed-intent experiment, verify signatures or verdicts, operate a wallet, issue an invoice or authorize payment.

```sh
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --release --locked --offline > report.json
```

Twelve passing tests; fmt, Clippy with warnings denied and release generation passed.

## Matching policy arithmetic

| Fixture | Review budget | Credit per completed review | Completed | Total modeled credits | Remaining review budget |
|---|---:|---:|---:|---:|---:|
| 50m sats, seven primary seats, all completed | 50,000 | 7,142 | 7 | 49,994 | 6 |
| 50m sats, seven primary seats, no quorum | 50,000 | 7,142 | 4 | 28,568 | 21,432 |
| 100m sats, ten primary seats, all completed | 100,000 | 10,000 | 10 | 100,000 | 0 |

All amounts are satoshis. Each reviewer can receive a modeled work-credit **balance liability** once (not an actual disbursement), regardless of quorum or subjective verdict. Duplicate, uncommitted, wrong case or nonselected applications do not change balances. Before a principal proposal, the principal remains reserved. An explicit closure requires a terminal record for every selected seat and zero unresolved committed reserves. Closure freezes an unsigned abstract snapshot; provisional quorum or even all terminal records without explicit closure cannot trigger a proposal. After closure, new commitments or review records are rejected atomically. A modeled principal disposition is possible only after explicit case-bound valid-verdict and directional-quorum fixtures **and** sufficient completed reviews; neither attendance nor valid-format votes alone establish direction. No automatic split or disposition on no quorum.

Fee accounting is separate: an illustrative 250 vbytes × 2 sat/vbyte + 15 sats routing = 515 sats from a finite 1,000-sat separate fee reserve, leaving 485 sats. These are assumed, conditional principal-proposal reserve fixtures, not measured network costs or transaction construction. Actual per-review reward-disbursement fees are not independently modeled.

## Deposit policy

An explicit commitment reserves a bounded 10% floor of the individual work reward (714 or 1,000 sats here) from a finite reviewer wallet. Free withdrawal precommitment reserves nothing. Incomplete unproven work, technical/accessibility problems or a conservative closure with unresolved appeal return the entire deposit without work reward or penalty. This **closure proposal** differs from an ongoing unresolved lifecycle appeal, which may remain pending; it does not assert an obligation is proven, or override the earlier lifecycle state machine.

Only the explicit trusted fixture status of objectively proven missed commitment after grace and appeal can enter the neutral segregated forfeiture pool, bounded by the reserved deposit. There is no redistribution in this experiment.

Finite accounting checks sum of role balances, principal/review/fee reserves, committed deposits, separated forfeiture pool and modeled fee sink against the initial sum; invalid inputs and insufficient balances fail without mutation. No real funds, custody, crypto signature validation, payment, valid human review or truth demonstrated. The signed-intent sibling remains an independent experiment; these matched amounts establish only arithmetic consistency.

Report SHA-256: `5c4271012177e39e0c74b89980b65f379deb2a3853b185fa170eafd29c7a1684`.

The repository adds a thirteenth integration test cross-checking the
independently regenerated signed-intent and finite-book aggregate report
values (not a cryptographic execution adapter). From this experiment,
`cargo test --locked --offline` includes that comparison.
