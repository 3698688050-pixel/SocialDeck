# SocialDeck

SocialDeck 是一个面向 Windows x64 的桌面原型：在一个窗口里切换 WhatsApp、X、Instagram 和 Telegram，网页继续使用各平台官方页面和官方登录流程。

> **当前状态：第一阶段开发原型。** 四站的主页面加载、本地侧栏、设置页、独立数据目录和自动化测试已有实现，独立代码审查中的 R-01 至 R-04 已修复；真实账号登录、登录后会话保持、150% 系统缩放和 8 小时稳定性尚未验收。详细进度见 [开发进度](docs/DEVELOPMENT.md)，审查记录见 [代码审查](docs/REVIEW.md)。

## 下载与使用

1. 打开本仓库的 [Releases](https://github.com/3698688050-pixel/SocialDeck/releases/latest)。
2. 下载 `SocialDeck-v0.1.0-windows-x64.zip` 并解压，运行其中的 `SocialDeck.exe`。
3. 首次启动默认打开 WhatsApp；点击左侧平台切换站点。点击左下角「设置」可选择跟随系统、浅色或深色外框主题。
4. 登录、退出登录和页面输入都在各平台官方网页中完成。点击「重试」会重建当前站点视图，未提交的输入可能丢失。

系统要求：Windows 10/11 x64，以及 Microsoft Edge WebView2 Runtime（Windows 11 通常已自带）。当前程序未签名，Windows 可能显示 SmartScreen 提示；这是开发原型，不建议直接分发未核验的二进制文件。

## 已实现

| 模块 | 当前行为 |
| --- | --- |
| 单窗口多视图 | 一个原生窗口内包含本地侧栏和四个按需创建的 WebView2 子视图，不使用 iframe |
| 平台切换 | 复用已打开页面；快速切换按最后一次有效选择处理；单站可重试 |
| 数据隔离 | 站点使用各自的固定 WebView2 用户数据目录，应用只把少量偏好写入本机 |
| 侧栏 | React + TypeScript 实现，显示当前平台、实际域名、加载状态、拦截提示和重试入口 |
| 设置页 | 外框主题选择、自动保存、保存失败回退、读取失败重试；不改变平台网页自身的配色 |
| 性能 | 合并主线程窗口操作、去重 React 渲染、合并延迟保存、后台页低内存目标、无待办时阻塞等待 |
| 工程测试 | Rust 单元测试、React 交互测试、真实 WebView2 双进程集成测试、性能采样脚本 |

**尚未实现或未验收：** 第二阶段日常操作（导航工具栏、快捷键、下载、外部链接处理、托盘、通知、兼容性代理验证）、运行时目录核验、真实账号登录与登录后共存、150% Windows 缩放、8 小时稳定性、NSIS 安装包。设置页目前只有主题一个可调项，不展示尚未验证的功能开关。

## 隐私与敏感信息

- **本仓库和发布包不包含任何本地登录信息、Cookie、浏览器配置、API key、AI 令牌、`.env` 文件或运行日志。**
- 程序运行后，站点会话由本机 WebView2 保存在 `%LOCALAPPDATA%\app.socialdeck.desktop\profiles\<平台>`；应用自身不读取或导出密码、二维码、验证码和登录令牌，也不把这些数据上传到本仓库。
- `last-site` 只保存上次使用的平台标识；`settings.json` 只保存外框主题偏好。它们位于同一应用数据根目录，不包含账号凭据。
- 仓库发布和打包使用显式白名单，并排除 `profiles/`、`.env*`、`*.key`、`*.pem`、`.build/`、日志、`target/`、`node_modules/`。请不要在 Issue、提交或截图中粘贴账号信息或密钥。

## 开发与测试

本机开发环境：Windows x64、Rust stable MSVC、Node.js、pnpm、Visual Studio MSVC 构建工具和 WebView2 Runtime。项目级 `rust-toolchain.toml` 指定 `stable-x86_64-pc-windows-msvc`；`.cargo/config.toml` 使用 rsproxy 稀疏索引，可按网络环境调整。

```powershell
pnpm install
pnpm run build       # TypeScript 检查 + Vite 生产构建
pnpm run test:ui     # React / Testing Library，离线模拟桥接
pnpm run test:rust   # Rust 设置、调度、布局、控制逻辑单元测试
pnpm run test:window # 真实 WebView2，双进程隔离配置；需要访问四个官方入口
pnpm run test:perf   # 真实 WebView2 性能采样，约需一分钟；需 PowerShell 7
pnpm run desktop     # 构建并复制 Windows x64 图形程序到根目录 SocialDeck.exe
```

测试命令和 `desktop` 共用 Cargo 目标目录，请依次运行，不要并行。`test:window` 和 `test:perf` 使用隐藏宿主和临时配置，不读取真实账号。测试只验证当前开发机上的 Windows 环境，性能数字不是跨机器保证。

更多说明：

- [架构与安全边界](docs/ARCHITECTURE.md)
- [开发进度与路线](docs/DEVELOPMENT.md)
- [独立代码审查与已知问题](docs/REVIEW.md)
- [本版发布说明](docs/RELEASE-NOTES.md)
- [离线交互设计稿](design/SocialDeck-UI.html)

## 项目结构

```text
SocialDeck/
├─ src/                    React 侧栏、设置页、IPC 封装与交互测试
├─ src-tauri/src/          Rust 窗口管理、WebView2 事件、偏好存储与调度
├─ src-tauri/tests/        Windows 双进程集成测试入口
├─ tests/                  性能采样脚本
├─ design/                 视觉与交互设计稿
├─ docs/                   架构、开发进度、审查、发布说明
├─ package.json            pnpm 脚本与依赖
└─ vite.config.ts          Vite + Vitest 配置
```

## 许可证

本仓库暂未添加开源许可证，默认保留全部权利。若需要作为开源项目分发，请先补充 `LICENSE`。
