# SocialDeck 1.61 开发计划书

> 版本状态：审核修订稿（基于 v1.6 计划书与代码实查修订）  
> 仓库基线：单一主仓库 `3698688050-pixel/SocialDeck`，分支 `feature/v1.52-mail-rail`，提交 `9a13be8`（标签 `v1.53` 已推送，Release 待网络恢复后补发）；Linear UI 升级（`2ebc61a`）已打并推送标签 `v1.52`（保留原 `v1.53-ui` 标签与 Release 防断链，Release 待补发）  
> 范围边界：只完成**启动提速**、**网页玻璃过渡**和**Gmail 主入口评估与落地**三项工作，不扩展其他产品功能

---

## 0. 相对 v1.6 的核心审核与修订摘要

经对照仓库 Git 状态与源码实查，v1.6 计划书存在 8 类事实偏差或架构缺口，v1.61 已全部修正：

| # | v1.6 原问题 | 源码 / Git 实证 | v1.61 修订 |
| --- | --- | --- | --- |
| 1 | 版本标签表述不清且 `main` 停在 `3efcf00` | 本机与 GitHub 账号下仅存在**单一**主仓库 `3698688050-pixel/SocialDeck`（不存在独立 UI 仓库）。已推送标签 `v1.52`（`2ebc61a`，UI 升级）与 `v1.53`（`9a13be8`，品牌图标与 Windows 修复），保留原 `v1.53-ui`（`2ebc61a`）标签与 Release 防断链；`v1.52`/`v1.53` GitHub Release 待 TLS 恢复后创建；`main` 仍停在 `v0.1.0`（`3efcf00`） | 开发前以 `v1.53`（`9a13be8`）切出 `feature/v1.6-startup-glass-gmail`；待网络恢复后补发 `v1.52`/`v1.53` Release |
| 2 | 未发现 Gmail 与现有单源导航硬锁冲突 | `src-tauri/src/manager.rs:602-608`、`701-707` 强锁 `target.origin() == allowed_origin`，`on_new_window` 全拒；`model.rs:30-45` 同理 | 将“受控 Google 域名白名单”与 Google 嵌入式 WebView 登录可行性列为阶段 2 **Go/No-Go 门禁**，并给出合规降级路线 |
| 3 | 误称“删除账号时清理对应数据” | `src-tauri/src/mail_accounts.rs:1447-1464` 仅删凭据与 SQLite 行，**不删** `mail/web/<ws>/<account_id>` 目录 | 显式纳入“关闭 WebView2 释放文件锁 → 安全删除目录”的改造任务与验收项 |
| 4 | 未说明 Gmail 主入口与现有 `Panel::Mail` 兼容方案 | `Ctrl+5`（`native.rs:93-95`、`App.tsx:487-491`、`smoke/ui06.rs:211-232`）进入通用 `MailWorkspacePage` | 定义旧多账号/IMAP 入口迁移位置、保留旧数据、同步更新 `smoke/ui06.rs`，并保留独立回退开关 |
| 5 | 漏掉真实启动链路四大瓶颈 | `manager.rs:773-779` 首站等 `connect()` 后才创建；`panes.rs:289-298` 副站 `ensure` 阻塞主站显示；`notifications.rs:254-270` 同步开 SQLite/起 worker；`App.tsx:18-23` 静态 import 全部重页面 | 精准锁定代码级优化顺序，补齐 `frame`/`shell`/首站创建/导航/分屏/SQLite 等分段埋点 |
| 6 | 性能指标混淆客户端与外网、缺少工具支持 | `tests/performance.ps1` 强制空目录、未暴露 `SOCIALDECK_LOCAL_PORT` 参数、`smoke` 隐藏窗口（`lib.rs:509-512`）；v1.52 本地测得 `shell_ms=1995` 仅距上限 5 ms | 拆分为“客户端可归因耗时”（硬门槛）与“真实外网首站可交互”（观察值）；补齐热/冷目录与可见窗口测量方案 |
| 7 | 玻璃过渡未解决 Airspace 冲突与 200 ms 压测矛盾 | WebView2 子窗口压在 React shell 之上；`rail.css` 已有 Linear token（`#08090a`/`#edf3f6` 等），而 `EnableTransparency` 未检测；150 ms 动效若阻塞提交会破坏 `smoke/perf.rs` 200 ms 阈值 | 明确两种可落地路线（原生透明覆盖层 vs shell 底衬过渡），强制动效异步不阻塞 `aria-pressed`/输入，复用既有 token |
| 8 | 缺共享文件所有权、回退开关与完整回归命令 | 阶段 4/5/6/8 多处共改 `manager.rs`、`panes.rs`、`App.tsx`；漏了 `clippy`、`fmt`、`mail_migration.py` 与 `capabilities` | 新增文件所有权矩阵、3 个独立特性回退开关、合规红线与全量回归清单 |

