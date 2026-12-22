# SocialDeck 1.6 阶段 8：独立回归报告

> 日期：2026-12-22  
> 分支：`feature/v1.6-startup-rust-astra`（基于 `9a13be8`）  
> 汇总自本轮实际执行的构建与测试结果

## 1. 自动化通过

- `pnpm run build`：通过（首包 JS `287.70 kB`，CSS `47.01 kB`；较拆包前 `408.66 kB` / `73.36 kB` 分别下降 **29.6%** / **35.9%**）。
- `pnpm run test:ui`（`vitest run`）：**11 文件 62/62 通过**。
- `cargo test --manifest-path src-tauri/Cargo.toml --lib --release --offline --locked --target-dir src-tauri/target`：**91/91 通过**（含 `transition.rs` 新增 2 项单测）。
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check`：通过。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --release --locked --offline --target-dir src-tauri/target --features smoke --all-targets -- -D warnings`：通过。

## 2. 真实窗口通过

- `pnpm run test:window`：**6/6 通过**（`isolates_workspaces_and_language`、`manages_views_across_two_processes`、`round02_mail_view_and_embedded_webmail`、`round03_ui_uses_real_bridge`、`round04_split_navigation_and_transfers`、`round05_snippets_local_isolation`）。
- 可见窗口专项 `glass_overlay --ignored`：**通过**（深色默认 GPU、浅色 `--disable-gpu`、`shell-backdrop`、`off` 四种模式均通过，160 个中心点样本近黑/近白为 0）。

## 3. 需要人工确认

- 浅色/深色主题下原生玻璃层边缘高光与渐隐的肉眼观感。
- 真实鼠标滚轮、中文输入法组合输入和持续键入在覆盖层存在时的手感。
- 1.53 已有用户数据目录原地升级与旧邮箱数据兼容（本轮仅用临时隔离目录测试）。
- 窗口最小化后恢复、断网后重试与长时间运行（如 8 小时）稳定性。

## 4. 当前环境无法验证

- **Gmail 完整流程**（首次登录、2FA、收件箱、会话保持、退出重登、多空间隔离）：无隔离 Google 测试账号。
- **真实 150% DPI 桌面与跨屏 DPI 切换**：本机桌面固定为 200% 缩放。
- **真实 Windows `EnableTransparency=1` 下的常规构建观感**：本机 `EnableTransparency=0`。
- **`split_peer_ready_ms` 与 `deferred_init_ms` 实测值**：现有 `perf` 脚本仅覆盖单栏无邮件索引的全新临时目录。

## 5. 已知风险

- **200 次热切换偶发长延迟**：阶段 1（基线）、阶段 3（connect-gated）与阶段 4（最终代码默认 GPU 与交替对照 2）均出现过单次 `3.1s–4.2s` 毛刺，导致对应 `perf` 轮次失败；稳定轮次 P95 为 `30.5–43.8 ms`。根因尚未定位。
- **交替对照 3、4 中断**：在 `src-tauri/src/smoke.rs:71` 的 `Layout::new(size, scale).unwrap()` 处遇到无效布局并 panic。
- **未覆盖 `SocialDeck.exe`**：根目录便携版仍为基线构建，未用本分支覆盖。

## 6. 可发布问题（非阻塞）

- 文档与进度报告已区分自动化/专项/待人工项；`git status` 中存在 5 份未跟踪计划与阶段文档（含原有两份）。
- `src-tauri/src/manager.rs` 等文件存在 LF/CRLF Git 提示（不影响编译与运行）。

## 7. 必须阻塞发布的问题

1. **Gmail 主入口（阻塞该项发布）**：阶段 2 为 **Hold**，禁止在未通过隔离测试账号实测前将默认入口切换为内置 Gmail。
2. **原生玻璃过渡（建议暂不默认开启）**：最终版性能复测存在 `4.2s` 偶发毛刺且缺少真实 150% DPI 与 `EnableTransparency=1` 人工验收，默认应保持可独立回退（`shell-backdrop` 或 `off`）。
