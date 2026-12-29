# F1 synthetic acknowledgement observation

Offline research only. No dependencies except the standard library, no
network, transaction, actual payment, credentials or retry authority.
Run only the synthetic model in this crate:

```text
cargo +1.100.1 fmt --check
cargo +1.100.1 test --locked --offline -- --nocapture
cargo +1.100.1 clippy --locked --offline --all-targets -- -D warnings
cargo +1.100.1 test --release --locked --offline -- --nocapture
```

[Policy, evidence and limitations](../../docs/payment-observation-f1.md).
The F1b snapshot preserves an immutable synthetic plan, keeps omitted seats
reserved, and retains previously confirmed amounts and sticky review flags.
The original raw subset helper is not a complete-plan budget assertion.
F1c additionally re-folds a bounded sequence of recorded observation batches
from an independently supplied complete plan and expected count per round.
Missing or extra rounds, count mismatches, noncontiguous sequences and
invalid updates fail closed without returning a partial snapshot. The model
does not authenticate the log, prove durable storage, detect a wholly replaced
log/envelope or establish any authority after a real process restart.
Windows pending, included in the unified Windows
session queue. This is not integrated into a payment path.