---

## 1. Git 基线与分支策略

仓库地址：<https://github.com/3698688050-pixel/SocialDeck>（本机与 GitHub 账号下唯一主程序仓库，无独立 UI 仓库）

### 1.1 实查现状（2026-12-22）

- 当前分支：`feature/v1.52-mail-rail`
- 当前 `HEAD`：`9a13be8`（`v1.53`：`fix(windows): match desktop and Start shortcuts with the SocialDeck process identity`）
- 提交与标签关系：
  - `3efcf00`：`main`、`feature/v1.51-mail`、标签 `v0.1.0`
  - `b06f3dd`：邮箱栏、工作区、通知与文档基础提交
  - `2ebc61a`：Linear 风格 UI 升级与阶段 7 验收（**已推送 `v1.52` 标签**，Release 待补发；保留原 `v1.53-ui` 标签与 Release 防断链）
  - `9db8746`：品牌 D-dialogue 图标更新
  - `21786ba`：Windows 任务栏图标修复
  - `9a13be8`：Windows 快捷方式 AppUserModelID 修复（**已推送 `v1.53` 标签**，Latest Release 待补发）
- 工作区状态：`docs/SocialDeck-v1.6-开发计划书.md` 与 `docs/SocialDeck-v1.61-开发计划书.md` 为未跟踪文件（其余干净）；`package.json:3` 与 `src-tauri/tauri.conf.json:4` 包版本仍为 `0.1.0`。

### 1.2 开发前置动作

1. 基线标签已推送到 `origin`（后续拉取请执行 `git fetch origin --tags`，勿覆盖既有标签）：
   - `v1.52` → `2ebc61a`（Linear UI 升级；原 `v1.53-ui` 同样指向 `2ebc61a`，保留防断链；Release 产物已下载校验于 `.build/release-v152/SocialDeck.exe`）
   - `v1.53` → `9a13be8`（品牌图标、任务栏图标与 Windows 快捷方式修复，当前开发基线；Release 产物位于 `SocialDeck.exe`）
2. 从 `9a13be8` 新建开发分支（建议 `feature/v1.6-startup-glass-gmail`），不要直接提交在 `feature/v1.52-mail-rail` 上。
3. 明确包版本号策略（保持 `0.1.0` 并在发布说明标注 `v1.6`，或在验收阶段统一升级 `package.json` + `tauri.conf.json` + `Cargo.toml`）。
4. 本轮严格只围绕 React 19 / Vite 7 / Tauri 2 / Rust / WebView2 现有架构改动，不引入重量级新依赖或状态管理框架。

---

## 2. 1.61 产品目标与独立回退开关

为满足“三项功能可分别验收、分别回退”，每项功能必须通过独立开关控制（默认可配置为编译期/运行时偏好，回退不影响另外两项）：

| 功能 | 开关标识（建议） | 默认/回退值 | 独立提交簇 |
| --- | --- | --- | --- |
| 启动提速 | `startup_mode`（`optimized` / `legacy`） | 回退 `legacy` 恢复原串行启动与全量恢复 | `startup/*` |
| 玻璃过渡 | `glass_transition`（`off` / `shell-backdrop` / `native-overlay`） | 失败或关闭系统透明效果时自动降级为 `off` 或 `shell-backdrop` | `glass/*` |
| Gmail 主入口 | `mail_entry_mode`（`gmail-primary` / `workspace`） | 若阶段 2 No-Go 或需回退，切回现有 `workspace` | `gmail/*` |

### 2.1 启动提速

首屏呈现优先级：

1. 原生窗口与匹配当前主题的底色（避免白闪/黑闪）
2. 左侧栏与基础交互框架
3. 当前工作空间的首个站点（尽可能与 shell 并行创建）
4. 首站完成导航并可交互

延后项：分屏副站、邮件数据库/通知后台 worker（`notifications.rs:254-270`）、非首屏页面 JS chunk（设置、工作空间、话术、通知中心、邮箱工作台）以及 Gmail WebView。

### 2.2 网页玻璃过渡

从 WhatsApp、X、Instagram、Telegram 或邮件入口切换时：

- 侧栏选中胶囊即时响应、平滑移动（不阻塞 `aria-pressed` DOM 提交）
- 内容区呈现短暂（120–150 ms）的半透明玻璃层与轻微边缘高光，**复用 `src/rail.css` 既有 Linear token**
- 动画异步叠加，不排队、不阻塞鼠标/键盘输入，连续切换只保留最后一个目标
- 严格遵循“减少动态效果”（`prefers-reduced-motion`）与 Windows“关闭透明效果”设置
- 无白闪、黑闪、串页、焦点丢失；不截屏、不缓存用户聊天/邮件画面

