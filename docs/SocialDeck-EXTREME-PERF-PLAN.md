# SocialDeck 极限性能与内存优化方案（−50% 内存 / 切换逼近 100× / 首开提速）

> 日期：2026-12-22  
> 当前分支基线：`feature/v1.6-startup-rust-astra`（基于 `9a13be8`，保留 `v1.53-ui` 标签回退点）  
> 文档性质：纯方案与执行 Prompt，未修改任何源码或运行测试。  
> 数据口径：基线数字均来自本会话已实测结果（Windows 11 26100、AMD Ryzen 7 7840HS、WebView2 `158.0.4370.45`、release 构建、本地 88B HTTP/1.1 回环页）；预估收益为机制推算，实施后必须以实测为准。

---

## 1. 目标可行性评估

| 指标 | 当前实测基线（本地回环页） | 极限目标 | 工程判定 |
| --- | --- | --- | --- |
| **内存占用 −50%** | 31 进程；`ws_MiB` **839–928 MiB**；`commit_MiB` **1177–1284 MiB**（历史真实登录后 1.25–1.77 GiB WS / 2.07 GiB Commit） | **≤ 10–14 进程**；`ws_MiB` **≤ 440 MiB**；`commit_MiB` **≤ 600 MiB** | **完全可行**（最大冗余来自 5–6 套重复的 WebView2 进程树） |
| **热切换时间 ÷100** | `median` **27.3–32.7 ms**、`p95` **30.5–42.4 ms**（偶发 **3.1–4.2 s** 毛刺） | **0.27–0.33 ms** | **拆两层看**：<br>• **逻辑/状态切换**（点击到 UI 反馈）：**可逼近 0.3–1 ms（30×–100×）**<br>• **屏幕像素呈现**：**物理不可能**（60Hz 一帧 = `16.67 ms`，120Hz = `8.33 ms`，240Hz = `4.17 ms`） |
| **首次打开时间 ÷100** | 本地页 **911–969 ms**（`preflight` ~70 + `frame` ~15 + `shell` ~380 + 前端 `connect` ~75 + 首站创建 ~340 + 导航 ~45）；真实外网再加 1–10 s | **~9.1 ms** | **冷进程启动物理不可能**（光 Win32 进程拉起 + 创建 WebView2 + TLS 握手就远超 9 ms）。<br>• **冷启动极限**：可压到 **150–300 ms（3×–6×）**<br>• **托盘常驻“唤醒即开”**：可做到 **5–16 ms（60×–180×，体感达标）** |

---

## 2. 内存占用减少 50% 方案

### 2.1 【P0｜最大收益】共享 WebView2 Environment + 多 Named Profile
- **根因**：当前 `src-tauri/src/lib.rs:518-529` 的 `shell` 与 `src-tauri/src/manager.rs:319-349`、`manager.rs:673-701` 的各站点、Gmail 各自传入独立的 `data_directory()`，导致 WebView2 拉起 **5–6 套独立 Environment** = 5–6 个 Browser 进程 + 5–6 个 GPU 进程 + 5–6 个 Network/Storage 进程 + 各站 Renderer = **31 个进程**。
- **方案**：
  - 改为**全局单一 `UserDataFolder`**（单 Browser / 单 GPU / 单 Network 进程）。
  - 每个「工作空间 × 平台（含 Gmail）」使用 `ICoreWebView2Environment10` + `ICoreWebView2ControllerOptions::put_ProfileName()` 创建独立 **Named Profile**，保持 Cookie、localStorage、IndexedDB、Service Worker 严格隔离。
  - 增加独立回退开关：`SOCIALDECK_ENV_MODE=isolated|shared`（默认先保留回退能力，做好旧目录无损迁移）。
- **预估收益**：进程数 `31 → 9–12`；空闲 `ws_MiB` 预计下降 **35%–50%**、`commit_MiB` 下降 **40%–55%**。
- **代价与风险**：
  - `src-tauri/src/native.rs:42-67` 的 `verified()` 目前只校验 `UserDataFolder`，需升级为同时校验 `UserDataFolder`、`ProfileName` 和 `ProfilePath`（防联接/重解析点校验一步不减）。
  - `src-tauri/src/memory.rs` 当前依赖“独占环境”筛选进程做 `K32EmptyWorkingSet`，需迁移为基于 `MemoryUsageTargetLevel` 与 `TrySuspend`。
  - 极端情况下 Browser 进程崩溃会影响同环境所有站点（Renderer 崩溃仍按站点隔离）。
  - 需核实 `tauri-runtime-wry` / `wry` 是否透出 `profile_name`，否则通过 `webview2-com` 直接调用 `CreateCoreWebView2ControllerWithOptions`。

