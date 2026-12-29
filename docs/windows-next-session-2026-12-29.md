# Next Windows session — ordered, cumulative verification

**Do not run anything until you have access to your PC.** This queue is additive:
run the newest compatible candidate once, check each result, and stop on a
failure. Earlier successful Windows runs and Regtest payouts must never be
replayed merely because documentation changed.

## 1. B6 + B6b — same offline Rust crate (ready)

Source: [PR #48 research branch](https://github.com/JimBLogic/SatsIsfactory/pull/48),
branch `research/b6-interruption-20261229`. Use a **new short directory**;
do not overwrite the old `sats-b5` folder. This branch is a research candidate,
not the main release. [B6](fair-queue-b6.md) · [B6b](fair-queue-b6b.md).

If Git is installed, open PowerShell:

```powershell
git clone --branch research/b6-interruption-20261229 --single-branch https://github.com/JimBLogic/SatsIsfactory.git "$HOME\sats-b6"
if ($LASTEXITCODE -ne 0) { throw 'Clone failed; do not overwrite existing folder' }
Set-Location "$HOME\sats-b6"
git rev-parse HEAD
cargo +1.100.1 --version
Set-Location experiments\satsisquorum-fair-queue
$log = Join-Path (Get-Location) ("windows-b6-" + (Get-Date -Format yyyyMMdd-HHmmss))
New-Item -ItemType Directory -Path $log -ErrorAction Stop | Out-Null
cargo +1.100.1 fmt --check 2>&1 | Tee-Object "$log\fmt.log"
if ($LASTEXITCODE -ne 0) { throw 'Format check failed' }
cargo +1.100.1 test --locked --offline -- --nocapture 2>&1 | Tee-Object "$log\debug.log"
if ($LASTEXITCODE -ne 0) { throw 'Debug tests failed; stop here' }
cargo +1.100.1 clippy --locked --offline --all-targets -- -D warnings 2>&1 | Tee-Object "$log\clippy.log"
if ($LASTEXITCODE -ne 0) { throw 'Clippy failed; stop here' }
cargo +1.100.1 test --release --locked --offline -- --nocapture 2>&1 | Tee-Object "$log\release.log"
if ($LASTEXITCODE -ne 0) { throw 'Release tests failed; stop here' }
Write-Host "Reports: $log"
```

If Git is unavailable, download the [candidate ZIP](https://github.com/JimBLogic/SatsIsfactory/archive/refs/heads/research/b6-interruption-20261229.zip)
and extract into a fresh short folder; start at the Rust version check in the
extracted root. Record the branch snapshot/commit from the PR. If Rust
1.100.1 is missing, use the [official Rust installation guide](https://rustup.rs/)
and existing MSVC tools; rerun the prerequisites check first. No dependencies
beyond the Rust standard library, no Docker, Python or payment access needed.

Expected Linux reference: 30 top-level tests per build profile (24 library,
4 existing local registry integration, 2 CLI; nested child output is not
added again). Four B6 interruption lines plus B6b detached child credit-free
reservation checks and a pending-copy refusal in each profile. Race winners
may differ. Share the log files and commit, not old journals or private
wallet material. All tests are in fresh temporary synthetic directories.

## 2. B6c — independent authority / explicit reconciliation (not ready)

No command until an authenticated and versioned continuation policy is
designed and tested in Linux. B6b is a detached local copy, not permission to
move ownership or unlock the original.

## 3. N02 / N03 — new integrated Regtest cases (not ready)

N02: inconclusive or no-quorum case, pre-agreed referral/recovery, no
unsupported principal disposition and exact independently verified earned
review credits. N03: separate 7/10 case. Do not repeat historical Phase 5
settlement or previous N01. Await an isolated runnable Linux-tested candidate
and unique attempt/report location before Windows execution.

## 4. Native Windows/Docker portability and funded-state continuity (pending)

N01 Windows/Docker adapter; original idle/archived reports read-only if
available; a separate fresh funded-state continuity scenario. Docker30 and
mining500 runtime require resource preflight. Existing WSL2 20/30 results,
500 coinbases, and Docker20 empty continuity remain valid; never repeat just
to fill this queue. See the [complete verification queue](verification-queue.md).

This file is the next-session entry point. Append subsequent verified
candidates here in dependency order. Do not introduce unconditional payment
retries, deletes, public relays, production keys or mainnet.
