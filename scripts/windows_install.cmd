@echo off
rem Build Shale for Windows and put it in the Start Menu.
rem Double-click this, or run scripts\windows_install.ps1 in PowerShell.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0windows_install.ps1" %*
if errorlevel 1 pause
