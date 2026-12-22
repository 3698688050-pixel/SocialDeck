# SocialDeck v1.7 性能优化实施记录（按 PERF-100X 方案 P0 → P2）

- 日期：2026-12-22
- 基线：分支 `feature/v1.6-extreme-perf`（HEAD `0c39538` + 工作区未提交改动）
- 方案：[SocialDeck-PERF-100X-PLAN-v1.7.md](SocialDeck-PERF-100X-PLAN-v1.7.md)

## 一句话进度

**P0 全部落地并通过验证；P1 共享 WebView2 Environment + Named Profile 已实现（默认关闭，需 `SOCIALDECK_ENV_MODE=shared`）；P2 的 preflight / SQLite / TrySuspend 已落地，托盘图标与全局热键未做；P3（原生 Win32 侧栏）未做。**

---

## P0（已实现，已通过 build / test:ui / cargo test / clippy）

| 项 | 改动 | 文件 |
| --- | --- | --- |
| 切站单次 UI dispatch | `layout()` 按 `layout_generation` 缓存（`Resize`/`ScaleFactorChanged` 时 +1 失效）；`place()` 把过去 3–4 次 `run_on_main_thread` 往返合并为 1 次：`foreground()` 的 `memory::resume` + `memory::target(NORMAL)` 移入同一次 dispatch（主线程上 `with_webview` 会同步内联执行，无死锁）；Webmail 的 `memory::target` 同样合并 | `manager.rs`（`layout_generation`/`layout_cache`/`read_layout`，Event::Resize）；`manager/panes.rs`（`place()`、`Placed`）；`manager.rs`（`Tab::prepare_foreground`） |
| 系统设置缓存 | `transition::Mode::current()` 改 `AtomicU8` 缓存，`Mode::invalidate()` 在 `WM_SETTINGCHANGE`/`WM_THEMECHANGED` 时失效（不再每次切站读环境变量 + 注册表 + `SystemParametersInfoW`）；`mail_entry_mode()` 改 `OnceLock` | `transition.rs`；`manager.rs` |
| 液态玻璃 LUT 提速 | `SheenLut` 由 4 个 `Vec<u32>` 改为 1 个预打包 `Vec<u32>`；非圆角行从逐像素边界检查打包改为整行 `copy_from_slice`（memcpy） | `transition.rs`（`fill_liquid_glass`） |
| 去软件渲染 `backdrop-filter` | `shell` 是 `--disable-gpu` 软件渲染：移除 `rail.css` `.rail-capsule` 的 `backdrop-filter: blur(20px) saturate(175%)` 与 `browser-deck.css` `.deck-bar` 的 `blur(18px)`（原有渐变/高光边框保留） | `src/rail.css`、`src/browser-deck.css` |
| Release 编译档 | `opt-level = 3`、`lto = "thin"`、`codegen-units = 1`（未用 `panic = "abort"`：`smoke.rs` 有 `catch_unwind`，abort 会破坏 smoke 测试） | `src-tauri/Cargo.toml` |

## P1（已实现，默认仍 `isolated`）

1. **共享 WebView2 Environment + Named Profile（opt-in）**
   - 新增 `src-tauri/src/shared_env.rs`：`SOCIALDECK_ENV_MODE=shared` 时，在 `setup`（UI 线程）用
     `CreateCoreWebView2EnvironmentWithOptions` 建 **唯一** `ICoreWebView2Environment`（`<root>/shared-env`，
     经 `storage::verified_dir` 核验 identity），并给每个 webview 设 **Named Profile**
     （`profile_name("site:<workspace>:<site>")` / `"mail:<workspace>:<account>"`，FNV-1a 64-bit → `sd_<16hex>`）。
   - `manager.rs::create()` 与 `open_embedded_webmail()`：shared 模式 `WebviewBuilder::with_environment(env)` +
     `tauri_runtime_wry::set_next_profile_name(name)`；校验改用 `native::verified_shared(view, identity, name)`
     （同时校验共享 `UserDataFolder` identity 与 `ICoreWebView2_13::Profile().ProfileName()`，隔离不降级）。
   - `memory.rs::trim_environment()` 在 shared 模式直接返回（共享 Environment 的 `GetProcessInfos` 含全部
     webview 进程，逐视图清工作集会把别的 tab 也清掉）；`MemoryUsageTargetLevel`/`TrySuspend` 仍按 controller 生效。
   - **实现绕过的点**：tauri 2.12.7 未透出 wry 的 `with_profile_name`。为此在 `src-tauri/vendor/tauri-runtime-wry`
     放了一份 2.12.5 源码的极小补丁（新增 `set_next_profile_name`/`take_next_profile_name`，在
     `with_environment` 之后调用 `webview_builder.with_profile_name(...)`），并在 `Cargo.toml`：
     ```
     tauri-runtime-wry = { version = "2.12.5", default-features = false }
     [patch.crates-io]
     tauri-runtime-wry = { path = "vendor/tauri-runtime-wry" }
     ```
     这是**依赖补丁**，不是修改业务逻辑；回退：删 `[patch.crates-io]` 与 `vendor/` 即可（shared 为 opt-in，默认行为不变）。
