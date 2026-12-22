# SocialDeck 1.52 累积测试版验收记录

日期：2026-12-21。分支 `feature/v1.52-mail-rail`，HEAD `3efcf00`，基于已完成的 1.51 工作树；包版本仍为 `0.1.0`，未提交发布标签，也未自动推送或对外发布。**最终状态：待人工验收**。

## 交付物（开发机 `.build/v152-06/`，不随源码包）

| 文件 | 字节数 | SHA-256 |
| --- | ---: | --- |
| `SocialDeck.exe`（便携版） | 15,350,784 | `53C2EA5018939949A11FFD4CAAC9A88143AC3EFCB146D5857EBD1D372811111E` |
| `SocialDeck_0.1.0_x64-setup.exe`（NSIS，currentUser） | 4,296,867 | `26618049459FBC6A458E293D4EBE13E6A380301D02E418E2C55F15997F604924` |
| `SocialDeck-v1.52-source.zip`（白名单精简源码） | 见交接 MD 06 记录 | 见交接 MD 06 记录 |

说明：`SocialDeck-v1.52-source.zip` 为白名单精简源码（文件数、字节数与 SHA-256 见 `C:\Users\Admin\Documents\SocialDeck-v1.52.md` 第 6 节 06 记录）。已审计不含 profiles、workspaces、mail 数据、sounds、sqlite3、日志、凭据、target、node_modules 与 `.build`。

## 06 复核与修复

05 的 18 项（R52-01..R52-18）已逐项复核并关闭：2 项 P0（OAuth 2.0 接线、本地桥接/证书指纹与 AccessToken 接线）、3 项 P1（账号切换残留、credentialKind 校验、replace_atomically 回滚）以及全部 P2/P3。逐项处理见 [REVIEW-v1.52.md](./REVIEW-v1.52.md) 的「06 复核处理」；复核补充 1 项 perf 选择器回归（1.52 新增邮箱按钮使 `button.site-button` 从 4 变 5，已改为 `:not(.mail)` 并让 `SOCIALDECK_PERF` 优先走本地 fixture）。新增/更新 [SUPPORT-MATRIX-v1.52.md](./SUPPORT-MATRIX-v1.52.md)。

## 自动验证（最终源码）

| 命令 | 结果 |
| --- | --- |
| `pnpm run build` | 通过；`dist/assets/index-y2xAJAHf.js` 405.76 kB / `index-BEO-jtA8.css` 48.97 kB |
| `pnpm run test:ui` | 11 文件 **60/60 通过**（较 05 的 54 增加 6 项） |
| `pnpm run test:rust` | **89/89 通过**（默认，较 05 的 83 增加 6 项） |
| `cargo test --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --target-dir src-tauri/target --lib` | **91/91 通过** |
| `python tests/mail_migration.py -v` | **5/5 通过** |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | 通过 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --all-targets --target-dir src-tauri/target -- -D warnings` | 通过（零警告） |
| `pnpm run test:window` | **6/6 通过**，170.05 s（含 round02 内嵌网页邮箱、round03 UI、round04 双栏、round05 话术、跨进程） |
| `pnpm run test:perf`（直接外网） | **未通过（环境）**：两次运行四站均 `Failed`（外网 TLS 不可用），未取得数据，不记通过 |
| `pnpm run test:perf`（`SOCIALDECK_LOCAL_PORT=8765` 本地 loopback fixture） | 通过：`frame_ms=1507`、`shell_ms=1995`；200 次切换 median 26.40 / p95 28.70 / max 29.70 ms / over_200 0；`resume_ms=[29.20,29.20,31.00,31.20]`；3 次 idle 31 进程 ws 841.7/885.6/829.8 MiB，`within_ws_1200_mib_target=true` |
| `git -c core.safecrlf=false diff --check` | 通过 |

说明：直接 `pnpm run test:perf` 使用真实四站外网，本机当前外网 TLS 不可用（PowerShell 访问也失败），不是产品回归；在 `src-tauri/src/smoke.rs:284` 把 `SOCIALDECK_PERF` 判在 `local_url` 之前、并修正 `smoke/perf.rs` 的站点按钮选择器后，用本地 HTTP fixture（`SOCIALDECK_LOCAL_PORT=8765`）的等价 perf 通过。上面数据来自这一次本地 fixture，不代表真实登录/外网页面性能。

## 人工验收（待验，10 项）

先彻底退出旧版并备份 `%LOCALAPPDATA%\app.socialdeck.desktop`，再使用 `.build/v152-06/SocialDeck.exe` 或 `SocialDeck_0.1.0_x64-setup.exe`：

| # | 验收项 | 状态 |
| --- | --- | --- |
| 1 | 左侧栏四站 + 邮箱同列展示与 `Ctrl+1..5` 切换 | 待验 |
| 2 | 从邮箱切回四站准确恢复原单/双栏与焦点 | 待验 |
| 3 | 服务商预设自动识别（QQ / 163 / Gmail / Outlook / 自定义） | 待验 |
| 4 | 账号密码与授权码/应用专用密码登录及在线更新凭据 | 待验 |
| 5 | OAuth 外部系统浏览器授权 + 本地回环回调 + Token 刷新 | 待验 |
| 6 | 访问令牌 / 本地桥接（证书指纹锁定）登录与公网防降级 | 待验 |
| 7 | 通用网页邮箱在主窗口内嵌隔离打开（及可选拆出独立窗） | 待验 |
| 8 | 文件夹列表、按需读信、HTML 净化与远程图片默认拦截 | 待验 |
| 9 | 通知中心点击直达对应邮箱账号/邮件 + 自定义提示音不回退 | 待验 |
| 10 | 1.51 已有数据无损升级（`003→004`）、150% 缩放与 960×640 布局 | 待验 |

未做：真实服务商 OAuth/IMAP/TLS、真实 Windows 凭据库、真实 Toast、真实 WebView2 网页邮箱、NSIS 实际安装/覆盖升级/卸载、8 小时稳定性与 150% DPI 人工验收。1.5/1.51 既有待验项保持待验。
