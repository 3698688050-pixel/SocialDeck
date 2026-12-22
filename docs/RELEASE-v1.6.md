# SocialDeck v1.6 预览版发布说明

- 发布日期：2026-12-22
- 基线：`v1.53` / `9a13be8`（保留 `v1.53-ui` 回退标签）
- 分支：`feature/v1.6-extreme-perf`
- 包版本：`0.1.0`（沿用）

> 这是预览测试版，不是正式版。程序未签名，Windows 可能显示 SmartScreen 提示。

## 本版改动

### 启动链路
- 首站改为首个 `bridge.connect` 之后创建，避免与 React shell 争抢 UI 线程。
- 分屏副站异步恢复，切站/切空间使用 `recovery_generation` 取消过期恢复。
- `notifications::Hub::new()` 改为纯内存构造，邮件 SQLite/通知 worker 延后初始化。
- 非首屏页面（设置/工作空间/话术/通知中心/邮箱工作台）改为 `React.lazy` 按需加载，首包 JS/CSS 显著减小。
- 新增启动阶段 perf 埋点：`preflight_done_ms`、`shell_ready_ms`、`first_site_*`、`split_peer_ready_ms`、`deferred_init_ms`。

### 网页过渡
- 原生透明覆盖层（`transition.rs`）与 `liquid-glass`、`native-overlay`、`shell-backdrop`、`off` 四种模式；正式版默认 `liquid-glass`（smoke 测试默认不启用）。
- 侧栏胶囊/顶栏液态玻璃视觉，复用 `rail.css` 既有 token。
- 遵守 `prefers-reduced-motion` 与 Windows 透明效果/客户端动画设置。

### Gmail 主入口（实验）
- 正式版默认 `mail_entry_mode=gmail-primary`：第 5 入口显示 Gmail 图标/文案，`Ctrl+5` 直接在内置 WebView2 打开 Gmail 网页登录，保留后退/前进/刷新/首页与「返回平台」「其他邮箱」。
- 受控 Google 登录域白名单；非 Google 外链仍走外部浏览器。设置 `SOCIALDECK_MAIL_ENTRY_MODE=workspace` 可回退旧多账号邮箱工作台，旧邮箱数据不动（smoke 测试默认仍为 workspace）。

### 极限性能实验
- `native.rs` 的 `WebResourceRequested` 过滤收窄至文档导航。
- 切换热路径不再做 `visible_now()` 同步读回；App 增加乐观选中态。
- 新增 `PERF switch_present` 呈现代理指标；隐藏页 `TrySuspend` 与环境变量开关。
- 详见 [EXTREME-PERF-PROGRESS-v1.6.md](EXTREME-PERF-PROGRESS-v1.6.md)。

## 已知限制与未验证项

- 玻璃过渡在最终版性能复测中出现过偶发 `4.2 s` 长延迟；真实 `150%` DPI、`EnableTransparency=1` 与肉眼验收待补。
- 极端性能的目标（内存 −50%、切换 100×）**未达成**：shared Environment 未实现，`TrySuspend` 未观测到内存下降，`preflight_done_ms < 15 ms` 未实现。
- Gmail 内嵌首次登录/2FA/会话保持仍受 Google 嵌入式 WebView 政策与账号实测限制，处于 Hold；不得使用真实主力账号在未验证前登录。
- `pnpm run test:window` 首跑曾出现 `round04` 的 `zh-CN:next` 偶发失败，单测复跑通过；完整 6/6 未二次全绿。
- 真实外网、真实登录、150% DPI、8 小时长跑等未在本版自动化覆盖。

## 自动化验证（本版最后一次记录）

- `pnpm run build`：通过（首包 JS `290.80 kB` / CSS `50.20 kB`）。
- `pnpm run test:ui`：11 文件 62/62 通过。
- `cargo test --lib --release`：91/91 通过。
- `cargo check --features smoke`：通过。
- 本地 loopback perf：`switch_input` median 0.80 ms / p95 1.10 ms / max 1.80 ms；`switch_present` median 11.87 ms / p95 16.39 ms / max 18.45 ms（最终单轮 `.build/perf-extreme-final2.json`）。

## 隐私与数据

- 发布附件只包含便携程序 `SocialDeck.exe` 与源码白名单文件；**不包含** `profiles/`、`workspaces/`、`mail/`、`.env*`、`*.sqlite3`、Cookie、Token、日志、`target/`、`node_modules/`、`.build/` 或任何本地登录信息。
- 本地用户数据位于 `%LOCALAPPDATA%\app.socialdeck.desktop`；本版没有读取或删除它，升级不会覆盖用户数据。
- 源码包使用白名单打包（来自 git 已跟踪 + 新增文档，排除本地运行数据与构建产物）。

## 回退

- 保留 `v1.53-ui`（`2ebc61a`）与 `v1.53`（`9a13be8`）标签；可通过 `SOCIALDECK_GLASS_TRANSITION=off`、`SOCIALDECK_MAIL_ENTRY_MODE=workspace` 分别回退。
- 预览版不强制升级 `main` 或旧分支；如需回退，切回 `v1.53` 并使用原 `SocialDeck.exe`（`.build/release-v1.6` 之前的版本已清理，可从 GitHub Release v1.53-ui 重新下载）。
