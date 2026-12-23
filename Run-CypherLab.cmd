@echo off
setlocal
cd /d "%~dp0"
echo CypherLab v2 -- laboratory only. No real BTC, Telegram accounts or public relays.
if not exist ".venv\Scripts\python.exe" (
  py -3.12 -m venv .venv
  if errorlevel 1 (
    echo Python 3.12 is required. Install it from python.org and try again.
    exit /b 1
  )
)
".venv\Scripts\python.exe" -c "import importlib.metadata as m; assert m.version('coincurve')=='21.0.0' and m.version('qrcode')=='8.2' and m.version('colorama')=='0.4.6'"
if errorlevel 1 (
  echo Installing pinned local lab dependencies from PyPI, not any paid service.
  ".venv\Scripts\python.exe" -m pip install --only-binary=:all: -r requirements-commerce.txt
  if errorlevel 1 exit /b 1
)
".venv\Scripts\python.exe" -m pip check
if errorlevel 1 exit /b 1
".venv\Scripts\python.exe" scripts\run_suite_v2.py %*
exit /b %errorlevel%
