# Next Windows session — ordered, cumulative verification

**Do not run anything until you have access to your PC.** This queue is
additive: run the latest verified candidate once, check each result, and stop
on failure. Do not replay old successful or uncertain Regtest payouts.

## 0. Obtain the exact candidate once

Use [reviewed candidate `246ba477`](https://github.com/JimBLogic/SatsIsfactory/tree/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b) ([ZIP](https://github.com/JimBLogic/SatsIsfactory/archive/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b.zip)) from [draft PR #48](https://github.com/JimBLogic/SatsIsfactory/pull/48),
branch `research/b6-interruption-20261229`. Use the exact reviewed head SHA
from the accompanying checkpoint update; the branch can change. Copy the full
40-character commit SHA into the variable below before running. A mismatch
is a stop, not permission to silently use newer code. The new clone checks
out that exact reviewed commit even if the draft branch advances later. Keep the existing
`sats-b5` folder, all reports and journals intact.

```powershell
$expected = 'PASTE_EXACT_REVIEWED_COMMIT_SHA'
if ($expected -notmatch '^[0-9a-f]{40}$') { throw 'Enter the reviewed commit SHA' }
$repo = Join-Path $HOME ("sats-recovery-" + $expected.Substring(0,8))
if (Test-Path $repo) { throw 'Use a fresh short folder; preserve previous results' }
git clone --branch research/b6-interruption-20261229 --single-branch https://github.com/JimBLogic/SatsIsfactory.git $repo
if ($LASTEXITCODE -ne 0) { throw 'Clone failed; do not overwrite existing folder' }
Set-Location $repo
git checkout --detach $expected
if ($LASTEXITCODE -ne 0) { throw 'Reviewed commit not available; stop' }
$actual = (git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $actual -ne $expected) { throw 'Candidate revision differs; stop and confirm' }
```

If Git is unavailable, download the **commit-specific ZIP** from the PR's
reviewed commit (not the moving branch archive), extract once into a short
new directory, and set `$repo = (Get-Location).Path` from the actual
extracted repository root. Record the downloaded SHA manually; a ZIP has no
Git identity metadata. All commands below use the actual root, not a
hardcoded ZIP folder.

## 1. B6 + B6b + B6c + B6d and F1 + F1b + F1c (ready, offline)

One narrow runner now executes both dependency-free crates, with fresh logs
and no historical suites, real payments, Docker, Python or dependency
downloads. If the required Rust tools are missing, use the
[official Rust installation guide](https://rustup.rs/) and existing MSVC
tools, then check again. No automatic installation.

```powershell
Set-Location $repo
& .\Run-SatsIsquorum-RecoveryOffline.cmd --check
if ($LASTEXITCODE -ne 0) { throw 'Prerequisites missing; stop' }
& .\Run-SatsIsquorum-RecoveryOffline.cmd --guided
if ($LASTEXITCODE -ne 0) { throw 'Recovery verification failed; preserve report' }
```

Expected reference (Linux): **8/8 runner stages**, B6 **39** top-level tests
per debug/release profile (32 library, 5 local registry integration, 2
readback CLI), F1 **22** per profile. Nested child output is not counted again.
The log folder is printed at runtime. Share its `run.tsv`, `source.txt`,
`toolchain.txt`, and stage output logs. An absent COMPLETE marker or an error
is not a successful run. A compile or test stage can be quiet because stdout
and stderr are written to its own files. Do not start a second concurrent
runner to check progress; inspect the latest log and process state. If you
stop the offline launcher, keep its incomplete report. Do not repeat an
earlier successful payout.

[Runner and output format](../experiments/satsisquorum-recovery-runner/README.md)
· [B6](fair-queue-b6.md) · [B6b](fair-queue-b6b.md) · [B6c](fair-queue-b6c.md)
· [B6d](fair-queue-b6d.md) · [F1](payment-observation-f1.md)
· [F1b](payment-observation-f1b.md) · [F1c](payment-observation-f1c.md).

The optional [B6e Linux OS write-limit test](fair-queue-b6e.md) is not part
of the native Windows queue. It already passed in its own Linux fixture.

## 2. N02-D signed referral (ready, offline)

Run the new case-binding regression separately, using the same root. It
does not run the old common suite or a Regtest payout. The locked dependency
cache is needed; if missing, read the error and prepare it explicitly with
`cargo +1.100.1 fetch --locked --manifest-path $m` while connected to the
network. Do not remove the offline flags from the later tests.

```powershell
Set-Location $repo
$m = 'experiments/satsisquorum-case-binding/Cargo.toml'
$log = Join-Path $repo ("results\n02d-windows-" + (Get-Date -Format yyyyMMdd-HHmmss))
New-Item -ItemType Directory -Path $log -ErrorAction Stop | Out-Null
cargo +1.100.1 fmt --check --manifest-path $m 2>&1 | Tee-Object "$log\fmt.log"
if ($LASTEXITCODE -ne 0) { throw 'Format failed' }
cargo +1.100.1 test --locked --offline --all-targets --manifest-path $m 2>&1 | Tee-Object "$log\debug.log"
if ($LASTEXITCODE -ne 0) { throw 'Tests failed; stop and preserve logs' }
cargo +1.100.1 clippy --locked --offline --all-targets --manifest-path $m -- -D warnings 2>&1 | Tee-Object "$log\clippy.log"
if ($LASTEXITCODE -ne 0) { throw 'Clippy failed' }
cargo +1.100.1 test --release --locked --offline --all-targets --manifest-path $m 2>&1 | Tee-Object "$log\release.log"
if ($LASTEXITCODE -ne 0) { throw 'Release failed' }
Write-Host "Reports: $log"
```

Expected 10 passed per profile and one intentionally ignored test requiring
the original private N01 run. It is not a failure or a task to rerun.
[N02-D scope](satsisquorum-n02d-referral-gate.md).

## 3. Native report reader regressions (ready, offline Python)

This is a new bounded saved-report/policy test suite, not a payment run. It
needs Python 3.12 and no other packages, Docker or prior reports.

```powershell
Set-Location $repo
$log = Join-Path $repo ("results\native-report-readers-" + (Get-Date -Format yyyyMMdd-HHmmss))
New-Item -ItemType Directory -Path $log -ErrorAction Stop | Out-Null
Set-Location experiments\satsisquorum-native
py -3.12 -m unittest -v test_readback_fault.py test_fault_b_policy.py test_readback_fault_b.py test_fault_c_policy.py test_fault_d_policy.py 2>&1 | Tee-Object "$log\tests.log"
if ($LASTEXITCODE -ne 0) { throw 'Report-reader regression failed; stop' }
Set-Location $repo
```

Expected 13 + 12 + 21 + 18 + 12 = **76** test functions, no network requests or
payment execution. [F2b schema gate](native-f2b-saved-report-schema.md) ·
[F2c](payment-fault-readback-f2c.md) · [F2d](payment-fault-readback-f2d.md). The command records a fresh log; do not attach previous private node data.

## 4. F2c/F2d planned maintenance and quiescent crash — optional native WSL2 (Linux verified)

After steps 1–3 pass, the distinct [F2c fresh planned-drain case](payment-fault-readback-f2c.md#reproduce-safely-linux-or-wsl2) may be reproduced in a new private WSL2 working directory, never in the old payment directories. Use the pinned binaries, preflight and exact readback in that guide. This is not a native Windows/Docker execution. Then, only as a **separate** new working directory and attempt, the [F2d quiescent-crash case](payment-fault-readback-f2d.md#reproduce-safely-linux-or-wsl2) can be reproduced. It terminates only its own disposable Regtest sender process after a confirmed drain. Never run this against the earlier F2c data or any real wallet.

## 5. Independent authority / explicit reconciliation (not ready)

No command until an authenticated and versioned continuation policy is
designed and tested in Linux. B6b is a detached local copy, not permission to
move ownership or unlock the original.

## 6. N02 / N03 — new integrated Regtest cases (not ready)

N02: inconclusive or no-quorum case, pre-agreed referral/recovery, no
unsupported principal disposition and exact independently verified earned
review credits. N03: separate 7/10 case. Do not repeat historical Phase 5
settlement or previous N01. Await an isolated runnable Linux-tested candidate
and unique attempt/report location before Windows execution.

## 7. Other funded continuity and Windows adapters (pending)

[F2](payment-fault-readback-f2.md) is a real negative Linux Regtest result.
Do not repeat the stopped attempt or treat its reserved amount as available.
[F2b](payment-fault-readback-f2b.md) separates matching endpoint histories
from transport readiness and also stopped conservatively. Do not retry these
existing cases. F2c/F2d are the verified narrow candidates above. Unexpected in-flight interruption, backup and native Windows/Docker recovery remain pending.

N01 Windows/Docker adapter; original idle/archived reports read-only if
available; a separate fresh funded-state continuity scenario. Docker30 and
mining500 runtime require resource preflight. Existing WSL2 20/30 results,
500 coinbases, and Docker20 empty continuity remain valid; never repeat just
to fill this queue. See the [complete verification queue](verification-queue.md).

This file is the next-session entry point. Append subsequent verified
candidates here in dependency order. Do not introduce unconditional payment
retries, deletes, public relays, production keys or mainnet.