### 2.2 【P1】后台站点 `TrySuspend` 三级休眠
- **现状**：`src-tauri/src/memory.rs:17-20` 已禁用 `BackForwardCache`/`Prerender2`/`SpareRendererForSitePerProcess` 并开启 `--js-flags=--optimize-for-size`；但隐藏后只设 `LOW` 目标与 `K32EmptyWorkingSet`，**没有挂起 JS 与定时器**。
- **方案**：对未在分屏中显示、无下载/通话且未列入“保持后台通知”白名单的页面执行三级休眠：
  1. 隐藏 `2 s`：`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`
  2. 隐藏 `15 s`：`ICoreWebView2_3::TrySuspend()` 冻结 JS 与渲染（保留 DOM/滚动位置，恢复 **< 50 ms**）
  3. 隐藏 `180 s`（或超出总内存预算）：销毁 `WebView2` 保留占位状态，切回时走热缓存重载

### 2.3 【P1｜可选 v2.0】原生 Win32/D2D 侧栏替代常驻 `shell` WebView2
- **根因**：常驻 `shell` WebView2 仅用于渲染侧栏与顶栏，占用约 **100–180 MiB** 内存与 **340–450 ms** 冷启动时间。
- **方案**：将侧栏、顶栏、液态玻璃胶囊和过渡层迁至原生 Win32 + Direct2D / DirectComposition；设置、话术、通知中心、其他邮箱改为按需弹出临时 WebView2（用完销毁）。
- **预估收益**：再省 **100–180 MiB** 内存与 **~400 ms** 冷启动时间，动画直达显示器原生 120/240Hz。

---

## 3. 热切换时间逼近 100× 方案

### 3.1 【P0｜根治毛刺】移除全局 `WebResourceRequested("*")` 跨进程同步拦截
- **关键发现**：`src-tauri/src/native.rs:277-295` 与 `native.rs:461-479` 给每个 WebView2 注册了：
  ```rust
  core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
  ```
  每个 JS、CSS、图片、字体、XHR、WebSocket 请求都要跨进程同步回调 Rust UI 线程并加锁 `header.lock()`，极可能是偶发 **`3.1–4.2 s` 切换毛刺**及真实重型站点加载慢的主因之一。
