# SocialDeck 极限性能与内存优化进展（第 1–3 步）

2026-12-22 · 分支 `feature/v1.6-extreme-perf`（基于 `feature/v1.6-startup-rust-astra`）

## 结论先行

- 第 1 步已实现并实测：**逻辑 UI 响应从 27.3–32.7 ms 降到 0.7–0.9 ms（约 30–45×）**；真实等待 Rust 确认 `active` 后回到可交互状态的中位数 **11.87 ms**（p95 16.39 ms，max 18.45 ms）。
- 5 轮本地回环 perf 中 **4 轮通过**，首轮因新构建冷盘 `shell_ms=2102 > 2000 ms` 失败；**未再观测到 3.1–4.2 s 切换长毛刺**（0.7–0.9 ms 指标为乐观 UI 响应，不包含原生显隐完成）。
- 第 2 步：**未完成 shared WebView2 Environment**（Tauri 2.12 的 WebviewBuilder 未暴露 profile_name，不能在不修改第三方依赖的前提下实现安全的 Named Profile 隔离，保持默认 `isolated`）。`TrySuspend` 开关已接入但 3 轮实测 **31 进程、WS 798–882 MiB，没有观察到内存下降**；`--js-flags=--optimize-for-size` 的移除开关已接入但未做有效 A/B。
- 第 3 步：`SOCIALDECK_TRAY=1` 的“关闭隐藏到后台 + 再次启动唤醒”可选开关已接入；`preflight_done_ms < 15 ms` 未实现（稳定 65–81 ms）；双指标 `PERF n=...`（`switch_input_to_ui_ms`）与 `PERF switch_present n=...`（Rust 确认的呈现代理）已输出。

## 1. 第 1 步改动

### 1.1 资源拦截收窄
- `src-tauri/src/native.rs`：两处 `AddWebResourceRequestedFilter("*", COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)` 收窄为 `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT`（只对文档导航加 `Accept-Language`，不再拦截所有 JS/CSS/图片/XHR）。
- 未把语言 `LanguageHeader` 的 `Arc<Mutex<...>>` 改为原子类型（本次仅收窄过滤范围；Mutex 只在文档导航时触达）。属于未完成项。

### 1.2 切换热路径
- `src-tauri/src/manager/panes.rs`：`position()` 的两次 `native::visible_now()` 同步 COM 读回改为默认跳过，只有 `SOCIALDECK_VERIFY_VISIBLE=1` 诊断时才调用。
- `src/App.tsx`：`request(site, retry=false)` 设置 `optimisticActive`，立刻让 `Rail` 的 `state.active` 使用乐观值（`aria-pressed` 与 `.rail-capsule` 立即变化），`state.active` 追上后清除；失败时清除并恢复。没有改 `toggleMail` 的乐观状态。
- 没有实现“单栏已创建站点保持同矩形/避免 set_bounds 重排”；属于未完成项。

### 1.3 第 1 步实测
报告：`.build/perf-extreme-step1.json`（5 轮本地 loopback，`SOCIALDECK_LOCAL_PORT=8765`，`size=1440 scale=1`，本机显示环境相对早前 2880/scale=2 发生变化，绝对值需按同环境比较）。

| 轮 | preflight | shell_ready | shell_ms | first_site_created | 切换 median/p95/max | over_200 |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| 1 冷盘 | 1558 | 2048 | **2102（失败）** | 2422 | 0.90 / 1.20 / 1.50 | 0 |
| 2 | 81 | 497 | 560 | 921 | 0.70 / 1.00 / 1.40 | 0 |
| 3 | 68 | 399 | 475 | 782 | 0.80 / 1.20 / 1.50 | 0 |
| 4 | 67 | 392 | 470 | 767 | 0.80 / 1.20 / 1.50 | 0 |
| 5 | 65 | 376 | 462 | 776 | 0.80 / 1.10 / 2.20 | 0 |

- 报告整体 `passed=false`，唯一失败是 run 1 的 `shell_ms=2102 > 2000` 红线；run 2–5 均通过全部断言（`over_200=0`，四站 Ready）。
- 这 5 轮没有出现历史阶段 3/4 的 3.1–4.2 s 切换毛刺。
- `n` 指标从 27.3–32.7 ms 降到 **0.70–0.90 ms**，原因是 App 的乐观提交在 React 状态层立即更新 `aria-pressed`；它衡量的是**逻辑 UI 响应**，不是原生 WebView2 显示完成时间。
- **注意**：该改法改变了旧 `PERF n=` 的语义（从“等待 Rust 确认后 DOM 提交”变为“点击到乐观 DOM 提交”）。旧 `performance.ps1` 的阈值断言因此不代表实际显隐耗时。后续必须同时看新增的 `switch_present`。

## 2. 第 2 步改动与结果

### 2.1 已实现
- `src-tauri/src/memory.rs`：新增 `suspend_hidden(view)`（`ICoreWebView2_3::TrySuspend` + `TrySuspendCompletedHandler`）和 `resume(view)`（`Resume`），仅当 `SOCIALDECK_SUSPEND_HIDDEN=1` 时启用；`memory::browser_args()` 新增 `SOCIALDECK_JS_OPTIMIZE_SIZE=0` 去掉 `--js-flags=--optimize-for-size`。
- `src-tauri/src/manager.rs`：`Tab::foreground()` 调用 `memory::resume`；`service_timers` 的 `MemoryStage::Trim` 分支在 `quiet_and_hidden` 时调用 `memory::suspend_hidden`（仅环境变量开启才生效）。`manager.rs`、`lib.rs` 的 `additional_browser_args(memory::BROWSER_ARGS)` 改为 `memory::browser_args()`。

