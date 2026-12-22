# SocialDeck 1.6 阶段 5：切换交互核对与验收记录

> 日期：2026-12-22  
> 分支：`feature/v1.6-startup-rust-astra`（基于 `9a13be8`）  
> 负责人：Helium

## 1. 场景覆盖状态

| 场景 | 实现证据 | 当前状态 |
| --- | --- | --- |
| 点击侧栏切换 | `src/App.tsx` `PlatformButton` → `bridge.selectSite`；装饰胶囊 `.rail-capsule` 跟随 `aria-pressed` | 【已通过】`test:ui`、`test:window` |
| `Ctrl+1` 到 `Ctrl+4` | `src/App.tsx:482-486`、`src-tauri/src/native.rs:90-92` | 【已通过】`test:window`（`round04`、`round02`） |
| `Ctrl+5` 进入邮箱入口 | `src/App.tsx:487-491`、`src-tauri/src/native.rs:93-95`；因阶段 2 Gmail 为 Hold，当前仍进入 `MailWorkspacePage` | 【已通过（现有邮箱）】`round02_mail_view_and_embedded_webmail`；Gmail 主入口待阶段 2 Go |
| 邮箱/Gmail 返回原站点 | `MailWorkspacePage` `onClose` / `Ctrl+1..4` 恢复原分屏与焦点 | 【已通过（现有邮箱）】`round02` |
| 连续点击多个站点 | `Control.choose` 合并待处理请求，`superseded()` 丢弃过期切换；`transition.rs` 单计时器直接替换目标，动画不排队 | 【已通过】Rust 单测 `coalesces_choices_and_stops_on_exit`、`glass_overlay`、`manages_views_across_two_processes` |
| 切换到正在加载的网页 | `Phase::Creating` / `Phase::Loading` 轻量状态展示，不无限停留模糊态 | 【已通过】`test:ui`、`manages_views_across_two_processes` |
| 切换到失败网页与重试 | `retry_site` 重建单栏视图，不影响分屏另一栏 | 【已通过】`round04_split_navigation_and_transfers` |
| 单栏和分屏 | `Layout::frame`、分屏交换、比例调整、窄窗折叠；仅覆盖被替换栏，双栏同时可见时不触发遮罩 | 【已通过】`round04`、`glass_overlay` |
| 工作空间切换 | 递增 `recovery_generation` 取消过期副站恢复，清理 `deferred_init_due` 与旧内嵌邮箱 | 【已通过】`isolates_workspaces_and_language`、`round02`、`round04` |
| 设置页与邮箱页之间切换 | `Panel::Settings` / `Panel::Mail` / `Panel::Rail` 显隐与恢复；`round04` 已补返回后活动栏断言 | 【已通过】`round04`、`round02` |
| 窗口最小化后恢复 | `Layout::new` 返回 `None` 时 `transition::cancel()` 收起覆盖层 | 【已观察（代码）】真实桌面人工复验待补 |
| 窗口缩放时切换 | `WindowEvent::Moved` / `Resized` 联动 `transition::follow_owner()` / `resize()` | 【已通过】`glass_overlay`、`round04` |

## 2. 交互硬规则核对

- **选中反馈立即出现**：`aria-pressed` 与 `.rail-capsule` 由 React 立即提交，不被 150 ms 玻璃动画阻塞。
- **动画不排队**：`src-tauri/src/transition.rs` 复用单个分层窗口和单个 `WM_TIMER`，新切换直接覆写目标。
- **最后一次请求优先**：`Control.pending.choice` 合并并发选择，`superseded()` 拦截过期提交。
- **旧网页不抢回焦点**：后台宿主忽略 WebView2 的 `GotFocus` 信号（`src-tauri/src/manager/panes.rs:364-375`）。
- **取消切换保持当前可用页面**：`position(&changes, true)` 在失败或过期时回滚布局并取消覆盖层。
