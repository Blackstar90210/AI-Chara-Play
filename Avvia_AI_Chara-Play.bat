@echo off
title AI Chara-Play - Avvio
cd /d "%~dp0"

set "PYW_EXE=%~dp0python_embedded\pythonw.exe"
if not exist "%PYW_EXE%" set "PYW_EXE=%~dp0.venv\Scripts\pythonw.exe"

if exist "%PYW_EXE%" (
    start "" "%PYW_EXE%" -m engine.run --lan --port 8765 --desktop
    exit /b 0
)

set "PY_EXE=%~dp0python_embedded\python.exe"
if not exist "%PY_EXE%" set "PY_EXE=%~dp0.venv\Scripts\python.exe"
if not exist "%PY_EXE%" set "PY_EXE=python"

"%PY_EXE%" -m engine.run --lan --port 8765 --desktop
if errorlevel 1 pause
