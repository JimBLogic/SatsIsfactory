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
Linux 8/8 per profile. Windows pending, included in the unified Windows
session queue. This is not integrated into a payment path.