### 2.3 Gmail 主入口（以阶段 2 Go/No-Go 为前提）

- 第五个入口（保留 `Ctrl+5`）作为 Gmail 主入口（若阶段 2 判定 WebView2 登录可行）
- **保留原有 `MailWorkspacePage` 与旧邮箱数据**：将通用多账号/IMAP 管理移至二级入口（如 Gmail 顶栏“更多邮箱/管理账号”或设置页），升级不删除旧数据
- 每个工作空间使用独立 Gmail WebView2 数据目录，切换工作空间时严格隔离会话
- 离开 Gmail 返回原站点、分屏布局、分屏比例与键盘焦点
- 删除账号时同步关闭对应 WebView2 并清理其磁盘目录
- **合规红线**：禁止伪造 Chrome User-Agent、注入脚本劫持 Google 登录页、关闭 TLS/证书校验、或在客户端硬编码 OAuth Client Secret

---

## 3. 模型分工与共享文件所有权矩阵

沿用四角色分工，但明确**单文件主写入者**，避免并行冲突：

| 角色 | 负责方向 | 主写入文件（Exclusive Write Owner） |
| --- | --- | --- |
| **Astra** | 启动架构、WebView2 过渡层原生验证、Gmail 路线与安全边界决策、最终合并与验收 | `src-tauri/src/lib.rs`、`src-tauri/src/manager.rs`、`src-tauri/src/manager/panes.rs`、`src-tauri/src/native.rs`、`src-tauri/tauri.conf.json`、新增原生过渡模块（如 `src-tauri/src/transition.rs`） |
| **Neon** | 玻璃材质视觉规范、既有 token 复用、动效参数、浅/深主题、侧栏胶囊动画 | `src/rail.css`、`src/browser-deck.css`、`src/icons.tsx`、过渡层相关样式与视觉验证记录 |
| **Helium** | 交互状态机、快捷键、焦点恢复、懒加载拆包、Gmail 入口整合与旧邮箱二级入口 | `src/App.tsx`、`src/BrowserDeck.tsx`、`src/MailWorkspacePage.tsx`、`src/MailAccountsPage.tsx`、`src/i18n.ts`、`src-tauri/src/mail_accounts.rs`（仅 Delete 目录清理与白名单配置，经 Astra 审核） |
| **DeepSeek V4.1 Flash 1214** | 性能基线、测速脚本改进、自动化测试、独立回归与升级/回退验证 | `tests/performance.ps1`、`src-tauri/src/smoke/perf.rs`、`src-tauri/src/smoke/ui06.rs`（仅测试更新）、测试报告文档 |

规则：
- 如 Helium 需改 `manager.rs` / `native.rs` 的 Gmail 导航放行逻辑，提交最小补丁方案由 Astra 统一落盘合并。
- `src-tauri/Cargo.toml` 仅允许 Astra 修改；任何新增 crate 或 `tauri.conf.json` `capabilities` 变更需先在阶段设计中登记理由。

---

## 4. 关键技术风险与架构事实（代码已证实）

### 4.1 启动链路真实瓶颈（由代码定位）

1. **Shell 与首站完全串行**：`src-tauri/src/lib.rs:518-539` 先创建 `shell` 并等待 `native::verified(..., true)` 才启动 `view-manager` 线程；`src-tauri/src/manager.rs:773-779` 又必须等 React 执行 `bridge.connect()` 发出 `Event::Connect` 后，才第一次 `choose(self.deck.focused())` 创建首站 WebView2。
2. **分屏恢复时副站阻塞主站**：`src-tauri/src/manager/panes.rs:289-298` 先 `ensure(site)`，随后同步循环 `ensure(peer)`，直到副站 WebView2 创建与 `verified()` 全部完成才调用 `place()` 显示主站。
3. **后台邮件/通知同步抢占启动**：`src-tauri/src/manager.rs:234` 在 `Manager::new()` 中同步调用 `notifications::Hub::new()`；`src-tauri/src/notifications.rs:254-270` 只要 `mail/index.sqlite3` 存在就会立即打开 SQLite、读取偏好与音效列表，并 `refresh_workers()` 启动后台邮件同步线程。
4. **前端首包未拆包**：`src/App.tsx:18-23` 顶层静态导入了 `SettingsPage`、`WorkspacePage`、`SnippetsPage`、`NotificationCenterOverlay`、`MailWorkspacePage`（以及它静态导入的 `MailAccountsPage`），`dist/assets/index-*.js` 约 405.76 kB，`src/rail.css` 达 48 kB（含全部页面样式）。
5. **UI 线程同步 COM 校验与阻塞切换**：`manager/panes.rs:25-55` 与 `155-176` 在 `run_on_main_thread` 中串行执行 `hide()`/`set_bounds()`/`show()` 及 `visible_now()` 阻塞读回；`native.rs:42-67`、`165-379` 每次建站均跨线程同步等待 COM 回调（最长 8 秒）。
6. **启动期同步目录安全校验**：`lib.rs:449-469` 在 `host.show()` 之前同步执行 `Instance::claim`、`storage::preflight`、`workspace::Index::open` 与 `SettingsStore::open`，目前没有任何耗时埋点。

