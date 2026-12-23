@echo off
setlocal
cd /d "%~dp0"
echo SatsIsfactory Rust parity candidate -- synthetic only, no funds or Docker. First run may fetch pinned dependencies.
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is required. Install official Rust from https://rustup.rs/ and reopen this terminal.
  exit /b 1
)
if not exist ".venv\Scripts\python.exe" (
  py -3.12 -m venv .venv
  if errorlevel 1 exit /b 1
)
".venv\Scripts\python.exe" -c "import importlib.metadata as m; assert m.version('coincurve')=='21.0.0' and m.version('qrcode')=='8.2' and m.version('colorama')=='0.4.6'" >nul 2>nul
if errorlevel 1 (
  ".venv\Scripts\python.exe" -m pip install --only-binary=:all: -r requirements-commerce.txt
  if errorlevel 1 exit /b 1
)
".venv\Scripts\python.exe" -m pip check
if errorlevel 1 exit /b 1
".venv\Scripts\python.exe" scripts\run_rust_parity.py
exit /b %errorlevel%
