@echo off
setlocal
pushd "%~dp0" || exit /b 1
where py >nul 2>nul
if errorlevel 1 (
  echo Python 3.12 launcher is required. Install Python from python.org.
  popd
  exit /b 1
)
py -3.12 -B scripts\independent_jurors.py %*
set "status=%ERRORLEVEL%"
popd
exit /b %status%
