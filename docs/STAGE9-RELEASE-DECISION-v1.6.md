# SocialDeck 1.6 阶段 9：最终合并与发布判断

> 日期：2026-12-22  
> 分支：`feature/v1.6-startup-rust-astra`（基于 `9a13be8`，保留 `v1.53-ui` 标签作为回退点）

## 1. 三项功能独立裁决

| 功能 | 裁决 | 依据 | 独立回退方式 |
| --- | --- | --- | --- |
| **启动提速（阶段 3）** | **Go（建议合并）** | 前端首包 JS 降 29.6%、CSS 降 35.9%；修复首站与 `bridge.connect()` 争抢后稳定轮次 `shell_ms` 为 `513–519 ms`（优于阶段 1 基线 `556–605 ms`）；Rust 91/91、UI 62/62、Window 6/6 全通过 | 回退 `src/App.tsx` 懒加载与 `lib.rs`/`manager.rs`/`panes.rs`/`notifications.rs` 启动提交簇，不影响玻璃过渡与邮箱数据 |
| **玻璃过渡（阶段 4）** | **Hold（暂不默认开启，可合入原型开关）** | 可见窗口专项 `glass_overlay` 4 种模式全部通过，但最终版默认 GPU 复测出现 `4201.80 ms` / `4257.20 ms` 偶发长延迟；且本机 `EnableTransparency=0`、缺少真实 150% DPI 与肉眼验收 | 设置环境变量 `SOCIALDECK_GLASS_TRANSITION=off` 或 `shell-backdrop`，无需回滚启动优化 |
| **内置 Gmail 主入口（阶段 6）** | **Hold（暂不实施替换）** | 阶段 2 缺少隔离 Google 测试账号与 2FA 设备，Google 嵌入式 WebView 政策风险尚未实测确认 | 保持现有 `MailWorkspacePage` 与 `Ctrl+5` 默认行为，不删旧数据、不改旧邮箱兼容性 |

## 2. 发布前收尾建议

1. 根治 `perf` 中偶发的 `3.1s–4.2s` 切换毛刺及 `smoke.rs:71` 无效布局中断（需单独排查）。
2. 提供隔离 Google 测试账号完成 [GMAIL-FEASIBILITY-v1.6.md](./GMAIL-FEASIBILITY-v1.6.md) 的 9 项清单后，再决定 Gmail 走路径 A（内嵌网页）还是路径 B（系统浏览器 OAuth 2.0 + IMAP XOAUTH2）。
3. 在真实 `150%` DPI、`EnableTransparency=1` 的 Windows 机器上完成阶段 7 人工肉眼验收后，再评估将 `native-overlay` 设为默认。