### 4.2 Gmail 内嵌 WebView2 已知冲突

1. **单源锁定**：`manager.rs:602-608`（内嵌）和 `701-707`（独立窗口）均强制 `target.origin() == allowed_origin`；`model.rs:30-45` 的 `Site::allows` 同样只放行单域名。Gmail 登录与 2FA 必经 `accounts.google.com` 等跨域跳转，不修改放行策略必定失败。
2. **生命周期缺失**：`native::attach_webmail`（`native.rs:383-489`）未挂载 `NavigationStarting`、`NavigationCompleted`、`ProcessFailed`、`GotFocus`；`embedded_webmail`（`manager.rs:196`）也未接入 `manager.rs:414-516` 的隐藏/降内存/崩溃恢复机制。
3. **目录未清理**：`mail_accounts.rs:1447-1464` 的 `Action::Delete` 不清理 `mail/web/<ws>/<account_id>` 目录；直接删除前必须先关闭对应 WebView2 句柄。
4. **Google 嵌入式 WebView 政策限制**：参考 <https://developers.googleblog.com/en/upcoming-security-changes-to-googles-oauth-20-authorization-endpoint-in-embedded-webviews/>；必须在阶段 2 用隔离测试账号实测，**禁止**未获结论前同时开发两套邮箱路线。
5. **既有 OAuth 资产**：`src-tauri/src/mail_client/oauth.rs` 已具备 PKCE / loopback / token 交换与刷新框架（`SUPPORT-MATRIX-v1.52.md:21` 已标明“可配置自有 Client”），可作为 No-Go 时的优先备选基座。

### 4.3 玻璃过渡与 WebView2 合成限制（Airspace 问题）

1. React DOM/CSS 只能画在 `shell` WebView2 内部；**已显示的原生 WebView2 子窗口位于 `shell` 上方**，普通 CSS `backdrop-filter` 无法覆盖在活跃网页画面之上。
2. 现有 `src/rail.css` 唯一视觉 token 基线：
   - 深色：`--color-bg-level-0: #08090a`、`--color-bg-level-1: #0f1011`、`--color-bg-level-2: #141516`、`--color-bg-level-3: #191a1b`
   - 浅色：`--color-bg-level-0: #edf3f6`、`--color-bg-level-1: #f9fbfc`、`--color-bg-level-2: #ffffff`
   - 既有动效：`--speed-quickTransition: 0.1s`、`--speed-highlightFadeOut: 0.15s`、`--ease-out-quart`、`--ease-out-expo`
   - 不得另造一套“石墨灰/冷白”平行 token。
3. 现有代码只在 `rail.css:1288`、`snippets.css:524`、`browser-deck.css:104` 监听了 `prefers-reduced-motion`；**尚未**读取 Windows“关闭透明效果”设置（如 WinRT `UISettings.AdvancedEffectsEnabled` 或 `EnableTransparency`）。
4. `smoke/perf.rs:11,130-168` 强制 200 次热切换单次 `<= 200 ms`（`aria-pressed` DOM 提交时延）；玻璃动画时长为 120–150 ms，**必须异步叠加且不阻塞状态提交或新请求抢占**。

---

## 5. 任务拆分与执行阶段

### 阶段 1：v1.53 性能基线与现状扫描（只读 + 基线测量）

**负责人：DeepSeek V4.1 Flash 1214**

- 严格不修改源码与配置文件；允许执行构建/测速命令并将临时报告写入 `.build/`。
- 注意：`ACCEPTANCE-v1.52.md:31` 已记录本机直接外网 `pnpm run test:perf` 曾因外网 TLS 不可用失败；因此若外网失败，必须同时用 `SOCIALDECK_LOCAL_PORT` 本地 loopback fixture 完成可重复基线测量，并如实标注区别。
- 历史参考值（v1.52 本地 fixture，`ACCEPTANCE-v1.52.md:32`）：`frame_ms=1507`、`shell_ms=1995`、200 次切换 median `26.40` / p95 `28.70` / max `29.70` ms、idle 31 进程 WS `829.8–885.6` MiB。本阶段需在 `9a13be8` 重新实测。
- 必须明确报告当前 `tests/performance.ps1` 和 `smoke/perf.rs` **未覆盖**的节点（如已有数据目录、真实可见窗口、首站创建、首站可交互、分屏恢复、邮件索引冷启动）。

