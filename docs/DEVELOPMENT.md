# SocialDeck 开发进度

## v1.7.3 · 2026-12-27

- **Gmail 原生主题同步**：`src-tauri/src/gmail_theme.rs` 通过 WebView2 `SetDefaultBackgroundColor`、`SetPreferredColorScheme` 与 `Emulation.setAutoDarkModeOverride` 同步深浅色；在 `get_preferences`、`save_preferences`、`WindowEvent::ThemeChanged` 和导航完成时触发刷新，仅作用于 `gmail-primary` 下的内置 Gmail 视图。
- **分屏左右标记与焦点区分**：`src/App.tsx`、`src/BrowserDeck.tsx`、`src/browser-deck.css` 新增 `PaneMark` 角标、左右栏独立配色变量（含浅色与 `forced-colors`）、基于 `420px` 最小栏宽动态计算的分隔条 `aria-value*` 与悬停/聚焦/拖动百分比提示。
- **测试**：新增 `src-tauri/src/smoke/gmail_theme.rs` 与 `tests/window.rs::gmail_follows_the_app_theme_without_reloading`，并在 `ui04.rs`、`src/App.test.tsx`、`src/BrowserDeck.test.tsx` 补充分屏角标与焦点框断言。详情见 [v1.7.3 发布说明](RELEASE-v1.7.3.md)。

## v1.7.1 · 2026-12-27

