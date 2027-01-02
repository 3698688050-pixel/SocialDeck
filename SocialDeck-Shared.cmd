@echo off
setlocal
set "APP=%~dp0SocialDeck.exe"
if not exist "%APP%" (
  echo SocialDeck.exe not found alongside this launcher.
  pause
  exit /b 1
)
rem Separate named profiles: the first launch may require signing in again.
set "SOCIALDECK_ENV_MODE=shared"
if /i "%~1"=="text" set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=%WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS% --disable-gpu"
start "" "%APP%"
endlocal
