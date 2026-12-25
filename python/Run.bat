@echo off
setlocal EnableExtensions
title ModelDock
cd /d "%~dp0"

set "APP=%~dp0LlamaApp.py"
if not exist "%APP%" goto :missing_app

set "PY="
where py >nul 2>&1
if not errorlevel 1 (
    py -3 --version >nul 2>&1
    if not errorlevel 1 set "PY=py -3"
)
if not defined PY (
    where python >nul 2>&1
    if not errorlevel 1 set "PY=python"
)
if not defined PY goto :no_python

echo Starting ModelDock with: %PY%
%PY% -u "%APP%"
set "RC=%ERRORLEVEL%"
exit /b %RC%

:missing_app
echo ERROR: App file not found:
echo   %APP%
pause
exit /b 1

:no_python
echo ERROR: Python was not found on this PC.
echo Install Python 3.11 or newer from https://www.python.org/downloads/
echo Tick "Add python.exe to PATH" during install, then run this file again.
pause
exit /b 1
