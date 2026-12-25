# SatsIsquorum common offline test runner

One Rust orchestrator; two thin platform launchers. Both use the same eight locked crates, signed-receipt and signed-intent fixtures, freshly generated local 250-case replay, and exact independent-report arithmetic cross-check.

## Start here

[![Windows CMD and Linux or WSL2 wrappers lead to a guided setup and the same locked suite. Linux and Windows verified.](../../assets/diagrams/learn-06-runner-n01.svg)](../../assets/diagrams/learn-06-runner-n01.svg)

*The common runner is offline; Python/Docker/WSL are optional for other paths. Select the diagram to zoom.*

From the repository root:

**Windows CMD**
```cmd
Run-SatsIsquorum-AllOffline.cmd --check
Run-SatsIsquorum-AllOffline.cmd
```

**Linux or WSL2 (inside its Linux terminal)**
```bash
./Run-SatsIsquorum-AllOffline.sh --check
./Run-SatsIsquorum-AllOffline.sh
```

For a guided, interactive check, use `--guided` instead. It prints missing tools and official sources, lets you install them personally outside the launcher, and offers one recheck. After successful recheck, press Enter to run the same offline tests, or Ctrl+C to stop. With ordinary `--check` or no option, there are no prompts. The launcher installs nothing. If PATH changes during installation, close and reopen the terminal and run the check again.

## Required tools and explicit first-time preparation

**Windows:** extract or clone into a short checkout path (for example `%USERPROFILE%\\sats`). Nested ZIP names can exceed MSVC's path limit and fail linking with LNK1104. Preserve old results and journals. The first dependency fetch is explicit, never an offline-runner fallback.

