# SocialDeck 1.6 阶段 2：Gmail WebView2 可行性验证记录

> 日期：2026-12-22  
> 负责人：Helium  
> 分支基线：`feature/v1.52-mail-rail`（HEAD `9a13be8`）  
> **当前结论：Hold（待隔离测试账号实测）**

本轮已完成代码层静态核查、网络可达性探测与备选路线评估，**未修改任何源码**，也未在可行性结论出来前并行开发两套邮箱路线。因当前环境没有可用的隔离 Google 测试账号与 2FA 设备，真实登录、二次验证、收件箱与会话保持尚待人工实测。

---

## 1. 环境与网络探测（已观察）

- **Git 状态**：分支 `feature/v1.52-mail-rail`，仅有两份未跟踪计划文档（`docs/SocialDeck-v1.6-开发计划书.md`、`docs/SocialDeck-v1.61-开发计划书.md`），无源码改动。
- **网络可达性**：
  - `https://mail.google.com/` → HTTP `301`（`err=0`）
  - `https://accounts.google.com/` → HTTP `302`（`err=0`）

---

## 2. 当前 WebView2 导航限制对 Google 登录的阻塞（已确认事实）

按现有代码，**直接用当前通用网页邮箱打开 Gmail 必然无法完成首次登录**：

1. **精确同源锁定（硬阻塞）**
   - `src-tauri/src/manager.rs:602-608`（内嵌网页邮箱）与 `src-tauri/src/manager.rs:701-707`（独立网页邮箱窗口）均强制 `target.origin() == allowed_origin`。
   - `src-tauri/src/model.rs:30-45` 的 `Site::allows` 同样只允许单个精确域名。
   - 打开 `https://mail.google.com/` 后，首次登录必经 `https://accounts.google.com/`（及可能的 `myaccount.google.com` 等跨域跳转），在当前策略下会被 `on_navigation` 直接取消。
2. **新窗口/弹窗全部拒绝**
   - `src-tauri/src/manager.rs:609`、`src-tauri/src/manager.rs:708` 设置 `on_new_window(|_, _| NewWindowResponse::Deny)`。
   - `src-tauri/src/native.rs:432-458` 的 `attach_webmail` 会拦截 `NewWindowRequested` 并把用户发起的跨域 HTTPS 链接转交给系统默认浏览器（`Event::WebmailExternal`），不会在 WebView2 内完成登录弹窗。
3. **生命周期与快捷键缺口**
   - `native::attach_webmail`（`src-tauri/src/native.rs:383-489`）未挂载 `NavigationStarting`、`NavigationCompleted`、`ProcessFailed`、`GotFocus` 回调。
   - 仅转发 `Ctrl+1..4`（`src-tauri/src/native.rs:416-423`），未转发 `Ctrl+5`。
4. **目录隔离已具备，但删除未清理**
   - `src-tauri/src/mail_accounts.rs:455-468` 已按 `<root>/mail/web/<workspace>/<account UUID>` 隔离 WebView2 数据目录。
   - `Action::Delete`（`src-tauri/src/mail_accounts.rs:1447-1464`）目前只删除凭据和 SQLite 记录，未删除对应 WebView2 profile 目录。

---

## 3. Google 政策限制与备选路线评估

- **政策约束**：Google 官方说明 [Upcoming security changes to Google's OAuth 2.0 authorization endpoint in embedded webviews](https://developers.googleblog.com/en/upcoming-security-changes-to-googles-oauth-20-authorization-endpoint-in-embedded-webviews/) 限制在嵌入式 WebView 中使用 OAuth 2.0 授权端点，可能导致登录被拒绝或触发额外安全拦截。
- **候选路线对比（未获实测结论前不并行开发）**：

| 路线 | 说明 | 已有资产 | 主要风险 |
| --- | --- | --- | --- |
| **路径 A：内嵌 Gmail 网页** | 在独立 Spike 分支中仅放行最小 Google 登录域名白名单（如 `mail.google.com`、`accounts.google.com`、`myaccount.google.com` 及必需的静态/鉴权子域），禁止放开任意外链 | `open_embedded_webmail`、独立 `mail/web/<ws>/<account>` profile | 可能被 Google 检测为嵌入式 WebView 并阻止首次登录或 2FA；仍需补全导航/崩溃/焦点回调与删号清理目录 |
| **路径 B：系统浏览器 OAuth 2.0 + IMAP XOAUTH2 / Gmail API** | 复用外部系统默认浏览器完成 OAuth 授权，通过回环回调换取 Token，不内嵌 Google 登录页 | `src-tauri/src/mail_client/oauth.rs`（PKCE S256 + `127.0.0.1` 回环 + Token 交换/刷新）和 `src-tauri/src/mail_accounts.rs:211-228` 的 Gmail 预设 | 需提供并配置自有 Google OAuth Client ID（桌面应用类型）与合规 scope；无法直接提供原生 Gmail 网页 UI，而是客户端收件箱视图 |

---

## 4. 待隔离测试账号实测清单（尚未验证）

使用**隔离测试账号**（严禁使用主力账号，严禁把密码、验证码、Cookie 或 Token 写入日志）逐项验证：

- [ ] Gmail 首次打开（是否正常渲染登录页，无拦截或报错）
- [ ] Google 登录（输入邮箱/密码后是否出现“此浏览器或应用可能不安全”等提示）
- [ ] 二次验证（短信 / Authenticator / 通行密钥是否可完成）
- [ ] Gmail 收件箱（列表、打开邮件、搜索、写信、草稿、附件）
- [ ] 关闭应用后重新打开（进程完全退出后重启）
- [ ] 会话保持（重启后是否直接进入收件箱，无需重新登录）
- [ ] 退出账号（在 Gmail 内退出登录是否干净清除当前会话）
- [ ] 重新登录（退出后能否再次完成登录与 2FA）
- [ ] 每个工作空间的账号隔离（工作空间 A/B 使用不同 profile 目录，Cookie 与账号互不串号）

---

## 5. 下一步决策

1. **继续路径 A 实测（推荐）**：在独立实验分支制作最小白名单 Spike（仅放行 Gmail 登录必需的 Google 域名，保留独立回退），构建后由人工用隔离测试账号完成上述 9 项验证并给出 Go / No-Go。
2. **直接切换路径 B 评估**：跳过内嵌网页登录实验，基于现有 `src-tauri/src/mail_client/oauth.rs` 评估接入 Google 桌面端 OAuth 2.0 + IMAP XOAUTH2（需准备测试用 Google OAuth Client ID 或应用专用密码）。
