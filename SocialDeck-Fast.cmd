@echo off
setlocal
chcp 65001 >nul
set "APP=%~dp0SocialDeck.exe"
if not exist "%APP%" (
  echo 找不到 SocialDeck.exe，请将此脚本放在与 SocialDeck.exe 相同的目录。
  pause
  exit /b 1
)
rem 保留原有账号目录；共享进程启动器使用另一套命名配置。
set "SOCIALDECK_JS_OPTIMIZE_SIZE=0"
set "SOCIALDECK_GLASS_TRANSITION=liquid-glass"
set "SOCIALDECK_TRAY=1"
start "" "%APP%"