### 阶段 2：Gmail WebView2 登录可行性 Spike（Go / No-Go 门禁）

**负责人：Helium（实测验证） + Astra（安全与路线拍板）**

使用隔离测试账号验证（**不得**使用真实主力账号或落盘凭据/Cookie/Token 到日志）：

1. 受控白名单方案设计（最小范围放行 `mail.google.com`、`accounts.google.com`、`myaccount.google.com` 及登录必需 HTTPS 子域，禁止放开任意外链）。
2. 在独立实验分支或最小原型中实测：首次打开 → Google 登录 → 2FA（短信/Authenticator/通行密钥）→ 收件箱 → 关闭重开会话保持 → 退出 → 重新登录 → 多工作空间账号隔离。
3. **Go / No-Go 门禁判定**：
   - **Go（路径 A）**：上述核心流程全部正常，无反机器人拦截或安全提示阻止登录 → 进入阶段 6 正式整合 Gmail 内嵌入口。
   - **No-Go（路径 B）**：Google 在嵌入式 WebView2 阻止首次登录或 2FA 失败 → **立即停止强行绕过**，改用已有 `mail_client/oauth.rs` 系统浏览器 OAuth 2.0 + IMAP/SMTP（或评估 Gmail API）路线，并在 `Ctrl+5` 中作为“受控 Gmail 视图/客户端”交付，或将 `mail_entry_mode` 保持为 `workspace` 并记录阻塞结论。

### 阶段 3：启动速度优化

**负责人：Astra（Rust/进程链路） + Helium（前端懒加载） + DeepSeek（埋点与对比测量）**

先补齐分段只读埋点（仅在 perf/smoke 环境变量开启时输出，零隐私信息）：

1. `process_start` → `preflight_done_ms`（`storage::preflight` / `Index::open` / `SettingsStore::open`）
2. `frame_ms`（原生窗口创建并设底色；同时提供可见窗口模式测量，不再只靠隐藏窗口）
3. `shell_ready_ms`（`shell` WebView2 `verified()` 完成）
4. `shell_connected_ms`（原 `shell_ms`，React `bridge.connect()`）
5. `first_site_created_ms` / `first_site_nav_start_ms` / `first_site_dom_ready_ms` / `first_site_completed_ms`
6. `split_peer_ready_ms`（分屏副站恢复完成）
7. `deferred_init_ms`（邮件索引与通知 worker 延后启动完成）

优化顺序（按预期收益降序）：

1. **首站与 shell 并行预创建（或提前触发）**：不再等 `Event::Connect` 才开始创建 `deck.focused()` WebView2；评估在 `shell` 启动的同时发起首站创建，确保 `verified()` 与竞态取消安全（若用户已切换或退应用则丢弃）。
2. **分屏异步恢复副站**：修改 `manager/panes.rs:289-298`，首站 `ensure(site)` 完成后立即 `place()` 显示主站（副栏显示轻量占位状态），再异步/后续事件创建 `peer`；期间用户切站/切空间/改布局立即通过递增代际号（generation/epoch）取消过期恢复。
3. **延后非首屏后台任务**：`notifications::Hub::new()`（`notifications.rs:254-270`）仅初始化内存结构，将 `hub.open()`（打开 `mail/index.sqlite3`、读音效列表、`refresh_workers()`）推迟到首站 `Completed`/可交互或空闲超时（如 3 s）之后，或首次打开通知/邮箱面板时触发。
4. **前端非首屏页面按需懒加载**：对 `src/App.tsx:18-23` 中 5 个非首屏大组件改为 `React.lazy` + `Suspense`，测量首包体积下降与 `shell_connected_ms` 变化；保留主题与语言 token 同步无闪烁。
5. **消除启动期不必要的同步阻塞**：审查 `lib.rs:455-539` 中 I/O 与 `host.set_title` / `verified()` 时序，确保单实例锁、目录防联接/TOCTOU 校验、工作空间隔离、退出持久化**一步不减**。

性能验收口径（同机、同 WebView2 版本、同 release 构建、至少 5 次采样取中位数）：

- **硬门槛（客户端可归因，本地 loopback fixture，冷/热数据目录分开报）**：
  - `shell_connected_ms`（原 `shell_ms`）中位数 `<= 1600 ms` 目标、`<= 2000 ms` 强制红线（且相对 v1.53 实测不回退）
  - `first_site_nav_start_ms`（进程启动至首站开始导航）相对 v1.53 实测中位数下降 **≥ 25%**
  - 分屏恢复场景下，主站首显耗时不再等待副站创建
  - 200 次热切换 `max_ms <= 200 ms`、`over_200 == 0`
  - 开启/关闭自动释放后的内存目标维持 `ws_MiB <= 1228.8`（1200 MiB）
