@echo off
setlocal
set "APP=%~dp0SocialDeck.exe"
if not exist "%APP%" (
  echo SocialDeck.exe not found alongside this launcher.
  pause
  exit /b 1
)
set "SOCIALDECK_GLASS_TRANSITION=off"
start "" "%APP%"
endlocal
