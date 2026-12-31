@echo off
rem Downloads the TinyASR models for the source tree.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0download-models.ps1" %*
echo.
pause