- **观察项（真实外网可见窗口）**：记录真实四站冷启动到可交互中位数与 P95，明确标注网络 RTT 波动，不因外部网络抖动伪判客户端通过或失败。

### 阶段 4：玻璃过渡原型与原生可行性验证

**原生验证：Astra | 视觉设计：Neon**

必须先在真实可见 Windows 窗口中对比并二选一（受 `glass_transition` 开关控制）：

- **首选方案 A（原生透明覆盖层）**：独立 owned 透明分层覆盖层窗口（`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` 或 DirectComposition），精确对齐 `Layout::frame(deck, site)` 物理像素矩形。需实测：
  - 是否覆盖在 WebView2 子窗口上方且不阻挡鼠标/键盘/滚轮/IME 输入
  - 窗口拖动、缩放、最小化恢复、跨屏、100%/125%/150%/175% DPI 是否错位
  - 单栏、分屏（仅覆盖被替换栏）、折叠分屏边界是否精准
  - GPU 加速关闭与远程桌面环境下是否卡顿、白闪或黑闪
- **降级方案 B（shell 底衬玻璃过渡）**：若方案 A 在 DPI/合成/稳定性上未过关，则采用零原生窗口风险方案——仅在 `hide`→`show` 期间及冷加载等待时露出 `shell` 的半透明玻璃底衬、高光边框和侧栏选中胶囊滑动（明确告知用户：热切已加载网页时玻璃层不会盖在活跃网页画面之上）。

视觉与动效约束：

- 仅复用 `src/rail.css` 既有 `--color-bg-level-*`、`--speed-highlightFadeOut`（150 ms）、`--ease-out-quart` / `--ease-out-expo` token。
- 总时长 120–150 ms，禁止大面积长时间 `backdrop-filter: blur`；性能不足自动退化为半透明渐变 + 1px 边缘高光。
- 读取并响应 `prefers-reduced-motion` 以及 Windows“关闭透明效果”系统设置（如需新增 Tauri command，同步审查 `src-tauri/tauri.conf.json:10-11` 的 `capabilities`）。

### 阶段 5：切换交互与竞态保障

**负责人：Helium**

覆盖场景：
- 侧栏点击、`Ctrl+1..4`、`Ctrl+5` 进入/退出邮件入口、邮件入口返回原站点
- 连续快速点击多站、切换至正在加载/失败/崩溃/无响应页、重试失败页
- 单栏、分屏（只替换焦点栏/仅动画目标栏）、交换左右栏、拖窄折叠分屏
- 工作空间切换（**重点验证**：切空间瞬间取消过期分屏副站恢复与旧 Gmail/邮件视图）
- 设置/工作空间/话术/通知中心与邮件页互切
- 窗口最小化恢复、缩放时切换、断网后重试

交互硬规则：
- 选中胶囊与 `aria-pressed` 立即提交，不被 150 ms 玻璃动画阻塞
- 动画不排队，最后一次请求立即胜出，旧页面/旧恢复任务不得抢回焦点
- 失败可重试，冷页面有轻量加载态且不无限停留在模糊态

### 阶段 6：Gmail 主入口整合（仅阶段 2 Go 后执行）

**负责人：Helium | 安全与架构审查：Astra**

- 若阶段 2 为 **Go**：
  - 第五个入口文案/图标改为 Gmail，保留 `Ctrl+5`；原 `MailWorkspacePage`（多账号 IMAP/SMTP + 通用 Webmail）迁入二级入口（“管理其他邮箱”或设置内入口），**绝不删除旧邮箱数据或 `001→004` 迁移能力**。
  - 每个工作空间固定独立 Gmail WebView2 数据目录（校验防联接/TOCTOU，沿用 `storage::verified_dir` + `native::verified`）。
  - 补全 `native::attach_webmail`（或 Gmail 专属 attach）的 `NavigationStarting`、`NavigationCompleted`、`ProcessFailed`、`GotFocus`、`Ctrl+1..4` 返回与安全外链提示。
  - 改造 `mail_accounts.rs:1447-1464` 的 `Action::Delete`：先关闭运行中的对应 WebView2（等待句柄释放），再安全删除其 `mail/web/<ws>/<account_id>` 目录，处理重试与无符号链接校验。
  - 工作空间切换与退出：明确采用“切空间隐藏+降内存/超时释放（保留登录态），仅显式退出或删除账号时销毁清理”，避免每次切空间冷重登；接入 `mail_epoch` 防串空间。
  - 验证范围：收件箱、读信、搜索、写信、草稿、附件上传/下载（走 `transfers.rs` 安全保存）、退出、重登、重启会话保持、切回原站/分屏/焦点、多工作空间隔离。
  - 日志脱敏：禁止记录密码、验证码、Cookie、Token、邮件正文。
