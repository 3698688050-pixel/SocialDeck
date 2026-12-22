# SocialDeck 极限性能、秒开与内存 −50% 架构优化方案（v1.7）

> 生成日期：2026-12-22  
> 仓库基线：`C:\Users\Admin\Documents\SocialDeck`（分支 `feature/v1.6-extreme-perf`，HEAD `0c39538`，含工作区未提交的 `gmail-ab` 相关改动）  
> 文档性质：**只读源码审计 + 架构优化方案（未修改任何业务代码）**  
> 数据口径：本文区分 **[已实测]**（来自仓库内 JSON/文档记录）、**[代码证据]**（来自具体源码文件与行号）与 **[工程推算]**（未实施前预估，落地后必须以同负载实测为准）。

---

## 1. 核心结论：100× 性能 / 100× 打开速度 / −50% 内存的可行性判定

三个目标不能笼统混为一谈，必须按**物理上限**与**指标分层**拆开评估：

| 目标 | 现状 [已实测] | 极限目标 | 可行性判定 | 关键手段 |
| --- | --- | --- | --- | --- |
| **内存占用 −50%**<br>（整应用进程树） | • `perf-extreme-final2.json`：31 进程，`ws_MiB=788–871`，`commit_MiB=779–781`（本地 88B 回环页）<br>• `gmail-ab/before`：37 进程，`gmail ws_mib=898–953`，`commit_mib=1045–1064`，`peak ws=1950–1995` / `peak commit=1269–1300`<br>• `gmail-ab/default`（最新工作区，37 进程）：`gmail ws_mib=426–440`（−53%），但 `commit_mib=929–960`（仅 −10%），`peak ws=2028–2073`<br>• `gmail-ab/compact`（10s 关后台，19 进程）：`gmail ws_mib=288–298`（−69%），`commit_mib=474–480`（−55%），但 **`peak ws=1975–2069` 未降** | **常驻与峰值双双 −50%**<br>进程数 `31–37 → 8–12`<br>回环常驻 `ws ≤ 400 MiB`、`commit ≤ 400 MiB`<br>多站峰值大幅压降 | **完全可行**<br>（WS 在稳态已通过回收达到 −53%，但 **Commit 与并发峰值**必须靠“共享 WebView2 Environment + 去除 `shell` WebView2”真正砍掉） | **P1** 直连 `webview2-com` 共享 Environment + Named Profile<br>**P3** 原生 Win32/D2D 侧栏替代常驻 `shell` WebView2 |
| **打开速度提高 100×** | • **热盘冷启动**（`step2-suspend` run2/3）：`preflight=66–69 ms`、`frame=74–77 ms`、`shell_ready=391–425 ms`、`shell_ms=466–485 ms`、`first_site_completed=842–885 ms`<br>• **冷盘冷启动**（`final2`）：`preflight=1376 ms`、`frame=1384 ms`、`shell_ready=1728 ms`、`shell_ms=1813 ms`、`first_site_completed=2204 ms`<br>• 真实外网：再叠加 1–10 s DNS/TLS/SPA | `4.7–22 ms`（按冷启 ÷100 计算） | **冷进程启动物理不可能 100×**（Win32 进程创建 + WebView2 Runtime 初始化 + TLS 握手远超 5–20 ms）；<br>• **热启动/托盘唤醒**：**可达 60×–180×（5–16 ms，体感达标）**<br>• **真冷启动极限**：去 `preflight` 冗余 + 去 `shell` WebView2 可压至 **120–250 ms（约 4×–9×，冷盘可 >10×）** | **P2** 托盘常驻 + 全局热键唤醒；消除 `.probe-*` 同步 I/O 尖峰<br>**P3** 去掉 `shell` WebView2，原生窗体 `< 30 ms` 可交互 |
| **综合性能提高 100×** | • **逻辑切站**：`switch_input` 已从 `27.3–32.7 ms` 降至 **`0.80 ms`**（34×–40×，乐观提交）<br>• **呈现代理**：`switch_present` 中位 `11.87 ms`（p95 `16.39 ms`）<br>• **Gmail 热切回**（`gmail-ab`）：`2.24–2.57 ms → 0.83–1.10 ms`（2.5×–3×）<br>• **Gmail 首次确认**：`364–535 ms`（无显著改善） | 拆分指标：<br>• 逻辑响应/本地 IPC `< 0.3 ms`<br>• 像素呈现 `≤ 1 帧`<br>• 后台/过渡 CPU ↓10×–100× | **像素呈现受显示器刷新率物理限制**（60Hz=16.67 ms，120Hz=8.33 ms，240Hz=4.17 ms），不可能 0.2 ms 呈现；<br>• **热路径 CPU、UI 线程调度、过渡渲染、SQLite/IPC 微路径**可提升 **10×–100×** | **P0** 合并 3–4 次串行主线程 RTT、优化液态玻璃渲染、去软件 `backdrop-filter`<br>**P2/P3** SQLite WAL + 原生 DComp 动画 |

