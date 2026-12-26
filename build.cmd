@echo off
rem Downloads the build tools on the first run, then builds Octumbra into dist\octumbra-win64.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-local.ps1" %*
set result=%errorlevel%
if not "%OCTUMBRA_NO_PAUSE%"=="1" pause
exit /b %result%
