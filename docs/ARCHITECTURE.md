# SocialDeck 架构

> 以下主体记录最初的原型。1.5 的空间、双栏和交付状态见 [07 验收记录](ACCEPTANCE-v1.5.md)，之后的后台网页管理见 [内存说明](MEMORY.md)。

## 目标与边界

SocialDeck 是 Windows x64 桌面原型，第一目标是在一个窗口中切换四个官方网页，同时让每站使用独立、持久的浏览上下文。它不实现多账号、分屏、统一收件箱、跨平台搜索、AI 翻译、自动回复或独立代理。语音/视频通话不是验收项。

当前代码只完成第一阶段的主要基础能力和设置页；第二阶段导航工具栏、下载、托盘、通知等尚未实现。未完成风险集中记录在 [独立代码审查](REVIEW.md)。

## 组件

```mermaid
flowchart LR
  UI[React 本地侧栏<br/>src/App.tsx] -->|invoke 命令| API[Tauri 命令与权限校验<br/>src-tauri/src/lib.rs]
  API -->|Control 事件队列| M[Rust 窗口管理器<br/>src-tauri/src/manager.rs]
  M -->|Channel Snapshot| UI
  M -->|add_child / bounds / show / hide| H[原生 host 窗口]
  H --> S[本地 shell WebView2]
  H --> W[WhatsApp WebView2]
  H --> X[X WebView2]
  H --> I[Instagram WebView2]
  H --> T[Telegram WebView2]
  UI --> P[设置页面<br/>src/SettingsPage.tsx]
  M --> N[原生 WebView2 回调<br/>src-tauri/src/native.rs]
  API --> ST[SettingsStore / settings.json]
  M --> LS[LastSite / last-site]
```

- **`host`**：空的 Tauri 原生窗口；`host.show()` 在创建第一个 WebView2 shell 之前执行，让用户在等待 WebView2 初始化时先看到带背景色和启动标题的窗口。
- **`shell`**：加载打包的 React 页面，数据目录为 `<app_data>/profiles/shell`。普通模式只占左侧 112 个逻辑像素；设置模式占据整个客户区。
- **站点视图**：标签固定为 `whatsapp`、`x`、`instagram`、`telegram`，目录为 `<app_data>/profiles/<标签>`。每个视图使用 `WebviewUrl::External` 打开固定的官方入口。
- **窗口管理器**：独立线程 `view-manager` 串行管理创建、切换、设置页、重试、退出、定时保存和资源降级。视图已创建后的切换把边界、显隐、可见性核验和焦点操作合并为一次 `run_on_main_thread` 调度。

## 启动与切换流程

1. `setup` 创建 `host`，读取 `SettingsStore`，选择与已保存主题对应的原生启动背景色，显示窗口后调用 `Window::add_child` 创建 `shell`，最后设置标题 `SocialDeck`。
2. React `App` 调用 `bridge.connect()`。Rust `connect` 返回当前主题偏好，并把 `Channel<Snapshot>` 交给窗口管理器。
3. 管理器首次连接时读取 `last-site`，选择上次平台；缺失或非法时回到 WhatsApp。站点视图先在客户区外创建并隐藏，避免未准备好的窗口闪现。
4. 平台按钮只发送固定枚举。管理器用 `Control.pending.choice` 合并新请求：已有操作进行中时，新选择覆盖旧选择；旧操作完成时若已过期就回滚，随后处理最新选择。
5. `Snapshot` 包含 `active`、`target`、`phase`、`host`、`blocked`、`saved`、`panel`。React 只依据 `active` 高亮平台，状态提示对应 `target`，因此切换中仍能保留旧站高亮。
6. 切换使用 `last-site` 的去抖保存：停止切换 350 ms 后写入；正常退出前立即补写。`saved=false` 会显示「未保存选择」。

### 状态与异常

加载阶段：`creating`、`loading`、`partial`、`ready`、`failed`、`crashed`、`timeout`、`storage`、`display`。创建、加载中为进度状态；`partial` 及后续状态显示重试。Rust 只把成功完成且 HTTP 状态小于 400 的导航标记为 `ready`；页面加载不等于已登录。