- 若阶段 2 为 **No-Go**：
  - 按阶段 2 结论切换到“外部浏览器 OAuth + 现有 `mail_client` IMAP/SMTP”或保持 `mail_entry_mode=workspace`，更新验收报告与用户说明，不阻断启动提速与玻璃过渡发布。

### 阶段 7：真实可见窗口与视觉验收

**负责人：Neon + Helium**

必须在真实可见 Windows 窗口中验收（DOM 单测和隐藏窗口 `smoke` 不可替代）：

| 场景 | 通过条件 |
| --- | --- |
| 浅色 / 深色主题 | 复用 Linear token，无过曝、灰雾、白闪或黑闪 |
| 100% / 125% / 150% / 175% DPI | 玻璃层/覆盖层与 WebView2 物理像素边界严丝合缝 |
| 单栏 / 分屏 / 折叠分屏 | 仅覆盖被切换栏；分割线拖动与缩放正常 |
| 冷页 / 失败页 / 崩溃页 | 有轻量加载/错误态，不无限模糊，可重试且不串回 |
| 快速连续切换 | 最终只落到最后一个目标，焦点正确 |
| 减少动态效果 & 关闭透明效果 | 动效缩短/关闭或自动降级 |
| Gmail（若 Go） | 登录、2FA、返回、分屏/焦点恢复、重启会话、空间隔离全部通过 |

### 阶段 8：独立全量回归

**负责人：DeepSeek V4.1 Flash 1214**

必跑检查清单：
- `pnpm run build`（记录 JS/CSS 分包大小变化）
- `pnpm run test:ui`
- `pnpm run test:rust`
- `cargo test --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --target-dir src-tauri/target --lib`
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
- `cargo clippy --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --all-targets --target-dir src-tauri/target -- -D warnings`
- `python tests/mail_migration.py -v`
- `pnpm run test:window`（同步更新 `smoke/ui06.rs` 覆盖新入口与回退模式）
- `pnpm run test:perf`（支持本地 loopback fixture 参数、全新目录与已有数据目录双场景、`MeasureRelease` 内存释放验证）
- 专项人工/半自动回归：200 次切换、1.53 已有数据无损升级、旧邮箱数据兼容、主题切换、150% DPI、工作空间隔离、最小化恢复、断网重试、退出重开、**三大开关分别回退验证**、NSIS 覆盖安装/卸载（若发安装包）

回归报告必须明确分类：**自动化通过 / 真实窗口通过 / 需要人工确认 / 当前环境无法验证 / 已知风险 / 可发布问题 / 阻塞发布问题**。

### 阶段 9：最终合并与发布裁决

**负责人：Astra**

根据回归证据逐项给出 **Go / Hold / Rollback** 裁决（启动提速、玻璃过渡、Gmail 入口三项独立判定），确认回退开关与 `v1.52`（`2ebc61a`，兼容别名 `v1.53-ui`）/ `v1.53`（`9a13be8`）回退路径有效，输出最终发布说明与已知限制。

---

## 6. 依赖顺序

```text
[前置] 基于 v1.53（9a13be8）切出 feature/v1.6-startup-glass-gmail
        ↓
并行：DeepSeek（阶段 1：1.53 性能基线与现状扫描）
      Helium  （阶段 2：Gmail WebView2 登录可行性 Spike）
        ↓
[门禁] Astra：拍板启动优化方案 + Gmail Go/No-Go 路线
并行：Astra（阶段 4：原生过渡层验证） + Neon（阶段 4：基于既有 token 的视觉规范）
        ↓
并行：Astra（阶段 3 Rust 启动优化 + 阶段 4 过渡层落地）
      Helium（阶段 3 前端懒加载 + 阶段 5 切换交互 + 阶段 6 Gmail 或备选整合）
      Neon（阶段 4 视觉与动效落地）
        ↓
Neon + Helium（阶段 7：真实可见 Windows 窗口验收）
        ↓
DeepSeek（阶段 8：全量回归与三大开关回退验证）
        ↓
Astra（阶段 9：分项发布裁决）
```

---

## 7. 修订后的第一阶段 Prompt

将以下内容交给 **DeepSeek V4.1 Flash 1214**：

