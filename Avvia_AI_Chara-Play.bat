@echo off
title AI Chara-Play - Motore Locale
cd /d "%~dp0"

set "PY_EXE=%~dp0python_embedded\python.exe"
if not exist "%PY_EXE%" set "PY_EXE=%~dp0.venv\Scripts\python.exe"
if not exist "%PY_EXE%" set "PY_EXE=python"

echo ============================================================
echo  AI Chara-Play - Avvio Motore Locale e Finestra Programma
echo ============================================================
echo  Nota: l'accesso da Smartphone resta BLOCCATO finche' non lo
echo  attivi esplicitamente dal pulsante "Collega Smartphone".
echo  Lascia aperta questa finestra finche' usi AI Chara-Play.
echo.

start "" /b powershell -NoProfile -WindowStyle Hidden -Command "for($i=0;$i -lt 30;$i++){ try { $c=New-Object Net.Sockets.TcpClient('127.0.0.1',8765); $c.Close(); break } catch { Start-Sleep -Milliseconds 300 } }; try { Start-Process msedge '--app=http://127.0.0.1:8765/' -ErrorAction Stop } catch { Start-Process 'http://127.0.0.1:8765/' }"

"%PY_EXE%" -m engine.run --lan --port 8765
pause
