# Contributing

Experiments and critical reviews are welcome. Keep every test local and
restricted to Bitcoin Regtest, fictional identities and fictional evidence.
Separate the intended hypothesis, exact setup, expected result and observed
result. Add negative tests when changing a trust boundary. No funding,
deployment, public payment rails or production integrations.

Run the [common guided offline test runner](experiments/satsisquorum-offline-runner/README.md) before proposing a SatsIsquorum change. Use `--check` to see prerequisites without starting a test and `--guided` for the manual recheck/continue flow. The same Rust runner serves Windows CMD and Linux Bash; Windows reproduction of this latest runner is pending. For changes to the earlier Rust-core transaction or Lightning path, also use the historical offline parity and isolated Regtest verification queue on a personal test setup. Preserve
existing independent evidence. Avoid logging secret material. Do not check
in generated results, wallet state, external credentials or third-party
source code. Validate permits and licenses before incorporating dependencies.

Use English for documentation, diagrams, code comments, user-facing prompts,
and new examples. Preserve existing wire identifiers, signed fixture bytes,
cryptographic domain separators, historical report values and third-party
attribution; language edits must not change the protocol or the evidence.
