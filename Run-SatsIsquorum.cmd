@echo off
setlocal EnableExtensions DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
set "MODE=offline"
if /i "%~1"=="--wire" set "MODE=wire"
if /i "%~1"=="--help" goto :usage
if not "%~2"=="" goto :usageerror
if not "%~1"=="" if /i not "%~1"=="--offline" if /i not "%~1"=="--wire" goto :usageerror
where cargo >nul 2>nul || (
  echo STOP: Rust is required. Install the official Windows Rust toolchain from https://rustup.rs/ and retry.
  popd
  exit /b 1
)
for /f %%T in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMddTHHmmssfff"') do set "RUNID=%%T"
if not defined RUNID goto :fail
set "OUT=results\satsisquorum-%RUNID%"
if exist "%OUT%" goto :fail
mkdir "%OUT%" || goto :fail
set "OFFLINE=experiments\satsisquorum\Cargo.toml"
set "WIRE=experiments\satsisquorum-wire\Cargo.toml"
echo SatsIsquorum private synthetic laboratory - no public Nostr, Docker or real funds.
echo Fetching only locked public Rust dependencies if missing; no external relay endpoints.
cargo fetch --locked --manifest-path "%OFFLINE%" > "%OUT%\offline-fetch.log" 2>&1 || goto :fail
cargo fmt --manifest-path "%OFFLINE%" -- --check > "%OUT%\offline-fmt.log" 2>&1 || goto :fail
cargo test --locked --offline --manifest-path "%OFFLINE%" > "%OUT%\offline-tests.log" 2>&1 || goto :fail
cargo clippy --locked --offline --manifest-path "%OFFLINE%" --all-targets -- -D warnings > "%OUT%\offline-clippy.log" 2>&1 || goto :fail
cargo run --locked --offline --quiet --manifest-path "%OFFLINE%" > "%OUT%\offline-report.json" 2> "%OUT%\offline-run.log" || goto :fail
if /i "%MODE%"=="offline" goto :pass
echo Running explicit private localhost WebSocket test only.
cargo fetch --locked --manifest-path "%WIRE%" > "%OUT%\wire-fetch.log" 2>&1 || goto :fail
cargo fmt --manifest-path "%WIRE%" -- --check > "%OUT%\wire-fmt.log" 2>&1 || goto :fail
cargo test --locked --offline --manifest-path "%WIRE%" > "%OUT%\wire-tests.log" 2>&1 || goto :fail
cargo clippy --locked --offline --manifest-path "%WIRE%" --all-targets -- -D warnings > "%OUT%\wire-clippy.log" 2>&1 || goto :fail
cargo run --locked --offline --quiet --manifest-path "%WIRE%" > "%OUT%\wire-report.json" 2> "%OUT%\wire-run.log" || goto :fail
:pass
echo PASS: %MODE% research checks. Reports: %OUT%
popd
exit /b 0
:fail
echo STOP: a prerequisite or test failed. Preserve the logs in %OUT% and inspect before attempting anything else.
popd
exit /b 1
:usageerror
echo Invalid option. Use --offline or --wire only.
popd
exit /b 2
:usage
echo Run-SatsIsquorum.cmd [--offline ^| --wire]
echo   default / --offline: only synthetic Rust identities, case and channel models.
echo   --wire: also run the fixed private localhost WebSocket relay fixture.
echo   Native Core/LND and mining trials: see docs\satsisquorum-lab.md for WSL2 instructions.
popd
exit /b 0
