@echo off
chcp 65001 >nul
title kOS - graphical alpha
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run-kos.ps1"
pause
