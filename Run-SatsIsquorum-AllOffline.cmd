@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "RUSTUP_AUTO_INSTALL=0"
set "CARGO_NET_OFFLINE=true"
if /I "%~1"=="--help" goto :usage
if /I "%~1"=="--check" goto :check
if /I "%~1"=="--guided" goto :guided
call :required || exit /b 1
rustup run 1.100.1 cargo run --locked --offline --quiet --manifest-path "%~dp0experiments\satsisquorum-offline-runner\Cargo.toml" -- %*
exit /b %ERRORLEVEL%

:required
where rustup >nul 2>nul || goto :prerequisite
where cargo >nul 2>nul || goto :prerequisite
rustup run 1.100.1 cargo --version || goto :prerequisite
rustup run 1.100.1 cargo fmt --version || goto :prerequisite
rustup run 1.100.1 cargo clippy --version || goto :prerequisite
echo PASS: required Rust tools installed. Dependency cache and compiler are checked by the offline suite.
exit /b 0

:prerequisite
echo MISSING: Rustup and pinned Rust 1.100.1 with rustfmt/clippy are required.
echo Official installer: https://rustup.rs/
echo Install manually from a connected terminal:
echo rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
echo Native C++ compiler and Windows SDK: https://visualstudio.microsoft.com/visual-cpp-build-tools/
echo No automatic downloads.
exit /b 1

:optional
echo Optional historical paths only ^(do not block the common Rust offline suite^):
where py >nul 2>nul && (echo OPTIONAL: py launcher present; interpreter not launched.) || (echo OPTIONAL: py launcher absent. https://www.python.org/downloads/windows/)
where python >nul 2>nul && (echo OPTIONAL: python command present; may be Store alias.) || (echo OPTIONAL: Python command absent. https://www.python.org/downloads/windows/)
where pip >nul 2>nul && (echo OPTIONAL: pip command present; runtime not launched.) || (echo OPTIONAL: pip command absent. https://pip.pypa.io/en/stable/installation/)
where docker >nul 2>nul && (echo OPTIONAL: Docker CLI present; daemon not contacted.) || (echo OPTIONAL: Docker absent. https://docs.docker.com/desktop/setup/install/windows-install/)
where wsl.exe >nul 2>nul && (echo OPTIONAL: WSL command present; no distribution started.) || (echo OPTIONAL: WSL command absent. https://learn.microsoft.com/windows/wsl/install)
echo Command presence does not prove a working interpreter or WSL2 distribution. See README for manual checks.
exit /b 0

:check
if not "%~2"=="" exit /b 2
call :optional
call :required
exit /b %ERRORLEVEL%

:guided
if not "%~2"=="" exit /b 2
powershell -NoProfile -Command "if ([Console]::IsInputRedirected) { exit 1 } else { exit 0 }" || exit /b 2
call :optional
call :required
if not errorlevel 1 goto :guidedready
echo No install will be performed. Complete setup in another terminal; reopen if PATH changes.
set /p "RECHECK=Press Enter to recheck once, or Ctrl+C to stop: "
call :optional
call :required || exit /b 1
:guidedready
echo Ready to run the locked/offline suite. Missing dependency cache will stop without downloading.
set /p "RUNTESTS=Press Enter to run offline tests, or Ctrl+C to stop: "
rustup run 1.100.1 cargo run --locked --offline --quiet --manifest-path "%~dp0experiments\satsisquorum-offline-runner\Cargo.toml"
exit /b %ERRORLEVEL%

:usage
echo Run-SatsIsquorum-AllOffline.cmd [--repo-root PATH] [--output-root PATH]
echo   --check   Report installed prerequisites without running tests.
echo   --guided  Interactive prerequisite check with one manual recheck.
echo Strict locked/offline suite only. No Docker, GitHub Actions, real funds or relays.
exit /b 0