- **方案**：
  - 首选改用 `ICoreWebView2EnvironmentOptions::put_Language` / `--lang=<bcp47>` 在环境或 Profile 级设置语言（**零运行时 IPC 开销**）。
  - 若需单站语言覆盖，过滤范围收窄为 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT`，并用无锁原子索引替代 `Mutex`。

### 3.2 【P0】切换关键路径“零同步阻塞” + 前端乐观提交
- **现状**：实测 `27–32 ms` 包含 `React click → IPC → manager 线程 → run_on_main_thread → hide() → visible_now() → set_bounds() → show() → visible_now() → Channel → flushSync → MutationObserver`，其中 `src-tauri/src/manager/panes.rs:29,45` 的两次 `visible_now()` 为同步 COM 读回。
- **方案**：
  1. **前端零等待乐观提交**：点击/`Ctrl+1..5` 立即更新 `aria-pressed` 与 `.rail-capsule`（**< 0.3 ms**），IPC 失败/被取消再回滚。
  2. **移除热路径 `visible_now()` 同步读回**：信任 `hide()/show()` 返回结果，仅异常或诊断模式读回。
  3. **UI 线程快通道**：已创建的 Tab 切换直接走 UI 线程显隐/切焦点，消除双倍跨线程跳转。

### 3.3 【P0】热切避免 `set_bounds` 重排
- 单栏模式下所有已创建站点保持相同物理矩形，窗口 `Resized` 时只更新当前可见项（隐藏项延迟到显示前对齐）；热切只做 Z-Order / `IsVisible` 原子切换，避免 Chromium 反复重排和重建合成面。

### 3.4 【P1】拆分性能指标口径
- `switch_input_to_ui_ms`：逻辑/UI 状态响应（目标 **≤ 0.5 ms**）
- `switch_to_present_ms`：实际像素呈现（受 VSync 限制，目标 **≤ 1 帧**）
- 液态玻璃过渡保持全异步叠加、不排队、不阻塞输入。

---

## 4. 首次打开时间极速方案

| 层级 | 优化手段 | 针对节点 | 预估改善 |
| --- | --- | --- | --- |
| **L1** | 托盘常驻 + 关窗最小化到托盘 + 全局热键唤醒（可选开关） | 全部启动链路 | 再次打开 **5–20 ms（体感 ~100×）** |
| **L2** | 原生 D2D 外壳取代常驻 `shell` WebView2 | `shell_ready_ms` + `shell_ms`（~450 ms） | 原生窗口/侧栏 **< 30 ms** 可点击，首站并发创建，冷启砍掉 **~400–450 ms** |
| **L2** | 共享 WebView2 Environment | `first_site_created_ms`（~340 ms） | 第 2–5 站创建从 **~340 ms → 20–50 ms** |
| **L3** | 收紧 `WebResourceRequested("*")` + A/B 评估移除 `--js-flags=--optimize-for-size` | 真实重型站点首屏（1–10 s） | 消除全资源 IPC 阻塞并恢复 V8 JIT 编译速度 |
| **L3** | 精简 `storage::preflight` 同步 I/O，异步检查备份与非首屏索引 | `preflight_done_ms`（66–81 ms；冷盘 1450 ms） | 目标压至 **< 15 ms**（显著减轻冷盘毛刺） |
| **L4** | 保留 V8 Code Cache + 已启用站点 `preconnect` | 外网冷启动 RTT | 缩短 DNS/TLS/首屏脚本耗时 |

---

## 5. 分阶段实施顺序

1. **第 1 步（低风险，立竿见影）**：收紧/移除 `WebResourceRequested("*")` + 去掉切换热路径 `visible_now()` 同步读回 + 前端乐观提交 + 排查定位 `3.1–4.2 s` 偶发毛刺。
2. **第 2 步（内存 −50% 核心）**：实现共享 WebView2 Environment + Named Profile（带 `SOCIALDECK_ENV_MODE=isolated|shared` 回退开关与升级后的 `native::verified()` 校验）+ `ICoreWebView2_3::TrySuspend()` 三级休眠 + A/B 评估 `--optimize-for-size`。
3. **第 3 步（体感百倍秒开）**：可选托盘常驻/全局热键唤醒 + 精简冷启动 `preflight` 同步 I/O + 拆分 `switch_input_to_ui_ms` 与 `switch_to_present_ms` 指标。
4. **第 4 步（可选 v2.0 终极架构）**：原生 Win32 + Direct2D/DirectComposition 外壳替代常驻 `shell` WebView2。

---

## 6. 必须守住的安全与兼容边界

1. **隔离不降级**：共享 Environment 必须同时核验 `UserDataFolder`、`ProfileName`、`ProfilePath`（防联接/重解析点/硬链接）；旧 `profiles/<site>` 与 `mail/web/<ws>/<id>` 无损兼容，禁止静默删除用户数据。
2. **后台不断联**：`TrySuspend` 绕过分屏可见页、下载中页面、通话/录音页与用户标记“保持后台通知”的站点。
3. **独立回退**：`SOCIALDECK_ENV_MODE`、`SOCIALDECK_GLASS_TRANSITION`、`SOCIALDECK_MAIL_ENTRY_MODE` 互不耦合，任意一项异常可单独关闭回退。
4. **不夸大指标**：冷启动、托盘唤醒、本地回环、真实外网、逻辑响应与像素呈现分开测量与汇报；每次改动均需通过 `pnpm run build`、`pnpm run test:ui`、`cargo test --lib --release`、`pnpm run test:window` 与多轮 `test:perf`。

---

## 7. 可直接复制的执行 Prompt

```text
你负责 SocialDeck 极限性能与内存优化（第 1–3 步，先不做第 4 步原生 Win32 外壳重构）。

