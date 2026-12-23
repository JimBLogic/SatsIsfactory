@echo off
setlocal
cd /d "%~dp0"
echo SatsIsfactory Rust Regtest -- isolated synthetic laboratory only.
echo First verifying the published Rust policy and signature suite.
call "%~dp0Run-SatsIsfactory-Rust.cmd"
if errorlevel 1 exit /b 1
echo Running Rust-backed settlement fixtures. Docker starts only with --regtest.
".venv\Scripts\python.exe" scripts\rust_regtest.py %*
exit /b %errorlevel%
