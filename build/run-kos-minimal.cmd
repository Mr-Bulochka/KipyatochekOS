@echo off
chcp 65001 >nul
title kOS - minimal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run-kos.ps1" -Minimal
pause
