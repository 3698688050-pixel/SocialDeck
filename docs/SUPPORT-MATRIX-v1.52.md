# SocialDeck 1.52 邮箱与通知支持矩阵

日期：2026-12-21 · Windows x64（1.52 累积测试版，未实测的外部服务商均标注为**待验**）

## 1. 接入模式能力对比

| 模式 | 统一收件箱 / 增量同步 | 系统桌面通知 / 提示音 | 远程标星 / 已读 / 移动 / 归档 / 删除 | 独立 / 内嵌 WebView 窗口 | 限制说明 |
| --- | --- | --- | --- | --- | --- |
| 通用网页邮箱（`web`） | 不支持 | 不保证（依赖站点网页自身） | 不支持（所有远程写能力位固定关闭） | 支持：主窗口内嵌隔离 WebView2 或拆出独立窗口（按空间 + 账号 UUID 独立目录，强制 HTTPS、拒绝内嵌凭据、无本地 IPC） | 不读取网页 DOM 或正文；使用官方网页已有功能 |
| 标准邮箱连接器（`standard`：IMAP + 可选 SMTP） | 支持（隐式 TLS / 强制 STARTTLS、IDLE + 有上限轮询） | 支持（仅固定文案 Toast，隐藏主题/发件人） | 仅启用当次探测确认的写能力（`SELECT [READ-WRITE]` + `MOVE` / `UIDPLUS` / `IMAP4rev2`）；移动/归档/删除须二次确认且重验 `UIDVALIDITY` | 不需要（通知中心集中管理） | 拒绝明文降级与证书/主机名错误；不提供自动群发 |
| OAuth 2.0（外部系统浏览器，用户自有公共客户端） | 支持（拿到 Token 后按 IMAP XOAUTH2 认证） | 同标准邮箱 | 同标准邮箱 | 不需要（不在内嵌 WebView 内运行 OAuth） | 用户填写自己的 HTTPS 授权/Token 端点、Client ID、scope；PKCE S256 + 一次性 state + 随机 127.0.0.1 回环，系统默认浏览器授权；不内置客户端密钥；到期用 refresh token 刷新。真实服务商待人工验收 |
| 访问令牌 / 高级自定义（`accessToken`） | 支持（Bearer Token → XOAUTH2） | 同标准邮箱 | 同标准邮箱 | 不需要 | 手填主机、端口、TLS 与登录名；令牌存 Windows 凭据管理器；测试连接不发邮件 |
| 本地受信任桥接（如 Proton Bridge） | 支持（仅显式勾选本地桥接模式时） | 同标准邮箱 | 同标准邮箱 | 不需要 | 仅 127.0.0.0/8、::1 回环地址可启用；需要 64 位十六进制服务器证书 SHA-256 指纹并作为该回环连接的信任锚（仅此回环路径，公网永远 WebPKI，不降级、不跳过证书校验）；未勾选/公网主机一律拒绝 pin 或走 WebPKI |

说明：`officialAuthorization` 旧枚举仅保留反序列化兼容，无新增入口、不会自动启用。

## 2. 常见邮箱服务商预期路径与实测状态

| 服务商 | 网页模式 | 标准连接器（IMAP / SMTP） | OAuth 2.0（用户自有客户端） | 当前实测状态 |
| --- | --- | --- | --- | --- |
| Gmail | 支持（内嵌/独立 HTTPS 内嵌 WebView） | 开启两步验证后使用应用专用密码（隐式 TLS 993 / 465） | 可配置自有 Client（PKCE S256，回环回调） | 待验（需用户测试账号人工验收） |
| Outlook / Microsoft 365 | 支持（内嵌/独立 HTTPS） | 仅服务商策略允许基本/应用密码时可用；否则用网页模式 | 可配置自有 Client | 待验 |
| QQ 邮箱 / 网易邮箱 / Yahoo | 支持（内嵌/独立 HTTPS） | 使用服务商生成的授权码 / 应用专用密码与 TLS 配置 | 不适用 | 待验 |
| Proton Mail | 支持（内嵌/独立 HTTPS） | 用户已安装官方 Proton Mail Bridge 时：勾选本地桥接模式 + 回环主机 + 证书 SHA-256 指纹 | 不适用 | 待验（仅回环，需显式指纹） |
| 企业 / 自建域名邮箱 | 支持（内嵌/独立 HTTPS） | 支持 DNS SRV 自动发现（需人工核对主机/端口/TLS）或手动 TLS 配置 | 视服务商（用户自有 Client） | 待验 |
| 仅网页 / 关闭 IMAP 的邮箱 | 支持（通用 HTTPS 网页邮箱） | 不支持（无统一收件箱能力） | 不适用 | 待验 |

## 3. 通知来源与操作边界

| 来源 | 通知获取方式 | 本地管理（已读/未读/静音/关闭） | 打开原平台 | 远端消息写操作 |
| --- | --- | --- | --- | --- |
| 标准邮箱（IMAP） | 后台工作线程 IMAP IDLE / 轮询，同事务写入 SQLite | 支持（单条与批量） | 通知中心「打开邮件」直达对应账号/邮件，邮箱工作台按需读信 | 仅按当次探测能力位显示；移动/归档/删除须确认且 Rust 端二次校验 |
| 通用网页邮箱 | 不读取网页 DOM 或正文 | — | 主窗口内嵌隔离 WebView2，可选拆出独立窗口 | 禁用 |
| 四大社交平台（WhatsApp / X / Instagram / Telegram） | 仅转发 WebView2 原生通知元数据（Tag / Timestamp / IsSilent），默认拒绝未授权与非目标源，禁止持久化到 profile | 支持（仅管理 SocialDeck 本地提醒记录） | 支持（一键切换对应平台） | 禁用（绝不修改或删除平台原消息，不抓取聊天内容） |
| 应用状态（断线 / 同步失败 / 冲突 / 重授权） | 本地管理器产生 | 支持 | — | 冲突时支持带确认清理本地失效游标并重建同步 |

## 4. 安全边界（1.52 静态复核）

- 邮件 HTML 仅在 Rust 端 `sanitize.rs` 白名单净化后回传；`on*`、style、`script`/`iframe`/`object`/`form`/`svg`/`math` 等整段丢弃，`javascript:`/`data:` 链接拒绝；远程图片默认拦截并计数，按次放行后 `referrerpolicy="no-referrer"`。
- 正文外链只能通过 shell 的 `open_external_link` 命令（`https`、无内嵌凭据），经系统确认对话框后交默认浏览器；不直接放开 `target=_blank`。
- 凭据只在 Windows Credential Manager；`SecretBytes` 的 Debug 已脱敏；SQLite 不含密码、授权码、Token 或正文；OAuth 换码/刷新不打印请求/响应体。
- 本地桥接 pin 只在 `bridge_tls_config`（回环 IP 校验）之后使用；`Client::new` 其他路径均为 WebPKI 根 + 主机名校验。
- 内嵌网页邮箱 profile 目录按 workspace/account 隔离、`verified_dir` 逐级防重解析点并 `native::verified` 复核；capability 只授 `shell`，每个命令 `authorize()`。
- 不提供自动发信；`send_test` 仅测试代码，`TestConnection` 只做 `check_submission`。