1. Install Rustup from [Rust's official installer instructions](https://rust-lang.org/tools/install/) / [Rustup](https://rustup.rs/). In a connected terminal, **manually** install the pinned toolchain and components:
   ```text
   rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
   ```
   The launcher uses `rustup run 1.100.1`, disables Rustup automatic installation, and enables Cargo offline mode. It never silently installs or upgrades software.
2. On native Windows, the cryptographic dependency build needs the MSVC C++ compiler, linker and Windows SDK: official [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/). On Linux/WSL, install the distribution's C compiler and linker using its trusted package manager if the compiler is missing. Command presence is not a successful build; the suite is the actual test.
3. **Only if you choose to prepare dependencies online**, inspect the repository's lockfiles, then fetch the locked packages once. This explicit prerequisite step contacts Cargo's configured package sources; it is not run by either launcher. In Windows CMD from the repository root:
   ```cmd
   for %S in (satsisquorum-offline-runner satsisquorum satsisquorum-fair-policy satsisquorum-finite-ledger satsisquorum-commitment-economics satsisquorum-review-lifecycle satsisquorum-outage satsisquorum-settlement-boundary satsisquorum-case-binding) do cargo +1.100.1 fetch --locked --manifest-path "experiments\%S\Cargo.toml"
   ```
   In Bash:
   ```bash
   for s in satsisquorum-offline-runner satsisquorum satsisquorum-fair-policy satsisquorum-finite-ledger satsisquorum-commitment-economics satsisquorum-review-lifecycle satsisquorum-outage satsisquorum-settlement-boundary satsisquorum-case-binding; do
     cargo +1.100.1 fetch --locked --manifest-path "experiments/$s/Cargo.toml" || break
   done
   ```
   The suite itself uses `--locked --offline` throughout dependency-resolving commands. Missing cached packages cause a stop, never an online fallback. A cache/toolchain failure before the Rust runner starts is shown in the terminal; no per-run report exists yet.

## Optional prerequisites (other paths only)

Python/pip, Docker, and WSL are **not required** for common offline Rust tests.

- Historical Python harnesses require Python 3.12 where stated: [Python downloads](https://www.python.org/downloads/), [Windows guide](https://docs.python.org/3.12/using/windows.html), [pip installation](https://pip.pypa.io/en/stable/installation/). Python 3.12 is in its security-only phase; this does not imply newly published binary installers for every patch. After manually installing a suitable interpreter, check its version and pip in your own terminal (`py -3.12 --version` and `py -3.12 -m pip --version` on Windows; corresponding `python3.12` commands on Linux). Windows prerequisite checks detect commands without launching Store aliases or accidentally starting an installer.
- Optional WSL2 native node research path: [Microsoft WSL installation](https://learn.microsoft.com/windows/wsl/install). The common Bash suite can also run inside WSL2 using its own Rust installation/cache; WSL is not used by the native Windows launcher. Windows checks do not start a distribution; a present WSL command is not proof of working WSL2.
- Historical container path only: [Docker Desktop Windows](https://docs.docker.com/desktop/setup/install/windows-install/) or [Docker Engine Linux](https://docs.docker.com/engine/install/). A Docker CLI check does not contact the daemon or start containers.

## Included work

All eight suites receive formatting check, locked/offline tests of all targets, and locked/offline Clippy with warnings denied:
- SatsIsquorum main crate, signed review receipt and settlement-intent bins (local synthetic signing fixtures).
- Fairness sensitivity, finite ledger, commitment economics, review lifecycle, outage, settlement accounting boundary.
- Case-binding nominal and referral fixtures; no actual native settlement by the offline runner.
- Generate fresh main offline JSON, run the finite-ledger replay test explicitly using that local path, and generate finite-ledger report with the same input.
- Compare exact signed-intent versus independent settlement-ledger report amounts; no-quorum principal guard must hold:
  - 50m/7 full: 49,994 credited, 6 unused.
  - 50m/7 four completed: 28,568 credited, 21,432 unused.
  - 100m/10 full: 100,000 credited, 0 unused.

This is **arithmetic comparison between independent fixtures**, not a combined cryptographic or financial settlement proof.

## Historical SatsIsfactory core parity (separate)

This launcher covers the eight current **SatsIsquorum** research suites, not every historical repository test. The separate historical Rust-core/Python parity harness is `Run-SatsIsfactory-Rust.cmd` on native Windows. On Linux, if deliberately testing that historical path, create a Python 3.12 virtual environment, install the pinned historical requirements, then invoke its script:

```bash
python3.12 -m venv .venv
.venv/bin/python -m pip install --only-binary=:all: -r requirements-commerce.txt
.venv/bin/python -m pip check
.venv/bin/python scripts/run_rust_parity.py
```

That historical path may fetch required locked dependencies if missing; the pip command also intentionally contacts its package source. It is not executed by the common strict-offline runner. For a direct Rust-only test using an already prepared cache, `cargo +1.100.1 test --locked --offline --manifest-path rust-core/Cargo.toml` is separate and does not establish Python parity or native Bitcoin/LND integration. Historical Docker/Regtest or native node tests have their own instructions, prerequisites and explicit scope.

## Logs and boundaries

Each started run creates a unique `results/satsisquorum-all-offline-<timestamp>-<pid>/` folder, or an explicitly configured output root (`--output-root PATH`). `run-summary.json` records platform/toolchain, steps, pass/fail, and skipped native/network paths; `run.log` records progress, and child commands have separate logs/JSON reports. Keep failed-run logs; do not retry blindly or share them without review. The development/test-only `--repo-root PATH` points at a different checkout containing the same locked manifests.

The runner does not call GitHub Actions, Docker, a public relay, Bitcoin Core, LND, native network tests, or the external-input mined-readback runtime. The mined-readback binary is compiled/tested with all targets; real native Regtest/LND integration is separate, as is private wire runtime. No actual funds, real users, or payment authorization. Cargo offline mode governs dependency fetching; it is not an OS-level network sandbox for arbitrary modified code. Run only a trusted checkout. Linux and native Windows 11 launch and compilation are verified (42/42 steps each). [Windows evidence](../../docs/windows-verification-2026-12-25.md).

The N01 eighth suite checks nominal and referral case fixtures offline; no native execution or private recorded artifact test is run by default. [Linux N01 evidence: 42/42 steps, 106 suite tests and 3 runner tests](../../docs/evidence/satsisquorum-common-offline-n01-linux.json).
