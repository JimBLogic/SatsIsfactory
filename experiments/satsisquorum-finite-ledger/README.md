# Finite stake balances — synthetic replay

The published 250-case trace is regenerated locally. This experiment replays
the trace against finite per-actor balances, compares 0/25/50/100% penalty and
three destinations (neutral hold, voter distribution, refund origin).
It only filters the original roster/votes for affordability; it does not
simulate behavioral adaptation, new selections, actual HTLCs or verdicts.

From the repository root, using the existing locked Rust toolchain:

```sh
cargo run --manifest-path experiments/satsisquorum/Cargo.toml --locked --offline --quiet > offline-report.json
cargo run --manifest-path experiments/satsisquorum-finite-ledger/Cargo.toml --locked --offline --quiet -- offline-report.json
SATSISQUORUM_OFFLINE_REPORT="$PWD/offline-report.json" cargo test --manifest-path experiments/satsisquorum-finite-ledger/Cargo.toml --locked --offline -- --include-ignored
```

The same CLI works with the offline report created by Run-SatsIsquorum.cmd.
Set the environment variable in the shell before running the replay test.
Four ordinary unit tests cover ledger invariants; the ignored integration
test must be explicitly enabled with a reproduced 250-case report.

[Recorded evidence](../../docs/evidence/satsisquorum-finite-ledger.json).
