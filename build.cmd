@echo off
rem Downloads the build tools on the first run, then builds Octumbra into dist\octumbra-win64.
rem build.cmd -Help lists all options.
setlocal
set options=%*
rem "for" would read ? as a wildcard for file names.
if "%~1"=="/?" set options=-Help
if "%~1"=="-?" set options=-Help
if /i "%~1"=="--help" set options=-Help
if /i "%~1"=="help" set options=-Help
if not "%OCTUMBRA_NO_PAUSE%"=="1" set OCTUMBRA_MENU=1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-local.ps1" %options%
set result=%errorlevel%
rem 3 is a failure that the script has already explained. After any other one, keep the window open.
if "%OCTUMBRA_MENU%"=="1" if not %result%==0 if not %result%==3 pause
exit /b %result%
