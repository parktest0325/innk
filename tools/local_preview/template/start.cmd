@echo off
setlocal
powershell.exe -NoLogo -NoProfile -NonInteractive -File "%~dp0servers.ps1" -Action Start
if errorlevel 1 (
  pause
  exit /b 1
)