项目路径：C:\Users\Admin\Documents\SocialDeck
基线分支：feature/v1.6-startup-rust-astra（保留 v1.53-ui 标签与现有回退开关）
参考文档：
- docs/SocialDeck-EXTREME-PERF-PLAN.md
- docs/STAGE3-STARTUP-PROGRESS-v1.6.md
- docs/STAGE4-GLASS-PROGRESS-v1.6.md

先开独立分支（如 feature/v1.6-extreme-perf），按以下顺序分步落地，每完成一步先跑测试并汇报实测数据，不要跳过验证：

### 第 1 步（低风险，根治毛刺与切换延迟）
1. 检查 src-tauri/src/native.rs:277-295 与 461-479 的 AddWebResourceRequestedFilter("*", COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)：
   - 首选改为环境级语言设置（--lang 或 ICoreWebView2EnvironmentOptions::put_Language）；
   - 如需单站点语言覆盖，收窄为 COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT，并用无锁原子类型替代 Mutex。
2. 检查 src-tauri/src/manager/panes.rs:25-55 的 hide()/show() 与两次 visible_now() 同步读回：
   - 仅在异常或诊断模式读回，热路径直接信任 HRESULT；
   - 单栏已创建站点保持同矩形，热切避免反复 set_bounds 重排。
3. 前端 src/App.tsx 实现切换零等待乐观提交（点击/Ctrl+1..5 立即更新 aria-pressed 和胶囊位置，失败/取消回滚），不要破坏既有 test:ui 和 liquid-glass/native-overlay 过渡。
4. 复测 5 轮本地 loopback perf（SOCIALDECK_LOCAL_PORT=8765），对比阶段 3/4 基线，确认 3.1–4.2 s 偶发毛刺是否消失或缩小。

### 第 2 步（内存占用 −50% 核心）
1. 设计并实现独立开关 SOCIALDECK_ENV_MODE=isolated|shared（保留 isolated 回退）：
   - shared 模式下全局复用单一 UserDataFolder，每个「工作空间 × 平台（含 Gmail）」使用 ICoreWebView2Environment10 + ICoreWebView2ControllerOptions::put_ProfileName() 隔离 Cookie/localStorage/IndexedDB/Service Worker；
   - 升级 native::verified() 同时核验 UserDataFolder、ProfileName、ProfilePath，绝不降低防联接/重解析点安全边界；
   - 做好旧 profiles/<site> 和 mail/web/<ws>/<id> 无损兼容，禁止删除用户数据。
2. 在 src-tauri/src/memory.rs 接入 ICoreWebView2_3::TrySuspend() 三级休眠（2s LOW → 15s TrySuspend → 180s 可选释放），绕过分屏可见页、下载中页面与保持后台通知白名单。
3. A/B 对比移除 --js-flags=--optimize-for-size 前后的内存与首屏耗时，保留数据更好的一组。
4. 实测进程数、ws_MiB、private_ws_MiB、commit_MiB 是否相对 31 进程 / 839–928 MiB WS / 1177–1284 MiB Commit 下降 40%–50%+。

### 第 3 步（体感秒开 + 指标拆分）
1. 增加可选的系统托盘常驻/热键唤醒开关（默认行为可配置，不破坏单实例锁与正常退出持久化）。
2. 精简启动 preflight_done_ms 热路径同步 I/O（目标 < 15 ms），非首屏检查异步延后。
3. 拆分 perf 指标：switch_input_to_ui_ms（逻辑响应）与 switch_to_present_ms（实际渲染/呈现），冷启动/托盘唤醒/本地回环/真实外网分别报告。

### 约束与验证要求
- 不动 Gmail 登录域白名单、liquid-glass 材质逻辑与旧邮箱数据结构（保持 SOCIALDECK_MAIL_ENTRY_MODE 与 SOCIALDECK_GLASS_TRANSITION 独立可回退）。
- 每步必须验证：pnpm run build、pnpm run test:ui、cargo test --lib --release、pnpm run test:window，以及多轮本地 perf。
- 严格区分“已观察实测数据 / 由代码推断 / 尚未验证项”，不夸大指标、不伪造通过。
```