```text
你负责 SocialDeck 1.61 的阶段 1：只读基线扫描与可重复性能测量。不修改任何源码、测试脚本或配置文件；允许执行现有构建/测速命令并将临时报告写入 .build/。

项目路径：C:\Users\Admin\Documents\SocialDeck
预期基线：单一主仓库 3698688050-pixel/SocialDeck，分支 feature/v1.52-mail-rail，HEAD 9a13be8（标签 v1.53；Linear UI 升级位于标签 v1.52 / 兼容别名 v1.53-ui，提交 2ebc61a）。

目标是为三个方向提供可核验基线：
1. 加快首次打开速度
2. 网页切换玻璃过渡
3. Gmail 主入口评估与落地

请完成以下工作：
1. 核对 Git 分支、HEAD、工作区状态、现有标签（含 `v0.1.0`、`v1.52`、`v1.53` 与兼容标签 `v1.53-ui`）及 3efcf00..9a13be8 提交关系。
2. 只读检查启动与切换链路：
   - src-tauri/src/lib.rs
   - src-tauri/src/manager.rs
   - src-tauri/src/manager/panes.rs
   - src-tauri/src/deck.rs
   - src-tauri/src/memory.rs
   - src-tauri/src/scheduling.rs
   - src-tauri/src/storage.rs
   - src-tauri/src/notifications.rs
   - src/main.tsx、src/App.tsx、src/BrowserDeck.tsx、src/rail.css、src/browser-deck.css
3. 梳理启动阶段当前已有埋点与缺失埋点：进程启动、preflight/索引/设置打开、原生窗口创建/可见、shell WebView2 验证完成、bridge.connect（shell_ms）、首站创建、首站开始导航、首站可交互、分屏副站恢复完成、邮件数据库与通知 worker 启动。
4. 检查 tests/performance.ps1、src-tauri/src/smoke.rs、src-tauri/src/smoke/perf.rs 与 docs/ACCEPTANCE-v1.52.md，明确当前脚本测了什么、没测什么（如隐藏窗口、空目录强制新建、未暴露 SOCIALDECK_LOCAL_PORT 参数等）。
5. 运行现有性能测试命令获取 9a13be8 实测数据（优先记录是否成功；若本机外网 TLS 不可用导致直连失败，改用 SOCIALDECK_LOCAL_PORT 本地 loopback fixture 复测并区分标注，严禁修改源码或脚本制造通过）。
6. 分别评估全新目录、已有数据目录、恢复分屏、首次无站点、已有邮件索引（mail/index.sqlite3）5 类场景；无法执行的场景注明具体原因。
7. 只读检查 Gmail 与现有邮箱/Webmail 实现：
   - src/MailWorkspacePage.tsx、src/MailAccountsPage.tsx、src/mail.ts
   - src-tauri/src/mail_accounts.rs（含 Action::Delete 是否清理目录）、src-tauri/src/mail_workspace.rs
   - src-tauri/src/mail_client/oauth.rs、src-tauri/src/manager.rs（open_embedded_webmail / open_webmail_window）、src-tauri/src/native.rs（attach / attach_webmail）、src-tauri/src/smoke/ui06.rs
   说明单源导航锁定、生命周期回调缺失、Ctrl+5 现有绑定与 OAuth 既有能力的关系。不要登录真实账号，不要读取凭据、Cookie、Token 或邮件正文。
8. 给出启动瓶颈排序（标注文件与行号）、Gmail 首次登录风险清单（区分已确认事实 / 合理推断 / 需实测未知项）及玻璃过渡架构风险（Airspace、既有 Linear token、EnableTransparency 缺失、与 200ms 压测阈值的冲突）。

输出严格包含 A–J 十节：
A. Git 基线
B. 当前启动流程与埋点缺口
C. 现有性能测试覆盖范围与盲区
D. 性能基线实测结果（区分历史 v1.52 参考与本次 9a13be8 新测）
E. 启动瓶颈排序
F. Gmail / 邮箱当前实现与风险
G. 玻璃过渡架构风险与既有 token 核对
H. 建议的下一步任务（含 Go/No-Go 前置项）
I. 未解决问题
J. 证据文件与行号清单

每条结论必须标注：[已观察] / [由代码推断] / [测试失败] / [尚未验证]。
最后只返回报告，不修改任何受版本控制文件。
```

## 8. 第一阶段完成标准

- 未修改任何受版本控制文件（仅允许 `.build/` 下临时构建/报告产物）
- 准确核实 Git 分支、HEAD、`v1.52` / `v1.53` / `v1.53-ui` 标签及未跟踪文件
- 完整画出启动链路（含 `connect()` 串行、副站阻塞、`Hub::open()` 同步打开 SQLite、前端静态 import）
- 明确区分 v1.52 历史数据与 9a13be8 新测数据、外网直连与本地 fixture 数据
- 明确指出 `open_embedded_webmail`/`open_webmail_window` 单源锁、`Action::Delete` 未删磁盘目录、`attach_webmail` 缺生命周期回调
- 明确指出 WebView2 Airspace 限制、既有 `rail.css` token 及 `200 ms` 压测口径关系
- 每条关键结论可追溯到具体文件路径与行号，未接触任何真实账号/凭据/Cookie/Token/邮件正文
