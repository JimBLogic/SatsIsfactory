# Contributing

Start with the [offline-first guide](docs/start-here.md), [evidence map](docs/evidence-map.md) and [current frontier](docs/history/README.md#current-frontier). Choose one bounded unresolved hypothesis; do not rerun an unchanged payment scenario.

Experiments and critical reviews are welcome. Keep every test local and
restricted to Bitcoin Regtest, fictional identities and fictional evidence.
Separate the intended hypothesis, exact setup, expected result and observed
result. Add negative tests when changing a trust boundary. No funding,
deployment, public payment rails or production integrations.

Run the [common guided offline test runner](experiments/satsisquorum-offline-runner/README.md) before proposing a SatsIsquorum change. Use `--check` to see prerequisites without starting a test and `--guided` for the manual recheck/continue flow. The same Rust runner serves Windows CMD and Linux Bash; Linux and Windows 11 both passed 42/42 steps; Windows reproduced on 25 December; see the [dated evidence](docs/windows-verification-2026-12-25.md). For changes to the earlier Rust-core transaction or Lightning path, also use the historical offline parity and isolated Regtest verification queue on a personal test setup. Preserve
existing independent evidence. Avoid logging secret material. Do not check
in generated results, wallet state, external credentials or third-party
source code. Validate permits and licenses before incorporating dependencies.

Use English for documentation, diagrams, code comments, user-facing prompts,
and new examples. Preserve existing wire identifiers, signed fixture bytes,
cryptographic domain separators, historical report values and third-party
attribution; language edits must not change the protocol or the evidence.

## Choose a first contribution

| If you are interested in… | A bounded starting task | Acceptance evidence |
|---|---|---|
| Documentation / UX | Explain one confusing concept or improve a diagram | Correct source link, clear legend/alt text, small-screen readability and unchanged claims |
| Research / economics | Review one calculation or assumption in the [evidence map](docs/evidence-map.md) | Show the input, formula, result and limitations; no need to run nodes |
| Rust / reproducibility | Independently reproduce a documented offline fixture | Exact revision, platform, locked toolchain, expected and observed result, sanitized report |
| Protocol review | Evaluate the reasoning behind an unresolved design question from the [frontier](docs/history/README.md#current-frontier) | References to the upstream specifications, explicit trust assumptions and a safe proposed verification gate |

Check the [existing issues](https://github.com/JimBLogic/SatsIsfactory/issues) and open a [focused issue](https://github.com/JimBLogic/SatsIsfactory/issues/new/choose) for nontrivial changes. Security-sensitive details must follow [SECURITY.md](SECURITY.md), not public issues. These starter tasks do not require funding or running a payment.

## From proposal to merge

1. Describe the hypothesis or problem, scope and acceptance condition first. Changes to money, protocol assumptions, evidence or recovery require an explicit design rationale.
2. Fork or branch from the current revision; keep each PR to one coherent change. Separate formatting-only edits from behavior changes.
3. Run only the applicable local verification. State skipped checks and why. A documentation-only PR can report link/visual checks without pretending the suite ran.
4. Use the PR checklist to connect the change to evidence. Review the diff, licensing and output sanitization. Authors remain responsible for understanding and explaining their contributions, including AI-assisted changes.
5. Record review feedback honestly. A maintainer's own readback is not independent peer review. Never treat a merge as a certification or authorization to transact.

Use the [community conduct guide](CODE_OF_CONDUCT.md) and [glossary](GLOSSARY.md). Maintain the chronological [research history](docs/history/README.md) instead of copying claims into a second changelog.

## Visual learning is part of milestone completion

- When a verified breakthrough changes a workflow, a numerical result, a
  limitation, or the next research gate, review the affected diagrams,
  nearby explanations, README navigation and presentation snapshot.
- Update relevant current-state visuals in the same milestone PR. If a complex
  concept has no useful diagram, add one next to the explanation. If nothing
  visual changes, record "Visual review: unchanged" with a brief reason.
- Distinguish actual Regtest, local wire, offline fixtures, conceptual designs
  and pending work. Link each new or revised graphic to exact versioned
  evidence and scope. Never combine unrelated experiment counts or imply a
  previously unverified platform or settlement has passed.
- Preserve historical graphics and dated reports; if superseded, label and
  link to the current view instead of rewriting their evidence. Refresh the
  clickable presentation when the verified high-level story changes; keep
  the previous dated snapshot available.
- Check the rendered result (including small-screen legibility or a zoom
  path), descriptive alt text, relative links and numerical reconciliation.
  Record the visual review in the [milestone entry](docs/history/template.md)
  and follow the [diagram maintenance guide](assets/diagrams/README.md).
