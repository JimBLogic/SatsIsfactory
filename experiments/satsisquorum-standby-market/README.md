# B1 — Synthetic standby market and sponsor splits

Standalone local Rust research fixture; no real Nostr accounts, identity
verification, wallets, funds, payment authorization or networking. Does not
change any earlier A-series contracts or the on-chain settlement code.

Scenario: a fixed offer of 250 sats for verified lightweight availability
and 6,000 sats total for a valid, timely completed review. A separately
agreed 1,500-sat **synthetic partial-review** credit is tested, inclusive
of the minimum. Select 7 or 10 primaries plus exactly two reserves from
a canonical, seeded shuffled pool. An unfilled offer is not funded or paid.
A buyer's affirmative fixture acceptance incurs availability credits only.
On dispute, require complete evidence and enough timely responders before
freezing exactly 7 or 10 seats. Missing evidence, insufficient availability,
inconclusive or non-matching votes never imply guilt or a principal decision.
No active roster substitution after freeze. Only modeled entitlements.

Conservative reserve: all 9/12 selected ×6,000. The tighter bound of 42,500
or 60,500 is reachable when the fixed roster and at most 7/10 full review
completions apply. Principal never changes. Buyer/seller sponsorship is
independent of selection and results; test 0/33.33/50/100% buyer shares
with integer floor to buyer and remainder to seller, exactly conserved.
The alternative slider profiles are **quote-only** arithmetic, not revised
ledger terms.

## Windows CMD and Linux reproduction

From repository root, install [official Rust](https://rustup.rs/) and the
pinned toolchain, then:

```text
cd experiments/satsisquorum-standby-market
cargo fetch --locked
cargo fmt --check
cargo test --locked --offline
cargo test --release --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --release --locked --offline -- run "b1 example"
cargo run --release --locked --offline -- verify "b1 example"
```

Choose a **fresh output directory**. The first run writes `cases.jsonl`
(8,000 fictional case records, approximately 12 MB) and `report.json`.
The verification command reconstructs seeded trajectories and independently
checks the integer arithmetic and aggregate consistency; it does not
authenticate an external historical log or prove that real people
participated. No actual payments are made on either command. Existing
directories, a modified disposable log and inconsistent records refuse;
the integration test compares two independently launched runs byte-for-byte.

Linux and native Windows verified. [Results and assumptions](../../docs/standby-market-b1.md).

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).