2. **TrySuspend 修正**
   - `memory.rs::suspend_hidden` 回调在失败时 `eprintln!("SOCIALDECK_TRY_SUSPEND failed success=… hr=…")`（固定文本，不含 URL/页面内容）。
   - `manager.rs::service_timers` 的 `MemoryStage::Trim` 改为**先 `suspend_hidden`（冻结 JS/定时器）再 `trim_hidden`**（原来反序，清完的页会被未挂起的定时器立刻换入）。

## P2（部分实现）

- **preflight / 设置读取**
  - `storage::profile()` 去掉每次调用 `writable()` 的 `.probe-<uuid>` 临时文件创建（`Instance::claim` 已对根目录做过一次写权限探测），减少启动期两次文件创建（`preflight` 的 shell profile + 首站 profile）。
  - `settings.rs::SettingsStore::load_state` 改为**一次 `read_to_string` + 一次解析**（原 `try_load` 读一次解析两次，紧接着 `has_saved_languages` 又读一次再解析）。`Preferences::try_load` 仅在 test/smoke 编译。
- **SQLite**
  - `mail_client/index.rs::Index::open` 增加 `PRAGMA journal_mode=WAL; synchronous=NORMAL; temp_store=MEMORY; cache_size=-16384; mmap_size=67108864`（`journal_mode` 持久化在库文件）。
  - 全表 `foreign_key_check` + `quick_check` 只在**本轮发生了 schema 迁移**时执行（正常打开路径跳过 O(db) 扫描）。
- **未做**：真正的系统托盘图标 + 全局热键（`SOCIALDECK_TRAY=1` 已有的“关闭隐藏到后台 + 再次启动具名事件唤醒”保留）。P3（Win32 + Direct2D/DirectComposition 原生侧栏 / 去 Tauri 化）未做；`transition.rs` 的 1/4 分辨率缓冲未做（只做了 LUT 块拷贝）。

---

## 验证结果（本机，2026-12-22）

- `pnpm run build`：通过（首包 JS `290.80 kB` / CSS `49.90 kB`，比之前 CSS 50.20 kB 略小）
- `pnpm run test:ui`：11 files / 62 passed
- `cargo test --manifest-path src-tauri/Cargo.toml --lib --release --offline`：**92 passed**
- `cargo clippy --manifest-path src-tauri/Cargo.toml --features smoke --all-targets -- -D warnings`：通过
- `cargo check --features smoke`（以及 `--locked --offline`）：通过
- `cargo build --release --locked --offline`：通过（`C:\rust-target\release\socialdeck.exe`，`14,975,488` 字节，比之前的 `15,335,424` / `15,660,032` 字节更小）

### 未验证 / 说明
- `SOCIALDECK_ENV_MODE=shared` 的真实 WebView2 路径（Named Profile 生效、隔离、进程数/内存）**尚未实测**。
  需要在隐藏窗口 smoke（`pnpm run test:window`）或真实运行下测：
  `SOCIALDECK_ENV_MODE=shared pwsh tests/performance.ps1 ...` 对比 `isolated` 的进程数/ws/commit/peak。
- 未运行 `pnpm run test:window` / `test:perf`（需要窗口与本地回环服务）；P0 的布局缓存/单次 dispatch 的正确性只有编译与单元测试覆盖，需要一次窗口回归确认。
- 本文件与上表凡“预期收益”均为工程推算，未重新采样；不夸大指标。
