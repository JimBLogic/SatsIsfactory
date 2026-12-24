# Finite stake availability and correlated disruptions — offline only

```sh
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --locked --offline --quiet > report.json
```

This experiment compares paired independent and common-shock fixtures with
eight seeds, 250 sequential cases each, 5/7 and 7/10, initial finite budgets
of 1,000 or 10,000 sats per participant, and 0/25/50% bounded penalties for
abstract, assumed objectively proven missed commitments. 192 comparisons,
48,000 case evaluations; not independent trials or real arbitration.

Common-shock probability is an illustrative 12%, affecting one of five static
groups. Missing or technically uncertain evidence pauses a case. Early
withdrawals and uncertainty refund deposits; if a late technical uncertainty
could affect quorum, the entire case pauses and deposits are refunded.
A modeled completed review earns reward credit independent of quorum; the
report contrasts this external reward liability with a quorum-only control.
The liability is not paid or minted by this finite stake ledger. The model
does not authenticate actual evidence, simulate actual CAPTCHA, resolve a
dispute, model endogenous behavior, replace unavailable panelists, or pay
any real funds. The receipt and lifecycle experiments are separate.

[Compact result and SHA-256 of reproducible full report](../../docs/evidence/satsisquorum-outage-summary.json).
