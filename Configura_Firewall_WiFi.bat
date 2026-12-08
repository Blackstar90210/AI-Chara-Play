@echo off
title AI Chara-Play - Configurazione Firewall Wi-Fi Locale
echo ============================================================
echo  AI Chara-Play - Regola Firewall per Smartphone su Wi-Fi
echo ============================================================
echo  Questa procedura consente allo smartphone sulla tua rete
echo  Wi-Fi privata di casa di raggiungere la porta locale 8765.
echo  La rete Pubblica resta sempre chiusa.
echo.
echo  [1] Abilita accesso Smartphone (solo rete Privata/Casa)
echo  [2] Rimuovi regola Firewall AI Chara-Play
echo  [3] Esci senza modificare nulla
echo.
set /p CHOICE="Scegli 1, 2 o 3 e premi Invio: "

if "%CHOICE%"=="1" (
    powershell -NoProfile -Command "Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile -Command New-NetFirewallRule -DisplayName ''AI Chara-Play LAN (Wi-Fi Casa)'' -Direction Inbound -Protocol TCP -LocalPort 8765 -Profile Private -Action Allow -ErrorAction SilentlyContinue'"
    echo.
    echo Regola Firewall aggiunta solo per la rete Privata/Casa.
    pause
    exit /b 0
)

if "%CHOICE%"=="2" (
    powershell -NoProfile -Command "Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile -Command Remove-NetFirewallRule -DisplayName ''AI Chara-Play LAN (Wi-Fi Casa)'' -ErrorAction SilentlyContinue; Remove-NetFirewallRule -DisplayName ''Project-Master LAN (Wi-Fi Casa)'' -ErrorAction SilentlyContinue'"
    echo.
    echo Regola Firewall rimossa.
    pause
    exit /b 0
)

echo Nessuna modifica effettuata.
pause