### 2.2 TrySuspend 3 轮实测
报告：`.build/perf-extreme-step2-suspend.json`，设置 `SOCIALDECK_SUSPEND_HIDDEN=1`。
- 3 轮均通过（`report passed=True`）；`processes=31` 不变。
- 空闲 `ws_MiB`：run1 802.1/861.2/871.6；run2 798.9/869.0/879.7；run3 801.0/871.3/881.6；与第 1 步（779–844）处于同一范围，**没有观察到 40%–50% 的下降**。
- `private_ws_MiB` 249–278、`commit_MiB` 780–824 也未见显著改善。**结论：TrySuspend 接入未产生可测内存收益，原因未验证（可能 TrySuspend 返回失败或被页面状态阻止，当前未打日志）。**

### 2.3 未实现：shared WebView2 Environment
- 设计建议要求 `ICoreWebView2Environment10 + put_ProfileName`；经查 `tauri-2.12.7` 的 `WebviewBuilder` 仅公开 `with_environment(environment)`，没有 `profile_name` 入口；`wry-0.57.3` 内部虽用 `controller_opts.SetProfileName`，但 Tauri 层未透出。仅传同一 `data_directory` 会让所有 tab 共享默认 profile，破坏 Cookie/存储隔离（违反安全边界），因此**未启用** `SOCIALDECK_ENV_MODE=shared`。
- 未修改 `native::verified` 为同时校验 ProfileName/ProfilePath（无 Profile 可验证）。**内存下降 50% 的核心目标未达成。**
- `--js-flags=--optimize-for-size` 的 A/B 仅加了开关，未有效实测对比。

## 3. 第 3 步

### 3.1 托盘常驻（可选开关）
- `src-tauri/src/lib.rs`：`CloseRequested` 在 `SOCIALDECK_TRAY=1` 时 `host.hide()` 后返回，不将窗口退出；`Instance.listen` 的第二次启动激活逻辑已存在，会 `unminimize/show/set_focus` 唤醒。未实现系统托盘图标和全局热键（Tauri 默认未启用 tray-icon feature），只做“关闭隐藏到后台 + 再次启动唤醒”。

### 3.2 preflight
- 未实现 `<15 ms`：第 1 步 5 轮 `preflight_done_ms` 为 65–81 ms（run1 冷盘 1558 ms），与阶段 3 的 66–81 ms 相同。未改动 `storage::preflight`/`Index::open` 的同步 I/O（风险高且本轮未完成）。

### 3.3 双指标输出
- `src-tauri/src/smoke/perf.rs`：`PERF n=` 保留并明确为乐观 UI 响应；新增 `PERF switch_present n=200 median_ms=... p95_ms=... max_ms=...`（从点击前 `Instant::now()` 到被 `Event::Inspect` 确认 `report.active` 追上的墙钟，1 ms 轮询，包含进程/线程调度；结果是**呈现代理**，不是 GPU 像素呈现）。
- 最终单轮 `.build/perf-extreme-final2.json`（默认无 suspend）：`switch_input` median 0.80 ms / p95 1.10 ms / max 1.80 ms；`switch_present` median **11.87 ms** / p95 **16.39 ms** / max **18.45 ms**；`shell_ms=1813`、`preflight=1376`（冷盘）、四站 Ready、`passed=True`。
- 早前 `.build/perf-extreme-final.json` 的 present median 83.01 ms 是 `wait()` 80 ms 轮询造成的上限，不代表真实 present，已被 final2 修正。

## 4. 修改文件与验证

- 本轮新增修改：`src-tauri/src/native.rs`（DOCUMENT 过滤）、`src-tauri/src/manager/panes.rs`（visible_now 可选）、`src-tauri/src/memory.rs`（TrySuspend/Resume/browser_args 开关）、`src-tauri/src/manager.rs`（resume/suspend 调用、browser_args）、`src-tauri/src/lib.rs`（tray 可选、browser_args）、`src/App.tsx`（optimisticActive）、`src-tauri/src/smoke/perf.rs`（双指标与 1ms 轮询）。
- 已通过：`pnpm run build`、`pnpm run test:ui`（62/62）、`cargo test --lib --release`（91/91）、`cargo check --features smoke`。
- `pnpm run test:window` 首跑 5 通过 1 失败（`round04` `expected site title zh-CN, got "zh-CN:next"`）；单独复跑 `round04_split_navigation_and_transfers` **通过**（`test result: ok. 1 passed`）。本轮未再次完整重跑 6/6，因此按“首跑失败、单测复跑通过”记录，不宣称全套窗口回归通过。
- 未改 Gmail 白名单、`transition.rs` 材质逻辑、旧邮箱数据结构；`SOCIALDECK_MAIL_ENTRY_MODE` 与 `SOCIALDECK_GLASS_TRANSITION` 保持独立。

## 5. 未解决问题

1. shared WebView2 Environment + Named Profile 未实现（Tauri/wry API 未暴露 profile_name）；内存 −50% 目标未达成，仍 31 进程 / 约 800 MiB WS。
2. TrySuspend 未产生可测内存收益，需打日志确认 TrySuspend 回调结果或换用 `TrySuspend` 触发时机。
3. `shell_ms` run1 冷盘 2102 ms 超过 2000 ms 红线仍偶发；preflight <15 ms 未实现。
4. `switch_present` 为 1 ms 轮询的呈现代理，非真实 GPU 像素呈现；不含 vsync/合成延迟。
5. 乐观提交可能掩盖 native 切换延迟；需要把两者分开报告，不能只引用 `PERF n=0.8 ms` 宣称 100×。
6. `round04` 窗口测试仍存在既有 `zh-CN:next` 偶发失败；完整窗口套件本轮未二次全绿。
7. 本轮未做真实外网/真实登录 Gmail 性能复测；`size=1440 scale=1` 与早前 2880/scale=2 基线不可直接比较内存绝对值。