`native.rs` 注册 WebView2 的导航开始、DOMContentLoaded、导航完成和进程失败回调。当前已处理浏览器/渲染进程退出（`crashed`）及渲染进程无响应（`unresponsive`），见 [R-02](REVIEW.md#r-02)。

## 设置与偏好存储

### `settings.json`

- 位置：`app_local_data_dir()/settings.json`，Windows 默认 `%LOCALAPPDATA%\app.socialdeck.desktop\settings.json`。
- 内容：`{"theme": "system" | "light" | "dark"}`，由 `SettingsStore` 用互斥锁串行更新。
- 写入：先写 `settings.json.tmp`，`fs::rename` 替换正式文件；写入失败不更新内存缓存。
- 读取：`NotFound` 与损坏 JSON 回退 `system`（保留原文件）；其他读取 I/O 错误返回 `load_failed`，并在打开设置或点击「重新读取」时重新读取，见 [R-01](REVIEW.md#r-01)。

### `last-site`

- 位置：同上根目录的 `last-site`，内容是四个平台标签之一。
- 调度：`LastSite` 合并 350 ms 内的选择；文件 IO 在管理器线程串行执行。
- 退出：正常退出前 `flush_selection_on_exit()` 会补写待保存或曾保存失败的站点，见 [R-04](REVIEW.md#r-04)。
- 异常终止：在去抖窗口内强制结束可能恢复较早站点；这是已记录取舍。

## 安全与权限边界

- Tauri capability `local-shell` 只绑定 `webviews: ["shell"]`，仅开放 `connect`、`select_site`、`retry_site`、`open_settings`、`close_settings`、`get_preferences`、`save_preferences`；命令入口还会检查视图标签和当前页面是否为本地 shell。
- 站点视图不接受任意 URL、路径、脚本或文件参数；Rust 站点表决定固定目录和入口。站点顶层导航只允许对应官方 HTTPS 主机和 443 端口。
- `on_new_window` 当前一律拒绝。未确认的跨站登录跳转/弹窗也会被拦截；外部浏览器尚未接入，详见 [开发进度](DEVELOPMENT.md)。
- 不向真实站点注入测试脚本。`smoke` 测试只点击本地 React 侧栏，不读取远程页面内容。
- 用户始终在官方页面完成登录验证。侧栏不显示账号凭据、验证码、令牌或未读消息数。
- 当前没有单实例锁，也没有首次联网前的 `UserDataFolder` 核验；这是设计文档中已标为待实现的风险，不能把现有测试当作已通过隔离验收。

## 性能设计

- 管理器无待办时 `recv()` 阻塞等待，不再每秒轮询；超时只在加载超时、延迟保存或后台内存调度到期时设置。
- `Snapshot` 与上次发布相同则跳过发送；React 对未变化的平台按钮使用 `memo`。
- 设置页打开时隐藏当前站点并让 shell 占据整个客户区；返回时先恢复 shell 窄栏，再显示当前站点。
- 按站点记录隐藏时间。2 秒后请求 `SetMemoryUsageTargetLevel(LOW)`，5 秒后对空闲网页所属的独立 WebView2 环境尝试一次工作集回收，显示前恢复 `NORMAL`。默认不挂起或销毁网页。仅用户确认手动释放或开启该空间的自动释放后才关闭布局之外的网页。该策略依赖每个站点独占环境，若未来采用共享环境，需要重做进程筛选。
- 性能数据与测量条件见 [开发进度](DEVELOPMENT.md#性能记录)。测量脚本已支持硬断言并输出结构化报告，见 [R-03](REVIEW.md#r-03)。

## 测试结构

| 层级 | 位置 | 覆盖 |
| --- | --- | --- |
| Rust 单元测试 | `src-tauri/src/settings.rs`、`scheduling.rs`、`model.rs`、`lib.rs` | 偏好原子读写/失败回滚、选择合并与失败补写、布局边界、控制竞态 |
| React 交互测试 | `src/App.test.tsx`、`src/test/FakeBridge.ts`、`src/test/setup.ts` | 设置主题保存/回滚/重试、设置开关、侧栏高亮与重试；隔离桥接替代 Tauri IPC |
| 真实双进程测试 | `src-tauri/tests/window.rs`、`src-tauri/src/smoke.rs` | 隐藏宿主上的四站加载、切换复用、设置全宽/恢复、立即退出再启动 |
| 性能采样 | `src-tauri/src/smoke/perf.rs`、`tests/performance.ps1` | 本地按钮到 React 提交耗时、进程树内存与恢复；不连接真实账号 |

## 当前缺口

1. 实现单实例与运行时目录核验，补充路径/权限测试。
2. 由用户在官方页面完成真实登录，再填写四站验收表；验证 150% 缩放及连续 8 小时稳定性。
3. 之后再实现第二阶段日常操作与 NSIS 安装包。
