# SocialDeck

SocialDeck 是一款 Windows x64 桌面应用，可以在同一个窗口使用 WhatsApp、X、Instagram、Telegram、Gmail 和 Muse。支持分屏、独立工作空间和后台内存管理，登录通过各平台的官方页面完成。

**[下载 v1.7.4 便携包](https://github.com/3698688050-pixel/SocialDeck/releases/download/v1.7.4/SocialDeck-v1.7.4-win-x64.zip)** · [全部附件与 SHA-256](https://github.com/3698688050-pixel/SocialDeck/releases/tag/v1.7.4) · [更新说明](docs/RELEASE-v1.7.4.md)

## v1.7.4 更新 · 2027-01-02

- **Muse**：侧栏邮箱下方新增 [Muse](https://muse.ai/) 入口，支持分屏、独立工作空间和登录弹窗。`Ctrl+5` 仍为邮箱，`Ctrl+6` 打开 Muse。Muse 不接入通知中心。
- **可选共享模式**：复用浏览器进程，按空间和站点分配命名配置。只在首次建立共享环境时预热，原有独立模式保持不变。
- **通知与邮箱**：批量已读和关闭提醒改为一次本地请求；筛选或权限变化后不再执行过期的邮件确认。统一网页导航按钮，改善 Gmail 与其他邮箱之间的切换。
- **输入与搜索**：输入法组词时按 Esc 不再误关确认框。保存后若话术会被旧搜索条件隐藏，自动清空搜索。

## v1.7.3 更新 · 2026-12-27

- **Gmail 原生深浅色主题同步**：在 `gmail-primary` 模式下为内置 Gmail 视图同步 WebView2 背景色、首选配色方案与自动深色模式，跟随应用主题与系统主题切换，不重载页面、不丢失编辑内容，也不影响其他社交站点。
- **分屏左右标记与焦点区分**：分屏模式下，侧栏对应站点按钮和顶部工具栏显示 `左`/`右`（英文 `L`/`R`）角标；左右栏采用独立色相区分焦点胶囊、工具栏底色与原生内容框边框，并支持 `forced-colors` 高对比度模式。
- **分隔条与比例提示**：改进分隔条抓手样式，按容器宽度与原生 `420px` 最小栏宽动态计算 `aria-value*` 与比例文案（如 `55% · 45%`），悬停、聚焦或拖动时显示实时比例气泡。
- 包含 v1.7.1 的液态玻璃渲染与缩放内存优化（详情见 [v1.7.1 更新说明](docs/RELEASE-v1.7.1.md)）。

## Windows x64 便携版

需要 Windows 10/11 x64 和 Edge WebView2 Runtime。程序未签名。保存草稿、等待上传完成并完全退出旧版，然后将压缩包解压到新目录，运行 `SocialDeck.exe`。更新不需要移动用户数据。保留旧版即可[回退](docs/UPGRADE-ROLLBACK.md)。

| 启动文件 | 适用场景 |
| --- | --- |
| `SocialDeck.exe` | 默认模式，保留液态玻璃动画。 |
| `SocialDeck-Shared.cmd` | 可选：复用 WebView2 浏览器进程，每个工作空间、站点或内嵌邮箱保持独立命名配置。新配置首次使用可能要重新登录。退出后用默认入口可回原账号。 |
| `SocialDeck-Text.cmd` | 可选：共享进程并请求软件渲染，仅推荐以文字为主的场景。与共享模式用同一组命名配置；视频、WebGL 与通话请优先用硬件加速。 |
| `SocialDeck-LowEffects.cmd` | 关闭本次的玻璃过渡，不更改原有后台站点策略。 |
| `SocialDeck-Compact.cmd` | 经确认后可关闭布局外闲置 10 秒的社交页。会停止该页收消息，可能中断上传或丢失草稿。 |
| `SocialDeck-Fast.cmd` | 启用后台驻留和液态玻璃，关闭 JavaScript 体积优化。再次启动可唤醒窗口。 |

切换启动方式前，请先完全退出当前实例。

### 可选开关与回退

| 开关 | 值 | 默认 | 说明 |
| --- | --- | --- | --- |
| `SOCIALDECK_GLASS_TRANSITION` | `liquid-glass` / `native-overlay` / `shell-backdrop` / `off` | 正式版 `liquid-glass`；smoke 测试按系统设置 | 液态玻璃/原生覆盖层/仅 shell 底衬/关闭；任何一项异常可单独回退 |
| `SOCIALDECK_MAIL_ENTRY_MODE` | `gmail-primary` / `workspace` | 正式版 `gmail-primary`；smoke 测试 `workspace` | 左侧第 5 入口为 Gmail 内置网页登录（受控 Google 登录域白名单）；可设 `workspace` 回退旧多账号邮箱 |
| `SOCIALDECK_ENV_MODE` | `isolated` / `shared` | `isolated` | 共享浏览器进程仍为可选模式，首次使用需要独立登录；不迁移默认浏览目录 |
| `SOCIALDECK_SUSPEND_HIDDEN` | `1` | 关闭 | 启用 `ICoreWebView2_3::TrySuspend` 隐藏页挂起（实测暂无可见内存收益） |
| `SOCIALDECK_JS_OPTIMIZE_SIZE` | `0` / `1` | 按页面选择 | `0` 关闭体积优化，`1` 开启 |
| `SOCIALDECK_TRAY` | `1` | 关闭 | 关闭窗口时隐藏到后台，再次启动唤醒（无托盘图标） |

## 内存占用过高时

默认保留已打开的网页和后台消息连接。要给其他程序腾出更多内存，打开 **设置 → 内存管理**，可确认立即释放后台站点，或为当前空间开启后台闲置 2 分钟后自动释放。单栏保留当前站，分屏保留左右两站。重新打开时会从站点首页加载，沿用原浏览目录。

关闭网页会停止该页实时消息，可能中断上传或丢失草稿。请先保存编辑内容。详见 [使用与测试说明](docs/MEMORY.md)。

## 功能概览

| 模块 | 当前行为 |
| --- | --- |
| 邮箱栏与工作区（1.52） | 左侧栏五站 + 邮箱同列展示与 `Ctrl+1…6` 切换；从邮箱切回平台恢复原单/双栏与焦点；通用网页邮箱在主窗口内嵌隔离打开（可选拆出独立窗）；文件夹列表、按需读信、HTML 白名单净化与远程图片默认拦截 |
| 邮箱账户与认证（1.51–1.52） | 服务商预设自动识别（QQ / 163 / Gmail / Outlook / 自定义）；账号密码/授权码/应用专用密码登录与在线更新；OAuth 2.0 外部系统浏览器授权 + 本地回环回调 + Token 刷新；访问令牌与本地桥接（证书指纹锁定）及公网防降级；SQLite `001→004` 迁移 |
| 通知中心与提示音（1.51） | 统一通知中心，点击直达对应邮箱账号/邮件；支持自定义提示音与通知设置 |
| 工作空间 | 侧栏顶部显示当前空间；新建、切换、重命名、归档、恢复；切换前提示可能丢失未提交内容；默认空间原地使用旧目录 |
| 数据隔离 | Rust 生成不可变空间 ID；按空间/站点/实例过滤事件；启动前后做目录标识核验与单实例保护；默认空间沿用 `profiles/<site>` |
| 界面与网页语言 | 简体中文 / 繁體中文 / English 界面（跟随 Windows 或手动）；网页首选语言、按空间的单站例外、恢复跟随；提示受影响站点，选择现在重载或下次启动 |
| 分屏与导航 | 两栏分屏、焦点栏边框、拖动/键盘调整比例、交换左右、折叠与恢复；后退/前进/刷新/主页与 `Ctrl+1…6`、`Ctrl+R`、`Alt+←/→/Home` |
| 外链与下载 | HTTPS 外链经确认交系统浏览器；WebView2 下载显示「另存为」并可取消 |
| 本地话术 | 按空间保存的常用话术：新增、编辑、标题/内容搜索、删除确认、点击复制与反馈；不读取聊天页面或剪贴板，不自动发送 |
| 原有能力 | 五站按需创建与切换、独立持久化目录、主题（跟随系统/浅色/深色）、异常重试、后台降耗、退出补写、单站超时/无响应状态 |

**尚未验收（不展示为已通过）：** 五站真实登录与切换/重启保持、真实服务商 OAuth/IMAP/TLS 与 Windows 凭据库、真实 Toast 与自定义提示音、真实 WebView2 网页邮箱、150% 系统缩放、真实输入法/焦点、真实系统浏览器与另存为对话框、真实 Win32 剪贴板到记事本、NSIS 实际安装/覆盖升级/卸载、8 小时休眠/断网/最小化/重启长跑。正式使用前请自行确认所用平台和账号的兼容性。

## 隐私与数据

- 仓库、源码包和发布附件不包含本地登录信息、Cookie、浏览器配置、API key、令牌、`.env`、日志、测试数据或用户话术。
- 运行数据在 `%LOCALAPPDATA%\app.socialdeck.desktop`：WebView2 站点配置 `profiles/<平台>` 与 `workspaces/<id>/profiles/<平台>`，空间索引 `workspaces.json`（及上一份有效 `workspaces.previous.json`），主题/语言 `settings.json`，默认空间 `snippets.json` 与成员空间 `workspaces/<id>/snippets.json`。应用不读取或导出密码、二维码、验证码和登录令牌。
- 打包和源码包使用显式白名单，排除 `profiles/`、`workspaces/`、`snippets.json`、`.env*`、`*.key`、`*.pem`、`.build/`、日志、`target/` 和 `node_modules/`。

## 开发与测试

本机：Windows x64、Rust stable MSVC、Node.js、pnpm、Visual Studio MSVC 构建工具、PowerShell 7。Cargo 镜像由开发机自行配置；`pnpm-workspace.yaml` 允许 esbuild 安装脚本（pnpm 12 的 `allowBuilds`）。

```powershell
pnpm install --frozen-lockfile
pnpm run build                 # TypeScript 检查 + Vite 生产构建
pnpm run test:ui               # Vitest / Testing Library（11 文件 72 项）
pnpm run test:rust             # Rust 单元测试（默认 99 项）
python tests/mail_migration.py -v  # SQLite 001→004 迁移与回滚测试（5 项）
pnpm run test:window           # 真实 WebView2，隔离临时根（含联网用例）
pnpm run test:perf             # 单栏性能采样（需网络与 PowerShell 7）
pwsh -NoProfile -File tests/performance.ps1 -MeasureRelease -ReportPath .build/mem-release.json
pnpm run desktop               # 构建并复制便携版到根目录 SocialDeck.exe
pnpm run bundle:nsis           # 构建 NSIS 安装包（@tauri-apps/cli 2.12.6）
```

以上命令共享 Cargo 目标目录，请按顺序执行。`test:window`、`test:perf` 使用隐藏宿主和独立临时数据根，不读取真实账号。`tauri build` 的输出在 Cargo 目标目录的 `release/bundle/nsis/`（开发机环境变量 `CARGO_TARGET_DIR=C:\rust-target` 时即在 `C:\rust-target\release\bundle\nsis\`）。`bundle:nsis` 要求 `@tauri-apps/api` 与 Rust `tauri` 的 major/minor 对齐，因此 API 固定为 `2.12.5`、CLI 固定为 `2.12.6`。

更多说明：

- [v1.7.4 Muse、共享启动与通知批处理](docs/RELEASE-v1.7.4.md)
- [v1.7.3 Gmail 主题同步与分屏视觉优化](docs/RELEASE-v1.7.3.md)
- [v1.7.1 玻璃动画优化与测试范围](docs/RELEASE-v1.7.1.md)
- [v1.7 发布说明](docs/RELEASE-v1.7.md)
- [轻量动效计划与验证记录](docs/SocialDeck-Motion-Plan.md)
- [UI 布局优化计划（Fluent 2 规范与验收）](docs/SocialDeck-UI-Layout-Plan.md)
- [Linear UI 升级计划与阶段 7 验收（v1.53-ui）](docs/UI-UPGRADE-LINEAR-PLAN.md)
- [1.52 验收记录](docs/ACCEPTANCE-v1.52.md)
- [1.52 独立审查与修复](docs/REVIEW-v1.52.md)
- [1.52 支持矩阵](docs/SUPPORT-MATRIX-v1.52.md)
- [1.51 邮箱说明](docs/MAIL-v1.51.md) / [审查](docs/REVIEW-v1.51.md) / [支持矩阵](docs/SUPPORT-MATRIX-v1.51.md)
- [1.5 验收记录](docs/ACCEPTANCE-v1.5.md)
- [内存管理说明](docs/MEMORY.md)
- [升级与回退说明](docs/UPGRADE-ROLLBACK.md)
- [架构与安全边界](docs/ARCHITECTURE.md)
- [开发进度](docs/DEVELOPMENT.md)（含早期阶段记录）
- [独立代码审查（v0.1.0）](docs/REVIEW.md)
- [历次发布记录](docs/RELEASE-NOTES.md)
- [离线交互设计稿](design/SocialDeck-UI.html)

## 项目结构

```text
SocialDeck/
├─ src/                    React 侧栏、空间、语言、分屏、话术、邮箱、通知与交互测试
├─ src-tauri/src/          Rust 窗口/空间/语言/分屏/话术/邮箱/通知/传输与调度
├─ src-tauri/migrations/   SQLite 迁移脚本（001→004）
├─ src-tauri/tests/        Windows 多进程与真实 DOM 集成测试入口
├─ tests/                  性能采样与邮件迁移测试脚本
├─ docs/                   架构、验收记录、审查报告、支持矩阵、升级回退、发布说明
├─ design/                 视觉与交互设计稿
├─ package.json            pnpm 脚本与依赖（含 bundle:nsis）
└─ vite.config.ts          Vite + Vitest 配置
```

## 许可证

本仓库暂未添加开源许可证，默认保留全部权利。若需要作为开源项目分发，请先补充 `LICENSE`。
