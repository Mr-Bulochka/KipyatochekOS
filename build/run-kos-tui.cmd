@echo off
chcp 65001 >nul
title kOS - text desktop
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run-kos.ps1" -Tui
pause
