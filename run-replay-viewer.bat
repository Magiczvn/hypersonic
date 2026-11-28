@echo off
rem Starts the offline replay viewer (scripts/replay-server.py) and opens it in the browser.
rem Keep this window open while you use the viewer; close it (or Ctrl+C) to stop the server.
title Hypersonic replay viewer
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where python >nul 2>nul || (echo Python was not found on PATH. & pause & exit /b 1)
where cargo >nul 2>nul || (echo Cargo was not found: install Rust from https://rustup.rs & pause & exit /b 1)

echo Building replay and starting the viewer...
python scripts\replay-server.py --open %*
if errorlevel 1 pause