- Windows 过渡层在 `src-tauri/src/transition.rs`。移动窗口只对齐已有覆盖层，尺寸变化由 `resize` 重新绘制，动画由定时器推进。圆角计算仅处理边缘，缩放不再同时保留两张大位图。
- 设置页直接读取 `package.json` 的版本。发布时同步更新 `src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 内的应用条目和 `src-tauri/tauri.conf.json`。
- 构建、测试与交付命令见 [README](../README.md#开发与测试)。[版本说明](RELEASE-v1.7.1.md)列出对照实验与适用范围。

## 历史记录 · v0.1.0 第一阶段（2026-12-20）

以下记录保留早期原型的开发状态，不代表当前功能或版本。新版本请以[发布记录](RELEASE-NOTES.md)为准。

### 当前阶段

**仍在第一阶段。** 可运行原型已具备窗口管理、四站独立 WebView2、三主题设置页和自动化测试；正式的四站登录验收、会话保持、150% 系统缩放、运行时目录核验尚未完成。当前仓库不把第一阶段视为已通过，也不声称第二阶段已完成。

### 已完成

- **WebView 架构验证**：同一窗口创建本地 shell 与四个独立视图；同源测试页写入同名 `localStorage` 键，重启后各自读回；仅侧栏可调用本地命令；先关闭子视图再退出，避免直接退出时的 WebView2 注销警告。离线验证工程记录在原始开发文档中，不随本仓库发布。
- **Rust 窗口管理**：固定站点表、按需创建、独立 `data_directory`、串行切换、最后选择优先、单站重试、设置面板切换、窗口缩放和退出恢复。真实 WebView2 测试覆盖 200 次连续切换与重启恢复平台。
- **登录数据隔离设计**：规定每站一个固定持久化目录；不读取或导出凭据；单站退出不清理其他站。**运行时目录核验、单实例锁仍是待实现项**。
- **UI 视觉与 React 侧栏**：112 px 侧栏、品牌、四个平台图标、状态/域名/拦截提示、重试按钮；设置页支持跟随系统/浅色/深色主题。
- **设置业务逻辑**：`SettingsStore` + `settings.json` 原子保存，主题即时预览、保存失败回退、读取失败重试入口；命令仍只授予本地 shell。
- **性能优化**：合并主线程窗口操作、React 去重与按钮 memo、选择写入去抖、无待办时阻塞等待、后台页低内存目标。性能数据见下方记录。

### 验收状态

| 项目 | 状态 | 证据/说明 |
| --- | --- | --- |
| 四站官方主文档可加载 | 通过（开发机） | 隐藏窗口、独立临时配置，多次测试返回 HTTP 200 |
| 四站真实登录、登录后切换 | 待验证 | 需要用户在官方页面认证，不使用真实账号自动测试 |
| 彻底退出后会话保持 | 待验证 | 尚未验证真实账号会话 |
| Rust 窗口/设置/状态逻辑 | 通过 | 默认特性 16 项、含 smoke 特性 18 项 Rust 单元测试 |
| React 设置与侧栏交互 | 通过 | 11 项 Vitest 测试 |
| 真实 WebView2 集成回归 | 通过 | `pnpm run test:window`；最近一次 74.40 s（含两站重试后全部 Ready） |
| 150% Windows 缩放 | 待验证 | 仅完成布局计算与 100% 实测 |
| 单实例与目录核验 | 未实现 | 设计已记录，见架构文档和独立审查 |
| 连续运行 8 小时 | 待验证 | 尚未完成 |
| NSIS 安装/卸载包 | 未实现 | 当前只有单文件原型程序 |

### 性能记录

环境：Windows 11 26100、AMD Ryzen 7 7840HS、WebView2 158.0.4370.45，1440 × 900、100% 缩放，发布优化构建，隐藏测试窗口，未登录账号。

| 指标 | 优化前 | 优化后 |
| --- | ---: | ---: |
| 启动到侧栏连接（三轮中位数） | 731 ms | 613 ms |
| 切换中位数 | 37.25 ms | 12.00 ms |
| 切换 P95 | 52.6 ms | 25.2 ms |
| 空闲私有工作集 | 1,337.7 MiB | 580.5 MiB |
| 空闲工作集总和 | 2,875.8 MiB | 1,250.2 MiB |
| 最大单次切换 | 81.1 ms | 74.2 ms |

补充：延长静置约 50 秒时，工作集总和为 1,254.7 MiB；R-03 修复后最新实测（`perf-report.json`，`passed=True`）中冷启动 `shell_ms=1,864 ms`、200 次切换中位 `12.20 ms` / P95 `20.10 ms` / 最大 `35.50 ms`（`over_200=0`）、静置约 18 秒后工作集总和 `1,321.4 MiB`、私有工作集 `539.8 MiB`，四站恢复切换 `14.90–26.70 ms`。工作集总和包含共享页重复计数，1.2 GB 目标尚不能稳定达成；切换计时不包含远程页面下一帧绘制。

### 独立代码审查（摘要）

R-01 至 R-04 已修复并通过回归测试，完整细节与验证记录见 [REVIEW.md](REVIEW.md)：

- **R-01（已修复）**：区分 `NotFound` 与读取 I/O 错误，支持「重新读取」恢复。
- **R-02（已修复）**：`RENDER_PROCESS_UNRESPONSIVE` 映射为「页面无响应」并允许重试。
- **R-03（已修复）**：`perf.rs` 与 `performance.ps1` 增加硬断言与结构化报告，且修复加载中后台页被提前降级的问题。
- **R-04（已修复）**：`LastSite` 保留写失败的站点并在正常退出时补写。

此外，单实例锁、运行时目录核验、真实登录、150% 缩放、8 小时连续运行仍待完成。这些是当前版本的已知边界，不应宣传为已解决。

### 开发命令

```powershell
pnpm install
pnpm run build
pnpm run test:ui
pnpm run test:rust
pnpm run test:window
pnpm run test:perf
pnpm run desktop
```

`test:window`、`test:perf` 使用隐藏宿主和独立临时配置，需要网络；`test:perf` 约需一分钟并需要 PowerShell 7。`desktop` 会将发布构建复制到仓库根目录的 `SocialDeck.exe`。这些命令共用 Cargo target 目录，请按顺序运行。

### 发布约定

- 不进 Git：运行数据目录、浏览器 profiles、`.env`、密钥、日志、`.build/`、`target/`、`node_modules/`、未打包临时文件。
- Release 附件包含 Windows 程序与精简文档，不含用户登录数据、Cookie、API key 或令牌。
- 下一阶段补齐单实例锁、运行时目录核验与真实账号验收；不提前展示未验证的下载/通知/托盘/代理开关。

原始完整开发记录（含各轮实测、设计和审查）保存在项目负责人的本地开发文档中；仓库中的 [ARCHITECTURE.md](ARCHITECTURE.md) 和 [REVIEW.md](REVIEW.md) 为公开维护版本。
