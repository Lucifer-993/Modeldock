@echo off
setlocal EnableExtensions
title Build ModelDock.exe
cd /d "%~dp0"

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
if not defined PY (
    echo ERROR: Python not found. Install Python 3.11+ with "Add to PATH".
    pause
    exit /b 1
)

echo Using: %PY%
%PY% -m pip install --user pyinstaller
if errorlevel 1 goto :fail

%PY% -m PyInstaller --noconfirm --clean --onefile --windowed --name ModelDock --icon NONE LlamaApp.py
if errorlevel 1 goto :fail

echo.
echo Built: dist\ModelDock.exe
echo Copy that file next to llama.cpp, models and settings.json.
echo Models stay in your models folder. They are not inside the exe.
pause
exit /b 0

:fail
echo ERROR: build failed. See messages above.
pause
exit /b 1
