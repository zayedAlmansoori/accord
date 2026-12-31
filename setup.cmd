@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0setup.ps1" -InstallMissing %*
set "rc=%ERRORLEVEL%"
if not "%rc%"=="0" echo Setup stopped. Check the message above.
if "%~1"=="" pause
exit /b %rc%
