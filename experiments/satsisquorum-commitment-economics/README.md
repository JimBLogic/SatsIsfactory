# Synthetic review commitment economics

This separate research fixture compares incentives for observable, documented review work. It does not infer dishonesty from a correct/incorrect subjective verdict, implement real authentication, solve any CAPTCHA, hold actual funds, or generate a real arbitration result.

```sh
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --release --locked --offline > report.json
```

1,152 deterministic sensitivity rows and five passing tests. Compact evidence: `summary.json` includes the full generated report SHA-256 `06c620ac08c74d2a86338cb7055809f272c2a030d54f3306514a7e9461821f92`; regenerate the report using the command above.

## Policy boundaries

- **Before commitment:** no reserved stake, free withdrawal and a second opportunity.
- **After explicit commitment:** completed observable workflow is eligible for the pre-agreed reward and stake return; incomplete unproven work earns no reward but does not forfeit stake.
- **Grace or appeal pending:** no penalty/reward decision; the modeled stake is temporarily held.
- **Appeal accepted:** stake returned, no reward for incomplete work.
- **Objectively proven missed commitment after grace/appeal:** only the reserved stake can be forfeited. This fixture assumes the state was established by external evidence; it does not verify that evidence.

An authenticated commitment and case/dossier-bound work receipt would be prerequisites before any real system. Checkpoint passing or casting a validly formatted vote alone does not demonstrate that a substantive human review occurred. An honest minority vote or subjective disagreement is never evidence of missed commitment.

## Exact utility

For individual reward R, stake S, modeled probability p of objectively completed review, q conditional probability of an objectively proven miss after grace and appeal given incomplete work, and expected time cost C per committed attempt:

```text
expected net = p·R − (1−p)·q·S − C
nonnegative utility when p ≥ (C + q·S)/(R + q·S)
```

The simulator represents probabilities in basis points and utility as an exact integer numerator over 100,000,000. It finds the lowest whole basis-point completion probability with nonnegative utility, or no solution if time cost exceeds the maximum reward. The three stake policies are 0%, 10%, and 100% of the individual reward.

Example: 50,000,000-sat experiment; seven primary jurors; 0.1% total reward budget; individual reward floor = 7,142 sats. Illustrative time cost 2,000 sats and conditional proven-miss probability 50%.

| Stake policy | Reserved sats | Expected net at 95% completion | Expected net at 75% completion | Expected net at 25% completion | Break-even completion |
|---|---:|---:|---:|---:|---:|
| None | 0 | 4,784.90 sats | 3,356.50 sats | −214.50 sats | 28.01% |
| 10% | 714 | 4,767.05 sats | 3,267.25 sats | −482.25 sats | 31.44% |
| 100% | 7,142 | 4,606.35 sats | 2,463.75 sats | −2,892.75 sats | 52.01% |

These are arithmetic results of chosen hypothetical parameters, **not inferred behavior**. More stake raises the participation threshold and can deter applicants who cannot afford liquidity, including honest reviewers. At a 10,000,000-sat principal, seven-juror individual reward is only 1,428 sats: a 2,000-sat time cost cannot break even even with perfect completion and no penalty. Excessive stake cannot fix a structurally insufficient reward.

## Suggested next experiment

Keep free pre-commitment withdrawal, compare the no-stake and bounded low-stake versions first, and measure objective completion/availability independently from verdict correctness. No claim is made that this model detects rubber-stamping or guarantees a useful deterrent. The modeled penalty does not accrue to participants or operator in this fixture; distribution and actual finite balances are separate research questions.
