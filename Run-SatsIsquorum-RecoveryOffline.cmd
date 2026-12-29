@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "RUSTUP_AUTO_INSTALL=0"
set "CARGO_NET_OFFLINE=true"
set "CARGO_TERM_COLOR=never"
if not "%~2"=="" goto :invalid
if /I "%~1"=="--help" goto :usage
if /I "%~1"=="--check" goto :check
if /I "%~1"=="--guided" goto :guided
if not "%~1"=="" goto :invalid
call :required || exit /b 1
:run
rustup run 1.100.1 cargo run --locked --offline --quiet --manifest-path "%~dp0experiments\satsisquorum-recovery-runner\Cargo.toml"
exit /b %ERRORLEVEL%

:required
where rustup >nul 2>nul || goto :prerequisite
rustup run 1.100.1 cargo --version || goto :prerequisite
rustup run 1.100.1 rustc --version || goto :prerequisite
rustup run 1.100.1 cargo fmt --version || goto :prerequisite
rustup run 1.100.1 cargo clippy --version || goto :prerequisite
for %%S in (satsisquorum-fair-queue satsisquorum-payment-observation satsisquorum-recovery-runner) do (
    if not exist "%~dp0experiments\%%S\Cargo.toml" goto :missing
    if not exist "%~dp0experiments\%%S\Cargo.lock" goto :missing
)
echo PASS: required tools and manifests. The compiler/linker will be verified by the offline suite.
exit /b 0

:missing
echo MISSING: complete candidate checkout.
exit /b 1

:prerequisite
echo MISSING: Rustup and pinned Rust 1.100.1 with rustfmt/clippy are required.
echo Official installer: https://rustup.rs/
echo Install manually from a connected terminal:
echo rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
echo Native C++ compiler and Windows SDK: https://visualstudio.microsoft.com/visual-cpp-build-tools/
echo No automatic downloads.
exit /b 1

:check
call :required
exit /b %ERRORLEVEL%

:guided
call :required
if not errorlevel 1 goto :guidedready
echo No install will be performed. Complete setup in another terminal; reopen if PATH changes.
choice /C YN /N /M "Recheck once? [Y/N] "
if errorlevel 2 exit /b 1
if not errorlevel 1 exit /b 1
call :required || exit /b 1
:guidedready
echo Only B6/F1; no payments. Old reports are not modified.
choice /C YN /N /M "Run offline tests now? [Y/N] "
if errorlevel 2 exit /b 1
if not errorlevel 1 exit /b 1
goto :run

:invalid
call :showusage
exit /b 2

:usage
call :showusage
exit /b 0

:showusage
echo Run-SatsIsquorum-RecoveryOffline.cmd [--check ^| --guided ^| --help]
echo   --check   Report required tools only; do not run tests.
echo   --guided  Check prerequisites, allow one manual recheck, confirm before running.
echo   No options: run only the new B6/F1 offline checkpoints.
echo No Docker, network-dependent runners, historical suites, payments or automatic installs.
exit /b 0
