@echo off
setlocal
chcp 65001 >nul
set "APP=%~dp0SocialDeck.exe"
if not exist "%APP%" (
  echo 找不到 SocialDeck.exe，请将此脚本放在与 SocialDeck.exe 相同的目录。
  pause
  exit /b 1
)
rem 暂不开启 SOCIALDECK_ENV_MODE=shared（待修复 COM 初始化后再启用）
set "SOCIALDECK_JS_OPTIMIZE_SIZE=0"
set "SOCIALDECK_GLASS_TRANSITION=liquid-glass"
set "SOCIALDECK_TRAY=1"
start "" "%APP%"