> **关键认知**：SocialDeck **已经使用 Tauri 2.12.7 + 系统 WebView2**（不是 Electron），因此不存在“迁到 Tauri 就自动变快/省内存”的红利。下一步的框架级红利在于：**把第三方站点从 `wry` 中解放出来直连 `webview2-com`（打通共享 Environment），以及把本地侧栏从 `shell` WebView2 中解放出来迁至原生 Win32 + Direct2D/DirectComposition。**

---

## 2. 源码级审计发现的 10 个核心瓶颈（含此前文档未覆盖的新问题）

### B1. 【P0｜新发现】单次切站串行触发 3–4 次 `run_on_main_thread` 同步往返（RTT）
- **[代码证据]**：
  - [manager.rs:392-408](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L392-L408)：`Manager::layout()` 每次切站都向 UI 线程投递闭包并同步 `rx.recv()` 读取 `is_minimized` / `inner_size` / `scale_factor`。
  - [panes.rs:109](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager/panes.rs#L109) 调用 `self.layout()`（第 1 次 RTT）。
  - [panes.rs:118-120](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager/panes.rs#L118-L120) → [manager.rs:53-61](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L53-L61)：`tab.foreground()` 调 `memory::resume()`（开挂起时第 2 次 RTT）和 `memory::target(&tab.view, false)`（切回隐藏 >2s 站点必发，同步 `rx.recv_timeout(2s)`，第 3 次 RTT）。
  - [panes.rs:141](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager/panes.rs#L141)：Gmail 切回同理单独发一次 `memory::target(&webmail.view, false)` 同步 RTT。
  - [panes.rs:203-226](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager/panes.rs#L203-L226)：`place()` 主体再发第 4 次 `run_on_main_thread` + 同步 `rx.recv()` 执行 `mode.apply()` + `position()` + `set_focus()`。
- **影响**：重型页面（Gmail/WhatsApp/X）正占用 UI 消息泵时，切站需要连续排队 3–4 次，延迟被放大 3–4 倍。

### B2. 【P0｜核心误区纠正】“Tauri 未暴露 `profile_name` 无法共享 Environment”其实可以绕过
- **[代码证据]**：
  - [Cargo.toml:11](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/Cargo.toml#L11) 已直接引入 `webview2-com = "=0.39.1"`。
  - [tauri.conf.json:11](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/tauri.conf.json#L11) 的 `local-shell` capability 仅绑定 `["shell"]`，第三方社交站与 Gmail **不使用任何 Tauri IPC / `custom-protocol`**。
  - [manager.rs:437-467](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L437-L467) 和 [manager.rs:810-838](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L810-L838) 却仍经由 `tauri::WebviewBuilder::data_directory()` 创建站点和邮箱视图，导致每站拉起一套独立 Browser/GPU/Network/Utility 进程树（共 **31–37 个进程**）。
- **结论**：无需修改 Tauri/wry 源码！直接用 `webview2-com` 调用 `CreateCoreWebView2EnvironmentWithOptions`（单例 `ICoreWebView2Environment10`）+ `CreateCoreWebView2ControllerOptions`（`SetProfileName`）+ `CreateCoreWebView2ControllerWithOptions` 挂载到 `host.hwnd()` 即可。同时还能消除 `manager.rs:444-458` 与 `native.rs:257-300` 的双重回调封装。

### B3. 【P0｜新发现】`transition.rs` 液态玻璃逐像素打包 + 4.56 MB/帧 CPU 写入
- **[代码证据]**：
  - [transition.rs:133-160, 488-558](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L488-L558)：`SheenLut` 拆分存储 4 个 `Vec<u32>`（`r/g/b/a`），每行像素循环内做 4 次带边界检查的切片索引 + 移位/按位或打包 `pack(lut.r[d], lut.g[d], lut.b[d], lut.a[d])`。
  - [transition.rs:359-415](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L359-L415)：`1328×900` 客户区约 119.5 万像素（**4.56 MB/帧**），按 `LIQUID_TIMER_MS=28`（~36 fps）计算，持续 **~163 MB/s** 的 CPU 写入与 GDI `UpdateLayeredWindow` 提交，全部压在 UI 主线程上。
  - [panes.rs:180](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager/panes.rs#L180) 与 [transition.rs:63-103](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L63-L103)：**每次切站**都重复调用 `std::env::var`、`SystemParametersInfoW`、`RegGetValueW` 注册表查询。

### B4. 【P0｜新发现】`shell` 强制软件渲染却开启了高开销 CSS `backdrop-filter: blur`
- **[代码证据]**：
  - [memory.rs:34-36](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/memory.rs#L34-L36)：`shell_args()` 强制传入 `--disable-gpu`。
  - [rail.css:379](file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L379)：`.rail-capsule` 使用 `backdrop-filter: blur(20px) saturate(175%)`。
  - [browser-deck.css:164](file:///C:/Users/Admin/Documents/SocialDeck/src/browser-deck.css#L164)：使用 `backdrop-filter: blur(18px) saturate(165%)`。
- **影响**：无 GPU 合成的软件 Chromium（SwiftShader/Skia CPU）上，`blur(20px)` 高斯卷积 + `saturate` 在每次胶囊滑动或顶栏重绘时消耗大量 CPU，是侧栏掉帧与冷启慢的隐形推手。

### B5. 【P1｜冷盘实测占 76%】`preflight` 同步磁盘探测与 `.probe-<uuid>` 临时文件写入
- **[已实测]**：[perf-extreme-final2.json](file:///C:/Users/Admin/Documents/SocialDeck/.build/perf-extreme-final2.json) 中 **`preflight_done_ms=1376`** / `shell_ms=1813`（占冷盘启动 **76%**）；热盘下仍稳定耗时 **`66–69 ms`**。
- **[代码证据]**：
  - [lib.rs:452-474](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/lib.rs#L452-L474)：启动主线程串行执行 `Instance::claim`（内含 `create_dir_all` + `identify` + `writable` 临时文件探测）、3 次 `.exists()`、`storage::preflight`（再次 `identify` + 逐级目录打开 + **第二次** `.probe-<uuid>` 创建/删除 + 遍历 `Site::ALL` 每个目录 `symlink_metadata`/`identify`）、`Index::open`、`SettingsStore::open`。
  - [settings.rs:72-88, 113-119](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/settings.rs#L72-L119)：`SettingsStore::open` 打开时对同一 `settings.json` 执行多次 `fs::read_to_string` 与 `serde_json::from_str`（先解析为 `Preferences`，再解析为 `serde_json::Value`）。
  - Windows Defender 实时防护会对 `.probe-<uuid>` 这类新建可执行目录/数据目录临时文件做额外拦截检查，冷盘下极易抖动到 1 秒以上。

### B6. 【P1】SQLite 每次打开跑全表校验，且未启用 WAL / 读性能 PRAGMA
- **[代码证据]**：
  - [mail_client/index.rs:61-102](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/mail_client/index.rs#L61-L102)：每次打开执行 `PRAGMA foreign_key_check` + **`PRAGMA quick_check`（全库 B-Tree 扫描）** + 8 次 `db.prepare` 验证。
  - [migrations/mail/001.sql](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/migrations/mail/001.sql) 与 `index.rs` 均未配置 `PRAGMA journal_mode=WAL`、`synchronous=NORMAL`、`cache_size`、`mmap_size`。邮件量增长后会导致通知中心/邮件工作台初始化与写入阻塞。

### B7. 【P1】`TrySuspend` 静默吞错且调用顺序不佳
- **[代码证据]**：
  - [memory.rs:87-122](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/memory.rs#L87-L122)：`TrySuspendCompletedHandler` 回调未记录 `hr` 与 `success` 原因，外部无法区分“调用被拒”“被活跃连接阻止”还是“成功挂起但空页无变化”。
  - [manager.rs:662-667](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/manager.rs#L662-L667)：在同一个 `MemoryStage::Trim` 阶段先调 `trim_hidden`（对整环境强清工作集 `K32EmptyWorkingSet`），紧接着再调 `suspend_hidden`。合理顺序应是：**先 `TrySuspend`（停止 JS/定时器）→ 等回调成功后再 `LOW` / `EmptyWorkingSet`**，防止刚清完就被未挂起的 JS 定时器重新换入缺页。

### B8. 【P1】Release 编译配置未开启极限优化
- **[代码证据]**：[Cargo.toml:34-36](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/Cargo.toml#L34-L36)：
  ```toml
  [profile.release]
  strip = true
  opt-level = 2
  ```
  未开启 `lto = "thin"`（或 `true`）、`codegen-units = 1`、`panic = "abort"`。这会让 `.exe` 体积偏大（15.66 MB）并损失跨 crate 内联优化（`transition.rs` 像素循环、序列化与 IPC 胶水代码）。

### B9. 【P2】常驻 `shell` WebView2 与 290.8 KB React 19 首包过于沉重
- **[已实测]**：`dist/assets/index-g6fHwtie.js` 为 **290.8 KB**、`index-lDJxZiPv.css` 为 **50.1 KB**（其余按需页面已懒加载）。
- **影响**：仅仅为了渲染左侧 **112 px 宽** 的导航栏与顶部工具条，常驻启动一整套 `shell` WebView2（Browser + GPU/Software + Network + Renderer），固定付出 **~100–150 MiB 内存**与 **~320–350 ms 冷启动耗时**。

### B10. 【P1】并发峰值内存（Peak）完全未受 `compact` 模式保护
- **[已实测]**：`gmail-ab/compact-1.json` / `compact-2.json` 中稳态释放后 `gmail ws_mib` 降至 **`287.6–297.9 MiB`**（19 进程），但 **`peak.ws_mib` 仍高达 `1975.0–2068.7 MiB`**、`peak.commit_mib` `1039.3–1098.5 MiB`。
- **原因**：冷启动/遍历四站 + Gmail 时 6 套独立 Environment 仍并存。根治峰值必须依靠 **B2（共享 Environment）+ 并发加载上限 / 懒唤醒**。

---

## 3. 分阶段优化方案（P0 → P1 → P2 → P3）

### 阶段 P0：热路径零浪费与渲染减负（1–2 天，低风险，立竿见影）

1. **单次 UI 线程 Dispatch 合并**（解决 B1）：
   - 缓存 `Layout`（物理尺寸、缩放比、最小化状态），仅在 `Resized` / `ScaleFactorChanged` 失效；或直接将 `is_minimized` / `inner_size` / `scale_factor` 读入 `place()` 的同一 `run_on_main_thread` 闭包。
   - 把 `memory::resume()` 和 `SetMemoryUsageTargetLevel(NORMAL)` 合并进同一个 `run_on_main_thread` 闭包里，与 `position()` + `set_focus()` 同一次完成。
   - **目标**：切站从 3–4 次串行跨线程 RTT 降为 **1 次**（若直接缓存窗口句柄到 UI 线程响应快捷键，热切可降为 **0 次**后台线程中转）。
2. **缓存系统设置与环境变量**（解决 B3）：
   - `transition::Mode::current()` 与 `mail_entry_mode()` 改用 `OnceLock` + 监听 `WM_SETTINGCHANGE`（或 `std::sync::atomic::AtomicU8`）刷新；热路径零系统调用、零注册表查询、零 `env::var`。
3. **`transition.rs` 像素循环提速 16×–50×**（解决 B3）：
   - 将 `SheenLut` 4 个 `Vec<u32>` 合并为单一预打包 `Vec<u32>`，非圆角行改为 `row[left_end..right_start].copy_from_slice(&lut[base..base+span])`（从逐像素带边界检查打包变为 SIMD `memcpy`）。
   - 将离屏 `DIBSection` 分辨率降为客户区的 **1/4 × 1/4**（例如 `332×225`，像素量降 **16×**，4.56 MB → 292 KB/帧），对于柔和斜向光带交由 DWM 拉伸或 `AlphaBlend` 拉伸肉眼几乎无差。
   - 长期（见 P3）：迁移为 DirectComposition + Direct2D GPU 合成（UI 线程开销逼近 **0**）。
4. **移除软件渲染 `shell` 的高开销 `backdrop-filter`**（解决 B4）：
   - 在 `src/rail.css:379` 与 `src/browser-deck.css:164` 用高质感半透明多层渐变 + 1px 内高光边框替代 `backdrop-filter: blur(20px) saturate(175%)`（或者仅在开启 GPU 时启用 `@supports` / class 开关）。
5. **Release 编译参数优化**（解决 B8）：
   - 在 [Cargo.toml](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/Cargo.toml#L34-L36) 启用：
     ```toml
     [profile.release]
     opt-level = 3
     lto = "thin"
     codegen-units = 1
     panic = "abort"
     strip = true
     ```
   - 注意：先验证 `panic = "abort"` 与 `catch_unwind`（如存在）及 `smoke` 集成测试的兼容性；可进一步 A/B 测 `opt-level = "s"` 对冷盘 EXE 加载速度与体积的权衡。
6. **单栏热切跳过 `set_bounds` 重排**：
   - 单栏已创建站点保持相同物理矩形，窗口 `Resized` 时仅立即更新当前可见站，隐藏站延迟到下次显示前对齐。

---

### 阶段 P1：整应用常驻 & 峰值内存真 −50%+（核心攻坚，3–5 天）

1. **绕过 `wry`，直连 `webview2-com` 实现 Shared Environment + Named Profile**（解决 B2、B10）：
   - 保留 `SOCIALDECK_ENV_MODE=isolated|shared` 独立回退开关，确保任意异常一键回退。
   - **`shared` 架构设计**：
     - 全局只创建一个 `ICoreWebView2Environment10`（唯一 `UserDataFolder = <root>\shared-env`，共享 **1 个 Browser 进程 + 1 个 GPU 进程 + 1 个 Network/Storage 进程**）。
     - 通过 `env.CreateCoreWebView2ControllerOptions()` 设置 `options.SetProfileName(profile_name)`（如 `ws_<workspace_id>_whatsapp`、`ws_<workspace_id>_gmail`），再调用 `env.CreateCoreWebView2ControllerWithOptions(host_hwnd, &options, handler)`。
     - **零运行时语言拦截**：在 Profile / Environment 级通过 `ICoreWebView2EnvironmentOptions::put_Language` 设置语言，尽量彻底移除 `AddWebResourceRequestedFilter`（或仅在有单站例外时对 `DOCUMENT` 挂钩，并用 `AtomicU8` 替代 `Mutex`）。
     - **安全校验升级（零降级）**：升级 [native.rs:42](file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/native.rs#L42) `verified()`，在 `shared` 模式下同时校验：
       1. `env.UserDataFolder()` 匹配预期 `Identity`（防联接/重解析点）。
       2. `core.cast::<ICoreWebView2_13>()?.Profile()?.ProfileName()` 严格匹配预期逻辑名。
       3. `Profile()?.ProfilePath()` 严格匹配且位于 `shared-env` 下、无重解析点。
     - **旧数据无损兼容**：首次启用 `shared` 时不删除原 `profiles/<site>` 与 `mail/web/<ws>/<id>`，先做迁移方案验证或由用户确认重新登录/导入。
     - **预期收益 [工程推算]**：进程数 **`31–37 → 8–12`**；回环常驻 `ws_MiB` **`788–871 → 280–420 MiB`**，`commit_MiB` **`779–1064 → 320–480 MiB`**；**峰值内存同步下降 45%–55%**。
2. **修复 `TrySuspend` 三级休眠策略**（解决 B7）：
   - 在 `TrySuspendCompletedHandler` 中补充固定分类诊断计数（`ok` / `denied` / `err_hr`，不打印 URL/账号数据），先查明早前无收益的真实原因。
   - 调整阶段顺序为：
     1. 隐藏 `2 s`：`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`
     2. 隐藏 `15 s`（绕过分屏、下载、音频/通话、保持后台通知白名单）：**先 `ICoreWebView2_3::TrySuspend()`**，回调成功后执行定向 WorkingSet 回收（注：`shared` 模式下禁止 `Trim` 整个共享 Browser/GPU 进程，仅针对空闲 Renderer PID 执行）。
     3. 隐藏 `180 s`（或超过总预算且用户允许）：销毁 Controller 保留占位，切回时走共享 Environment 热创建（创建速度从 `~340 ms` 降至 **`20–50 ms`**）。
3. **A/B 验证 `--js-flags=--optimize-for-size` 与 WebView2 参数**：
   - 使用已有 `SOCIALDECK_JS_OPTIMIZE_SIZE=0|1` 对真实 Gmail 与社交站做统一指标（打开耗时 + JS 堆 + 私有提交）对比，保留最优组合。
   - 在 `isolated` 回退模式下可额外测试 `--renderer-process-limit=1`（按需）与禁用非必需 WebView2 扩展特性。

---

### 阶段 P2：启动链路压榨 & “体感 100× 秒开”（2–3 天）

1. **精简启动 `preflight` 同步 I/O**（解决 B5）：
   - `Instance::claim` 保留原子具名事件与根目录 `identify`，**去除启动时重复的 `.probe-<uuid>` 临时文件创建/删除**（仅在首次创建目录或遇到写入错误时做探测）。
   - `storage::preflight` 与 `workspace::Index::open` 复用已打开的目录句柄与 `Identity`，将 `Site::ALL` 的历史冲突检查移至对应站点真正创建前（按需校验，安全边界一步不减，但冷启动不扫全部目录）。
   - `SettingsStore::open` 将 `settings.json` 改为**单次读取、单次 JSON 反序列化**。
   - **目标**：热盘 `preflight_done_ms` 从 **`66–69 ms → < 15 ms`**，冷盘毛刺从 **`1376–1558 ms → < 100–200 ms`**。
2. **SQLite 性能与启动优化**（解决 B6）：
   - 开启 `PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-16384; PRAGMA mmap_size=67108864;`。
   - 将全库 `PRAGMA quick_check` 与 `foreign_key_check` 改为**仅在版本号变更、异常退出标记存在或用户点击修复时运行**，正常启动仅核对 `application_id` 与 `user_version`。
3. **完整托盘常驻 + 全局热键唤醒（达成“打开速度体感 100×”）**：
   - 在已有 `SOCIALDECK_TRAY=1`（关闭隐藏到后台 + 再次启动具名事件唤醒）基础上，补齐真正的系统托盘图标（右键退出/打开/释放内存）与可选全局热键（如 `Ctrl+Shift+Space`）。
   - 配合 P1 的共享 Environment + `TrySuspend`，后台驻留内存压低后长期驻留成本极低，二次唤醒延迟 **`5–16 ms`**（相对冷启动 885–2204 ms，实现 **55×–180×** 体感提速）。
4. **网络与冷启动预热（外网场景）**：
   - 对用户启用且常驻的首站与 Gmail，在网络就绪后保持 HTTP/3 / TLS 会话与 V8 Code Cache，不频繁清空缓存目录。

---

### 阶段 P3：极限框架重构（v2.0 路线，彻底榨干最后一滴冗余）

如果 P0–P2 完成后仍要追求极致（例如冷启动逼近 100–200 ms、内存再减 100–150 MiB、EXE 体积降到 2–4 MB），可评估两条框架级重构路线：

1. **路线 A（渐进推荐）：替换常驻 `shell` WebView2 为原生 Win32 + Direct2D / DirectComposition**
   - 用原生 Win32 + Direct2D / DirectComposition（Rust `windows` crate）直接绘制 **112 px 侧栏、顶栏导航、液态玻璃胶囊与跨页过渡层**。
   - 仅在用户点击「设置 / 话术 / 通知中心 / 其他邮箱」时**按需创建临时弹窗 WebView2**（用完即销毁），或沿用轻量 React 弹窗（P2 阶段也可先过渡为 Preact/Vanilla TS 将首包从 `290.8 KB → < 20 KB`）。
   - **预期收益 [工程推算]**：再省 **100–150 MiB 内存**、砍掉 **`~320–350 ms` 冷启动 `shell_ready_ms`**、原生窗体 **`< 30 ms` 可点击**、液态玻璃过渡原生 120/240Hz 零 CPU 拷贝。
2. **路线 B（终极极简宿主）：纯 Win32 + `webview2-com` 去 Tauri 化**
   - 当 `shell` 原生化后，Tauri 仅剩“创建顶层窗口 + 偶尔开设置页”两个作用，可直接用 `windows-sys`/`windows` + `webview2-com` 替代 Tauri/wry 依赖树。
   - **预期收益 [工程推算]**：可执行文件体积 **`15.66 MB → ~2.5–4.5 MB`**（仍包含 `rusqlite`/`rustls`/`imap`），无 Tauri 运行时与 `custom-protocol` 拦截初始化开销，编译速度显著提升。

---

## 4. 框架方案横向对比矩阵

| 架构方案 | 进程数<br>（四站+Gmail） | 回环常驻内存<br>（WS / Commit） | 热盘冷启动<br>（首帧/可用） | 切站延迟<br>（逻辑/呈现） | 能否兼容官方网页 | 改造工作量 | 推荐度 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **当前 Tauri 2 + `wry` 多 Env** | 31–37 | 788–953 / 780–1064 MiB | ~470 / ~860 ms | 0.8 / 11.9 ms | ✅ | 基线 | — |
| **P0+P1+P2：Tauri `shell` + 直连 `webview2-com` 共享 Env** | **8–12** | **~300–450 / ~350–500 MiB** | **~350 / ~500 ms**<br>（托盘唤醒 **5–16 ms**） | **< 0.5 / ≤ 8–16 ms** | ✅ | 中（1–2 周） | ⭐⭐⭐⭐⭐ **首选** |
| **P3-A：Win32/D2D 原生侧栏 + 直连 `webview2-com` 共享 Env** | **6–9** | **~200–320 / ~240–380 MiB** | **~30 / ~180–280 ms**<br>（托盘唤醒 **< 10 ms**） | **< 0.2 / ≤ 1 帧** | ✅ | 大（3–6 周） | ⭐⭐⭐⭐ **终极目标** |
| **P3-B：完全去 Tauri 纯 Win32 + `webview2-com`** | **6–9** | **~190–300 / ~230–360 MiB** | **~25 / ~160–250 ms** | **< 0.2 / ≤ 1 帧** | ✅ | 大（4–8 周） | ⭐⭐⭐ 按需考虑 |
| 迁回 Electron / CEF | 20–35+ | 1.2–2.2+ GiB | 800–2000 ms | 5–30 ms | ✅ | 巨大 | ❌ 倒退 |
| 纯 `egui` / `Slint` / `GPUI` | 1 | 30–80 MiB | 10–30 ms | < 1 ms | ❌ **无法内嵌官方网页** | 极巨大 | ❌ 不适用主体 |

> 注：以上 P0–P3 数值除基线外均为 **[工程推算]**，真实登录后的 WhatsApp/X/IG/TG/Gmail 网页本身每个重型 SPA 渲染进程仍需 80–350 MiB，因此最终收益以同负载复测为准。

---

## 5. 各阶段目标达成预测总表

| 阶段 | 内存（相对 baseline Commit / 峰值） | 冷启动（热盘 → 首屏 / 冷盘） | 再次打开（托盘唤醒） | 切站逻辑 / 呈现代理 | 过渡帧 CPU |
| --- | :---: | :---: | :---: | :---: | :---: |
| **基线 v1.6** | 100%（31–37 进程） | 860 ms / 2204 ms | 需冷启动 | 0.8 ms / 11.9 ms | ~163 MB/s 写入 |
| **P0 完成** | ~95%（不变，主降 CPU） | ~750 ms / ~2000 ms | 需冷启动 | 0.3–0.5 ms / 4–8 ms | **< 10 MB/s**（↓16×） |
| **P1 完成** | **−45% ~ −55%**<br>（常驻+峰值双降） | ~550 ms / ~1800 ms | 需冷启动 | 0.3–0.5 ms / 4–8 ms | < 10 MB/s |
| **P2 完成** | **−45% ~ −60%** | **~450 ms / ~600 ms** | **5–16 ms（~100×）** | 0.3 ms / 4–8 ms | < 10 MB/s |
| **P3 完成** | **−55% ~ −70%** | **~180–280 ms / ~350 ms** | **< 10 ms（>100×）** | **< 0.2 ms / ≤ 1 帧** | **~0（GPU DComp）** |

---

## 6. 必须守住的安全/兼容边界与验证基线

### 安全与兼容红线
1. **隔离不降级**：`shared` 模式必须同时核验 `UserDataFolder`、`ProfileName`、`ProfilePath`（防联接/重解析点/硬链接），绝不能仅复用同一 `data_directory` 导致 Cookie 串号。
2. **后台不断联**：`TrySuspend` / 自动释放必须继续绕过分屏可见页、下载中页面、音频/通话页与“保持后台通知”白名单。
3. **无损回退与独立开关**：保持 `SOCIALDECK_ENV_MODE=isolated|shared`、`SOCIALDECK_GLASS_TRANSITION`、`SOCIALDECK_MAIL_ENTRY_MODE`、`SOCIALDECK_SUSPEND_HIDDEN`、`SOCIALDECK_TRAY`、`SOCIALDECK_COMPACT` 互不耦合，禁止静默删除 `profiles/`、`workspaces/` 或 `mail/` 数据。
4. **指标诚实拆解**：严格区分冷启动 / 冷盘 / 热盘 / 托盘唤醒 / 本地回环 / 真实外网、逻辑响应 / 呈现代理、WS / Private WS / Commit / Peak，绝不用瞬时 `EmptyWorkingSet` 或乐观 DOM 状态冒充整应用真实指标。

### 统一回归与基准验收命令
```powershell
pnpm run build
pnpm run test:ui
pnpm run test:rust
cargo clippy --manifest-path src-tauri/Cargo.toml --features smoke --all-targets -- -D warnings
pnpm run test:window
pwsh -NoProfile -File tests/performance.ps1 -Runs 5 -ReportPath .build/perf-v1.7.json
pwsh -NoProfile -File tests/performance.ps1 -MeasureRelease -ReportPath .build/mem-release-v1.7.json
```

---

## 7. 推荐执行顺序（一句话总结）

先花 1–2 天落地 **P0（单次 UI dispatch 合并 + 缓存 `Mode::current()` + 液态玻璃 LUT 块拷贝/1/4 缓冲 + 去软件 `backdrop-filter` + Release LTO）**，紧接着集中攻克 **P1（绕过 `wry` 直连 `webview2-com` 实现共享 Environment + Named Profile + 修复 `TrySuspend` 顺序与日志）** —— 这是唯一同时砍掉 **常驻 Commit + 并发峰值内存 50%** 的方案；然后上 **P2（`preflight` 去 `.probe-*` + SQLite WAL + 完整托盘秒开）** 实现体感百倍打开速度；最后视体验要求再推进 **P3（Win32 + Direct2D/DirectComposition 原生侧栏）**。
