@echo off
setlocal
chcp 65001 >nul
set "APP=%~dp0SocialDeck.exe"
if not exist "%APP%" (
  echo 请将此启动器和新版 SocialDeck.exe 放在同一目录。
  pause
  exit /b 1
)
echo Social Deck 节省内存模式
echo 请先退出已运行的 Social Deck，再使用此模式。
echo 当前布局外的社交站点闲置 10 秒后可能关闭，会停止收消息，未保存的输入或上传可能丢失。
echo 当前布局和 Gmail 会保留。下次直接启动 SocialDeck.exe 即使用常规模式。
choice /C YN /N /M "启动节省内存模式？ [Y/N] "
if not "%errorlevel%"=="1" exit /b 0
set "SOCIALDECK_COMPACT=1"
start "" "%APP%"
