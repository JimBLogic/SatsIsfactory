# SatsIsquorum synthetic fairness sensitivity

This separate research fixture compares monetary policy assumptions while holding generated case inputs fixed. No CAPTCHA service, identity, network, Bitcoin/Lightning balance, signed vote, verdict, or payment is used.

```sh
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --release --locked --offline > report.json
```

Four deterministic seeds, 250 sequential cases per seed, three illustrative human checkpoint pass-rate assumptions (99%, 95%, 90%), three policies, 36 aggregate rows. One trajectory is correlated: a failure can affect later eligibility. The 9,000 evaluations are not independent real-world events. Participant labels, attendance, checkpoint outcomes and modeled cast events are synthetic assumptions, not measured characteristics.

- **Forfeit + pause:** after a second failed checkpoint within an application, a modeled stake moves from the applicant into a penalty pool, and eligibility pauses for 144 logical blocks.
- **Refund + pause:** the same checkpoint and pause behavior, but the stake is released/refunded.
- **Refund/no pause baseline:** modeled stake is released and no eligibility pause is imposed; this is a comparison baseline, **not** a security recommendation.

The first two variants have identical eligibility mechanics by definition; common generated inputs ensure their participation outcomes can be compared without sampling drift. Their monetary loss difference is therefore a policy consequence under the given assumptions, not evidence that a real CAPTCHA system or a real jury would behave this way.

| Human illustrative pass probability | Modeled human-labeled second failures | Human-labeled forfeits, forfeit + pause | Human-labeled forfeits, refund + pause | Modeled cast quorum cases (both pause policies) |
|---:|---:|---:|---:|---:|
| 99% | 42 | 24,840 sats | 0 sats | 997/1,000 |
| 95% | 786 | 502,574 sats | 0 sats | 997/1,000 |
| 90% | 2,490 | 1,553,064 sats | 0 sats | 997/1,000 |

All three rates yielded three no-quorum cases per paused-policy group and no naturally occurring zero-voter case. A forced zero-voter test verifies classification and complete refund under the refund+pause policy. The tests also check stake accounting, withdrawal on first failure and second failure after a retry, identical eligibility results for both paused policies, and reproducibility.

This fixture deliberately does **not** decide who should receive the penalty pool, prove truthful behavior, quantify real Sybil/collusion risk, or optimize an offensive workflow. Monetary redistribution and bounded balance settlement are separate research questions. A 144-block pause is not necessarily 24 hours of wall-clock time.

**Research implication:** no proof supports treating simulated challenge failure as financial guilt. Under these assumptions, removing forfeiture avoids human-labeled losses without changing the modeled eligibility restrictions. Real policy design needs empirical measurements and independent review, plus explicit signed case evidence; this result is not a production safety guarantee.
