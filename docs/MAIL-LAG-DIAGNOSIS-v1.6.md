# SocialDeck 邮箱打开邮件/回复卡顿诊断报告

> 日期：2026-12-22  
> 分支：`feature/v1.6-extreme-perf`  
> 状态：**已修复（P0–P2），已重新编译并启动新版 `SocialDeck.exe`**

---

## 1. 运行时实测现象（已观察）

- 当前 `SocialDeck` 主进程 PID `8960`（启动时间 `2026/12/22 20:15:55`），CPU 累计 `15.50 s`。
- 系统内 `SocialDeck` + `msedgewebview2` 共 **61 个进程**，总工作集 **2,713.2 MiB（约 2.65 GiB）**（其中含其他使用 WebView2 的桌面程序进程，但最高两个 `msedgewebview2` 渲染进程分别占用 **314.9 MiB / 20.50 s CPU** 和 **246.4 MiB / 69.31 s CPU**）。

---

## 2. 根因排序（全部有代码与行号证据）

### 【P0｜头号元凶】`attach_webmail()` 漏改了全局 `WebResourceRequested("*")` 跨进程同步拦截

- **证据**：[src-tauri/src/native.rs:474-492](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/native.rs#L474-L492)
  ```rust
  core.AddWebResourceRequestedFilter(
      windows_core::w!("*"),
      COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
  )?;
  ```
- **原因**：极限性能第 1 步只把 **4 个社交站（`attach()`）** 的过滤范围收窄为 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT`，**漏掉了第 5 个 Gmail 站（`attach_webmail()`）**。
- **影响**：Gmail 是超重型 SPA，打开一封邮件或点击「回复」会并发触发大量 XHR/Fetch、JS、CSS、字体和图片请求。`ALL` 过滤器会把**每一个请求**都挂起，跨进程同步回调到 Rust **UI 主线程**并加锁 `header.lock()`，直接导致打开邮件/回复严重卡顿甚至假死。

### 【P0｜叠加堵塞】`liquid-glass` 慢速 60Hz 位图渲染与 Gmail 抢占同一个 UI 主线程

- **证据**：[src-tauri/src/transition.rs:268-285](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L268-L285)、[src-tauri/src/transition.rs:205-266](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L205-L266)
- **原因**：切换到 Gmail 时，`transition.rs` 在 UI 主线程启动 `16 ms` 一次的 `WM_TIMER`（持续 `950 ms`），每帧 `CreateCompatibleDC` + `CreateDIBSection` 逐像素合成并调用 `UpdateLayeredWindow`。
- **影响**：切换刚进入 Gmail、以及 Gmail 并发请求回调 `UI 主线程` 时，两者在同一个线程上相互阻塞，放大卡顿感。

### 【P1】`--js-flags=--optimize-for-size` 压慢 Gmail 的 V8 JIT 编译

- **证据**：[src-tauri/src/memory.rs:17-20](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/memory.rs#L17-L20)、[src-tauri/src/manager.rs:686](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L686)
- **原因**：Gmail WebView2 默认开启了 `--js-flags=--optimize-for-size`，会让 V8 更偏向压缩代码体积而非执行速度。
- **影响**：在 Gmail 首次打开邮件正文、富文本回复编辑器初始化等 JS 密集操作时会有额外卡顿。

### 【P1】Gmail `attach_webmail()` 缺少生命周期回调与独立白名单细节

- **证据**：[src-tauri/src/native.rs:388-499](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/native.rs#L388-L499)、[src-tauri/src/manager.rs:688-696](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L688-L696)
- **现象**：
  - `attach_webmail` 没有挂载 `NavigationStarting` / `NavigationCompleted` / `ProcessFailed` / `GotFocus`，无法感知 Gmail 是否加载完成、崩溃或无响应。
  - `on_new_window` 仅在 `gmail_mode && allows_gmail_url(&url)` 时内嵌 `Navigate`，非 Google 域弹窗或特殊附件/认证子域会被 `SetHandled(true)` 拦截或转外链，可能导致某些「打开/回复/附件」操作没反应。

---

## 3. 建议修复顺序（最小改动、立竿见影）

1. **【P0，必改】** 将 `src-tauri/src/native.rs:474-477` 的 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL` 改为 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT`（与 4 个社交站保持一致），立刻解除 Gmail 所有静态资源/API 的同步 UI 线程阻塞。
2. **【P0】** 优化 `transition.rs` 的 `liquid-glass`：将 `CreateCompatibleDC`/`CreateDIBSection` 改为复用缓存位图（避免每 16ms 分配/销毁一次），或把定时器间隔放宽至 `24–33 ms`（30–40 fps），显著降低 UI 线程压力。
3. **【P1】** 对比测试 Gmail 启动参数去掉 `--js-flags=--optimize-for-size`（已有环境变量开关 `SOCIALDECK_JS_OPTIMIZE_SIZE=0` 可直接验证，无需改代码）。
4. **【P2】** 为 `attach_webmail` 补齐 `ProcessFailed` 与 `NavigationCompleted` 回调，便于在页面真正无响应时提示重试。

---

## 4. 下一步验证方式

先在不改代码的情况下，可直接用环境变量对比 `--optimize-for-size` 的体感差异：

```powershell
$env:SOCIALDECK_JS_OPTIMIZE_SIZE = '0'
.\SocialDeck.exe
```

## 5. 修复落地记录（2026-12-22）

1. **【P0】收窄 `attach_webmail()` 资源拦截**：[native.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/native.rs) 中将 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL` 改为 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT`，解除 Gmail JS/CSS/图片/XHR 请求对 UI 主线程的同步阻塞。
2. **【P0】复用 `liquid-glass` 离屏位图并降频至 ~36 fps**：[transition.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs) 新增线程局部 `SurfaceCache`（复用 `HDC`、`HBITMAP` `DIBSection` 与 `SheenLut`），非圆角行改为无分支快路径，`WM_NCDESTROY` 时安全释放；定时器间隔从 `16 ms` 放宽至 `28 ms`。
3. **【P1】Gmail 默认关闭 `--js-flags=--optimize-for-size`**：[memory.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/memory.rs) 新增 `webmail_browser_args(gmail_mode)`，[manager.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs) 在 `gmail_mode` 下默认不使用 `--optimize-for-size`（仍可用 `SOCIALDECK_JS_OPTIMIZE_SIZE=0|1` 手动覆盖）。
4. **【P2】补齐 `attach_webmail()` 生命周期回调**：[lib.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/lib.rs)、[native.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/native.rs)、[manager.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs)、[panes.rs](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager/panes.rs) 新增 `Event::WebmailSignal`，挂载 `NavigationStarting`、`NavigationCompleted`、`ProcessFailed`（不记录 URL/正文/凭据）；加载完成触发 `transition::finish_loading()`，崩溃/无响应触发 `transition::cancel()` 并仅输出固定错误分类。

### 验证结果

- `cargo fmt --check`：通过
- `cargo clippy --features smoke --all-targets -- -D warnings`：零警告通过
- `cargo test --lib --release`：**92/92 通过**（新增 `liquid_glass_fast_path_reuses_lut_and_clips_corners`）
- `cargo test --features smoke --test window round02_mail_view_and_embedded_webmail`：**通过**（9.86 s）
- 已重新编译并覆盖 [SocialDeck.exe](file:///C:/Users/Admin/Documents/SocialDeck/SocialDeck.exe) 与 `.build/release-v1.6/SocialDeck.exe`（`15,660,032` 字节，SHA-256 `194D99B0121C6020F30BBFA50CAFC8C28F5EAEF91C0C5A4195FF127871CA140F`）并启动新进程（PID `23656`）。
- 待人工验证：真实 Gmail 登录状态下打开邮件正文、点击回复与附件操作是否流畅；若仍遇到非 Google 域弹窗导致的特定操作无响应，需单独补充白名单分析。
