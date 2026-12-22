# SocialDeck 1.6 阶段 6：内置 Gmail 主入口状态（Hold）

> 日期：2026-12-22  
> 负责人：Helium | 安全与架构审查：Astra  
> **当前状态：Hold（受阶段 2 Go/No-Go 门禁阻塞，未实施 Gmail 主入口替换）**

## 1. 为何未在此时替换为 Gmail 主入口

依据 [SocialDeck-v1.61-开发计划书.md](./SocialDeck-v1.61-开发计划书.md) 与 [GMAIL-FEASIBILITY-v1.6.md](./GMAIL-FEASIBILITY-v1.6.md)：

1. 阶段 2 处于 **Hold**：当前环境没有隔离的 Google 测试账号与 2FA 设备，无法验证嵌入式 WebView2 是否被 Google 登录/2FA 政策拦截。
2. 计划书明确规定：**不要在可行性结论出来前同时开发两套邮箱路线**；仅在阶段 2 判定 **Go** 后才执行阶段 6。
3. 因此本轮保留现有 `Panel::Mail` 与 `MailWorkspacePage` 完整可用，不删除或迁移任何旧邮箱数据，也不在未实测的情况下放开 Google 登录域白名单。

## 2. 既有资产与后续最小改动点（待阶段 2 Go 后执行）

- **界面入口**：将第五个入口名称与图标改为 Gmail，保留 `Ctrl+5` 与返回原站点/分屏/焦点逻辑；原 `MailWorkspacePage` 迁入二级入口“管理其他邮箱”。
- **数据隔离**：沿用 `mail/web/<workspace>/<account>` 独立 WebView2 profile 目录；补充 `Action::Delete` 关闭句柄后清理对应目录的逻辑（`src-tauri/src/mail_accounts.rs:1447-1464`）。
- **导航与回调**：为 Gmail 视图补齐最小 Google 登录域名白名单及 `NavigationStarting`、`NavigationCompleted`、`ProcessFailed`、`GotFocus`、`Ctrl+5` 转发。
- **不落盘原则**：不将 Gmail 正文写入 SocialDeck SQLite，不记录密码、验证码、Cookie 或 Token 到日志。

## 3. 若阶段 2 判定 No-Go 的备选路线

- 复用现有 `src-tauri/src/mail_client/oauth.rs`（PKCE S256 + `127.0.0.1` 回环 + Token 交换/刷新）与 `mail_accounts.rs:211-228` 的 Gmail 预设，走系统默认浏览器 OAuth 2.0 + IMAP XOAUTH2 / Gmail API，保持 `mail_entry_mode=workspace` 作为安全回退。
