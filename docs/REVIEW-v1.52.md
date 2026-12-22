# SocialDeck 1.52 第 05 轮独立只读安全与回归审查

- 日期：2026-12-21
- 仓库：`C:\Users\Admin\Documents\SocialDeck`，分支 `feature/v1.52-mail-rail`，HEAD `3efcf00`，工作树含 01–04 轮未提交改动
- 方法：只读静态审查。未修改源码、测试、配置或用户数据文件（本轮只写本报告及仓库外 `SocialDeck-v1.52.md` 的交接记录）；未运行构建、测试或打包（避免写入 target、node_modules 等）；未读取真实邮箱凭据、账号或邮件。下文引用的测试数字来自第 6 节记录，不代表本轮复跑。
- 严重度：**P0 阻断** = 阻止 06 轮完成验收或发布；**P1 高危** = 安全/数据高风险，接入后会造成误操作；**P2 中等** = 功能、恢复或一致性的边界缺陷；**P3 低危** = 轻微不一致、死代码或加固项；**观察** = 未验证或需产品确认。

## 总体结论

**可进入 06 修复轮；当前不可发布，也不可进入人工验收。**

- 底层的 HTML 白名单净化、凭据存储边界、TLS 主机名校验、WebView2 数据目录隔离与 004 迁移的静态设计基本成立：未发现可直接利用的 XSS 绕过，未发现把密码/授权码/Token/正文写入 SQLite、日志或快照的路径，也未发现能放宽公网 TLS 的开关。
- 但 1.52 两条被列为验收项的登录路线完全没有接到生产代码：**OAuth 2.0 外部浏览器授权（P0）** 和 **本地桥接证书指纹 / AccessToken 登录（P0）** 都只有单测里的孤岛函数，没有 Action、没有命令、没有 UI 入口。这推翻了第 01 轮「已实现」的记录口径，属于**阻断项 2 项**。
- 另有三项 P1 高危：切换邮箱账号后 `selectedMessage`/`body` 不清空，旧账号的邮件仍在屏幕上且「标为已读/标星/删除」会带新账号 accountId 发出（可能误改另一账号同 UID 的邮件）；「更新凭据」的 credentialKind 不与账户认证方式校验，默认值就能把新密码写进不被使用的槽位并提示成功；`replace_atomically` 的回滚失败被 `let _ =` 吞掉且没有失败注入测试。
- 本轮共列 18 项：**P0 阻断 2 项、P1 高危 3 项、P2 中等 8 项、P3 低危 5 项**。其余为外链确认缺失、能力位未消费、通知中心无法直达账号等 P2 与若干 P3。

### 逐项结论（7 项）

| # | 审查项 | 结论 | 摘要 |
| --- | --- | --- | --- |
| 1 | HTML 正文净化与前端渲染 | 部分通过，有缺口 | 白名单实现未发现可直接利用的 XSS：`on*`/style 不进入输出，javascript:/data: 被拒，svg/math 等流内容被整段丢弃；外图默认拦并计数、放行后 `referrerpolicy="no-referrer"`。但正文外链的确认/系统浏览器通路不存在（R52-06），阅读器不消费能力位（R52-07）。 |
| 2 | OAuth 流程（PKCE/state/回环） | 不通过：未接线 | `OauthFlowGuard` 的 PKCE S256、一次性 state、端口/路径绑定、过期检查只有单测引用；无 Action 变体、无命令、UI 的 oauth 选项仍 disabled。接入前仍有 redirect_uri 缺参、state 未绑 account 等缺口（R52-01、R52-10、R52-11）。 |
| 3 | 凭据与隐私 | 部分通过 | 凭据只走 Windows Credential Manager；`SecretBytes` Debug 已脱敏；SQLite 无密码/令牌/正文列；无生产日志路径。`replace_atomically` 回滚吞错（R52-05）、更新凭据 kind 不校验（R52-04）、切换账号残留旧邮件（R52-03）。 |
| 4 | TLS 与本地桥接 | 公网不降级（通过）；桥接未接线 | 所有实际连接固定 rustls WebPKI + 主机名校验；`bridge_tls_config` 仅回环且有 pin，但无任何生产调用，`Client::new` 永远 `wire::config(roots)`（R52-02）。 |
| 5 | 内嵌网页邮箱与四站 WebView2 隔离 | 通过（静态） | 独立 profile（`mail/web/<ws>/<acct>`，verified_dir 持句柄防重解析点 + Identity 复核）；导航限 exact origin；new-window 拒绝；capability 仅 `webviews:["shell"]` 且每个命令再 `authorize()`；`Panel::Mail` 不改 deck，回切按原 deck place。 |
| 6 | SQLite 001→004 迁移 | 通过（静态）；新列未被使用 | 004 有应用 id/版本/foreign_keys 守卫，ALTER 在一个事务内，只加可空/带默认列，不含密码/令牌/正文。迁移测试含 001→002→003→004 与失败回滚。新增的 9 列只有 `index.rs:99` 的存在性查询引用，未读写（见 R52-02）。 |
| 7 | 账号维护、话术复制、通知中心直达 | 部分通过 | 话术只调用 `bridge.copyText`（不读网页/不监听剪贴板）；无发信 IPC（`send_test` 仅测试调用）；删除有 UI 确认与 Rust `requires_confirmation` 双闸。但账号切换残留（R52-03）、凭据维护有假成功（R52-04、R52-08）、通知中心只有通用底部按钮（R52-09）。 |

## 发现（按严重程度）

### P0 阻断

**R52-01（P0）OAuth 2.0 全流程仍是孤岛：没有 Action、没有命令、没有 UI 入口，验收项无法闭环**

- 位置：`src-tauri/src/mail_accounts.rs:43-84`（`Action` 无 OAuth 开始/完成变体）；`src-tauri/src/mail_accounts.rs:663-816`（`OauthFlowGuard`、`start_loopback`、`authorization_url`、`exchange_oauth_code`、`refresh_oauth_token` 只在 1204-1320 的单测中有引用）；`src-tauri/src/mail_accounts.rs:991`（`AddStandard` 遇 `MailAuthMethod::Oauth` 直接 `Unsupported`）；`src-tauri/src/lib.rs:399-416`（invoke_handler 无 OAuth 命令）；`src/MailAccountsPage.tsx:534`（`<option value="oauth" disabled>`）、`src/MailAccountsPage.tsx:92,190`（文案写明「暂未启用」）；`src-tauri/migrations/mail/004.sql:22-25` 的 `oauth_authorization_endpoint`/`oauth_token_endpoint`/`oauth_client_id`/`oauth_scope` 四列在 `mail_client/index.rs` 无任何读写。
- 风险/触发：用户在「添加邮箱」的认证方式里看不到可用 OAuth；若从 IPC 送 `auth: oauth` 的 `addStandard` 会得到 `unsupported`。`authorization_url` 生成的链接没有调用方，`state` 从未被创建也从未被消费，`exchange_code`/`refresh` 从不发生。1.52 验收表「OAuth 外部系统浏览器授权 + 本地回环回调 + Token 刷新」与 1.2 的「真正可用」要求无法测，也不能上线。
- 建议：在 `mail_accounts` 增加 `OAuth Begin/Complete/Reauth` 等 Action（或独立命令），由 Manager 单线程持有的进程级 `OauthFlowGuard` 承接 `start_loopback` → 用户点击后由系统默认浏览器打开 `authorization_url` → `wait_for_callback` 的 `consume` 成功才换码 → `exchange_oauth_code` → 把 `access_token`/`refresh_token` 写 `CredentialKind::OauthAccessToken/OauthRefreshToken`；把 `MailAccountsPage.tsx:534` 的 disabled 去掉并做成功/失败闭环测试（错 state、重放、错 workspace、过期、端口不符）。做不到就删除该验收项并保留禁用文案，不能记为「已完成」。

**R52-02（P0）本地桥接证书指纹、AccessToken 登录未接入：只有死代码与 004 的空列**

- 位置：`src-tauri/src/mail_client.rs:32-42` 的 `bridge_tls_config` 只有 `src-tauri/src/mail_client/tests.rs:505-507` 引用；`src-tauri/src/mail_client.rs:84-92` 的 `Client::new` 永远 `wire::config(roots)`，没有 pin 参数；`src-tauri/src/mail.rs:142-147` 的 `MailEndpoint` 与 `176-184` 的 `MailAccount` 没有 bridge 字段；`src-tauri/src/mail_accounts.rs:325-346` 的 `BridgeConfig` 只在 1279-1290 的测试里；`src-tauri/src/mail_client/index.rs:99` 只把 `bridge_mode,bridge_cert_sha256` 放进存在性查询，`list()`（221-224）不选、`register_login()`（119-122）不写；`src/MailAccountsPage.tsx:531-535` 的 auth 选项只有 appPassword/password（oauth disabled），无 accessToken，无任何桥接/指纹输入。
- 风险/触发：`AccessToken` 与桥接只存在于 `MailAuthMethod` 枚举与 004 的列；用户无法选择、无法保存，`Client::new` 也不会用 pin。1.52 验收表「访问令牌 / 本地桥接（证书指纹锁定）登录与公网防降级」不可达。静态看**没有**放宽公网 TLS：现有生产路径仍是 `wire::config(roots)`（WebPKI），`bridge_tls_config` 强制 host 经 `IpAddr::is_loopback()` 且 `PinnedVerifier` 先 `inner.verify_server_cert` 再比叶子 sha256；没有任何可给公网主机开 pin 的入口——但也因为整个功能未接线而毫无作用。
- 建议：把 bridge 配置加入 `MailAccount`/`MailEndpoint` 并用 004 的列落地读写；只在「显式桥接 + 回环 IP + 64 位十六进制指纹」时把 `Client::new` 的 TLS 换成 `bridge_tls_config`，其他一律 WebPKI；UI 加「本地桥接模式」开关、指纹输入与回环提示，并把 `AccessToken` 选项、`auth=accessToken` 的 AddStandard 路径补到可选。补 pin 错/公网 host 拒绝/非回环回退的测试。

### P1 高危

**R52-03（P1）切换邮箱账号不清空 `selectedMessage`/`body`：旧账号正文留在新账号视图，写操作会带新账号 id 发出**

- 位置：`src/MailWorkspacePage.tsx:241-248` 的清空 effect 只依赖 `loadAccounts`（其 useCallback 依赖见 224-239，不含 `selectedAccountId`），点账号 chip 只 `setSelectedAccountId`（459-462）；`272-296` 的 selectedAccount effect 在 standard 分支只设 folders/messages（293-295），不设 `setSelectedMessage(null)`/`setBody(null)`/`setViewMode`/`setConfirmDelete`；`349-360` 的 `runAction` 用 `accountId: selectedAccount.scope.accountId` 配 `remoteId: msg.remoteId`（来自旧账号 `selectedMessage`）；`325-347` 的 `openMessage` 同样用当前 `selectedAccount`。
- 风险/触发：在账号 A 打开一封邮件 → 点账号 B 的 chip → 阅读器仍显示 A 的正文/主题（`body?.subject || selectedMessage.subject`，666-667）；此时点「标为已读/标星/删除」会把 A 的 `remoteId(folder,uidValidity,uid)` 配 B 的 accountId 发送。`mail_workspace::apply_remote_with_store:306-318` 只查 B 的能力位，若 UIDVALIDITY 恰好相同就会改/删 B 的同 UID 邮件；多数情况报 `sync_conflict`，但 UI 仍留 A 的正文。点 chip 不清 `credSecret`（见 R52-12），也不是唯一残留的跨账号状态。
- 建议：在 `selectedAccountId`/`selectedAccount` 变化时同步清空 `selectedMessage`、`body`、`viewMode`、`confirmDelete`、`credSecret`（用 `useEffect([selectedAccountId])` 或给组件 `key={accountId}`）；`runAction`/`openMessage` 发送前校验 `selectedMessage.scope.accountId === selectedAccount.scope.accountId`，Rust 侧对 `remote_id` 的 scope 再由 Index 复核。补「A 选信 → 切 B → 无残留、无操作」的回归测试。

**R52-04（P1）「更新凭据」不校验 credentialKind 与账户认证方式：默认值把新密码写进不会被读的槽位，界面却报成功**

- 位置：`src-tauri/src/mail_accounts.rs:1052-1062`（kinds 只看用户传的 `credential_kind`，不看 `imap.auth`/`smtp.auth`）；`src-tauri/src/mail_client.rs:126-137`（认证按 auth 选槽：AppPassword 读 `CredentialKind::AppPassword`，Password 读 ImapPassword/SmtpPassword，AccessToken 读 AccessToken）；`src-tauri/src/mail_accounts.rs:860-871`（`ProbeSecret::read` 忽略 `CredentialKey.kind`，对任意槽都返回新 secret，故错 kind 的 probe 也会成功）；`src/MailWorkspacePage.tsx:200`（`credKind` 默认 `appPassword`）、520-528（三个 option 无禁用/过滤）。
- 风险/触发：对一个 Password 认证的账号点「更新凭据」，默认「授权码」→ 输入正确密码 → `mailbox.probe()` 通过 → 只写 `CredentialKind::AppPassword` 槽 → 提示「凭据已更新。」（411-413）。但 `Client::sasl` 对 Password 读的 `ImapPassword`/`SmtpPassword` 从未被改，旧密码仍生效；用户以为已轮换泄露凭据。AppPassword 账号选「密码」同理，AccessToken 账号也一样。
- 建议：由 `account.connection` 的 `imap.auth`（及 smtp.auth）推导唯一允许的 `CredentialInputKind`，后端不匹配直接 `InvalidConfiguration`；`ProbeSecret` 改为只对预期 `CredentialKind` 的 read 返回 secret（其余 `Ok(None)`），让 probe 能验出槽位不符；前端按账户过滤 option 并默认正确值；补三种 auth × 三种 kind 的矩阵测试。

**R52-05（P1）`replace_atomically` 的回滚失败被 `let _ =` 吞掉，且「回滚恢复」测试从未制造失败**

- 位置：`src-tauri/src/mail_credentials.rs:94-106`：`store.write(key, secret)` 失败后 `for (old_key, old_secret) in previous { let _ = store.write(&old_key, secret); ... let _ = store.delete(...) }`，再 `return Err(error)`；回滚既未读回验证也无错误上报。`src-tauri/src/mail_credentials.rs:225-245` 的 `atomic_replace_restores_previous_values_on_store_failure` 只测写成功的 happy path（断言 new-token），没有失败注入，也没有断言旧值仍在。
- 风险/触发：一次更新两个槽（Password → ImapPassword+SmtpPassword）时第 2 个 CredWrite 失败、第 1 个已写；若随后的回滚写也失败（Credential Manager 瞬时错误/配额），旧密码已丢且函数只返回最初的 write 错误，无法知道状态不确定。「更新凭据失败不会覆盖旧值」目前只有「probe 失败所以没写」一层成立，写入期失败不保证。
- 建议：回滚逐个检查 `CredentialStore::write/delete` 结果并 readback 比对；回滚失败返回特定的 `CredentialStore` 状态并提示用户手动重试/检查凭据管理器；用可注入“第 N 次 write 失败 + rollback 也失败”的 MemoryStore 测所有分支，并把当前名不副实的测试补齐。

### P2 中等

**R52-06（P2）净化后的正文外链没有「点击 → 确认 → 系统浏览器」通路：`target="_blank"` 被 shell 的 on_new_window 直接拒绝**

- 位置：`src-tauri/src/mail_client/sanitize.rs:627-633` 给 `<a>` 输出 `target="_blank" data-external-link="true" rel="noopener noreferrer"`；`src/MailWorkspacePage.tsx:760-764` 只 `dangerouslySetInnerHTML`，没有任何 onClick/事件委派；`src-tauri/src/lib.rs:494-495` 的 shell builder 对一切新窗 `NewWindowResponse::Deny`。全仓 `transfers::external` 只从 `manager.rs:1069`（WebmailExternal）和 `panes.rs:359`（Browser Signal::External）调用，读信页没有 emitter。
- 风险/触发：点正文里的普通 HTTPS 链接毫无反应（不是没有确认，是整条路都没有），1.3「正文内点击普通 HTTPS 链接经确认交由系统浏览器打开」验收不通过；同时 `sanitize_link_href`（`sanitize.rs:225`）还允许 `http` 链接。当前不构成泄露（不打开、无 referrer），修复时不能简单放开默认新窗。
- 建议：在 `.mail-ws-html` 容器上做点击委派：只取 `closest('a[data-external-link]')` 的 href，`preventDefault()`，走 Rust 的 `transfers::external` 现有确认框（其 destination 仅接受 https/443 且显示 canonical origin）；非 https 丢弃；抑制 Ctrl/middle-click 的默认行为（现有 on_new_window Deny 兜底）。

**R52-07（P2）邮箱工作台不消费能力位，且 UI 没有移动/归档入口**

- 位置：`src-tauri/src/mail_workspace.rs:68-79` 的 `Response` 无 capabilities 字段；`src/MailWorkspacePage.tsx:668-718` 对任何 standard 账号无条件渲染「标为已读/未读」「标星」「删除」按钮；`mail_workspace.rs:306-318` 后端 `action.allowed_by(effective)` 会拒（`ServerCapabilityMissing`），但前端只显示泛化 `c.error`。全文无 move/archive 按钮（grep `move|archive|归档|移动` 无匹配），尽管 `MailMessageAction` 与 `mail_workspace.rs:276-326` 分支已有。
- 风险/触发：无 `delete_messages` 能力的账号能看到可点的删除入口，点了报「操作未完成」；「保留能力位」与「移动/归档」验收缺失。后端仍有 `allowed_by`/`requires_confirmation`，不会真的越权，故 P2。
- 建议：让 `mail_workspace::Response` 加 `capabilities`（从 `index.capabilities_map`，Apply 后用 `probe_writable` 更新），前端按 `canManageMail` 同样规则门控并禁用无能力按钮；从 `listFolders` 提供目标文件夹，补 move/archive 的确认对话框与测试。

**R52-08（P2）`UpdateCredentials.login` 只用于 probe，成功后不落库**

- 位置：`src-tauri/src/mail_accounts.rs:1037-1042` 用 `login` 进去 probe；之后 1075 只 `replace_atomically(...)`，没有对 `mail_accounts.login_name` 的 UPDATE（`mail_client/index.rs:207-216` 只有 get_login，无 setter；唯一 INSERT 在 121）。`MailWorkspacePage.tsx:516-554` 的更新凭据面板也没有 login 输入。
- 风险/触发：调用方传新登录名以为更新了，DB 仍是旧 login_name，下次认证用旧名失败。建议：增加 `set_login` 并在同一事务中校验/更新，或从 Action 删除该字段。
- 建议：同上。

**R52-09（P2）通知中心「直达」只有一个不带参数的底部「邮箱」按钮：不能直达对应账号，更无法到邮件**

- 位置：`src/NotificationCenterPage.tsx:1018-1024` 的 footer `<button onClick={() => onOpenMail()}>` 不传 `accountId`；`938-948` 的 `onOpenMail?: (accountId?: string)` 形参在文件内没有其他调用；没有逐条事件的「打开邮件」链接。`src/App.tsx:848-851` 只 `setTargetMailAccountId(accountId ?? null)` 后 `void bridge.openMail()`；`MailWorkspacePage.tsx:194-222` 只接受 `initialAccountId`，没有 message/remoteId 参数。
- 风险/触发：1.52 验收「通知中心点击直达对应邮箱账号/邮件 + 自定义提示音不回退」不成立；只能打开默认选择账号的邮箱工作台。`targetMailAccountId` 一旦被设也从不复位（`App.tsx:320`）。建议：每条 mail 事件用 `event.origin.accountId` + `event.origin.remoteId` 调 `onOpenMail(accountId, remoteId)`；MailWorkspacePage 依 initial 参数选中账号、加载 folder 并选中 message；加回归测试。

**R52-10（P2）OAuth 换码请求缺 `redirect_uri` 参数：真实服务商会以 invalid_grant 拒绝**

- 位置：`src-tauri/src/mail_client/oauth.rs:30-38` 的 `exchange_code` 只发 `grant_type/code/code_verifier/client_id`；而 `mail_accounts.rs:687-704` 的 `authorization_url` 的授权请求带了 `redirect_uri`。RFC 6749 §4.1.3 要求在授权请求里出现 redirect_uri 时换码也要带同一值；Google/Microsoft 如实校验。`refresh`（52-59）也未带 scope（可选，低）。
- 风险/触发：即使把 R52-01 接好，真实 OAuth 仍会在 exchange 步失败/账号无法添加。建议：`exchange_code` 增加 `redirect_uri: &Url` 参数并加入表单；加断言两次请求的 redirect_uri 完全一致（含端口/路径）的测试。

**R52-11（P2）OAuth pending 只绑定 workspace，不绑定账号；同 workspace 多账号之间可互领 state**

- 位置：`src-tauri/src/mail_accounts.rs:653-658` 的 `PendingOauth` 只有 `workspace_id, redirect_uri, code_verifier, expires_at_ms`，无 account_id；`start/consume`（706-788）签名只收 `&MailWorkspaceId`。`consume` 的「错 workspace 不烧 state」测试（1220-1226）说明 workspace 是唯一比对对象。
- 风险/触发：同一空间有两个账号做授权时，A 发起的 state 可被 B 的 complete 调用正常消费（只要拿到 state 字符串），A 的 code_verifier 也会被用于 B 的 exchange——授权落到错误账号。接入 R52-01 时必须修：PendingOauth 增 `account_id`/purpose，`consume` 比对；同一时刻每账号只允许一个 pending（新 start 作废旧 state），加跨账号测试。

**R52-12（P2）凭据输入与若干阅读状态跨账号切换不清：`credSecret` 会保留并可误发给新账号**

- 位置：`src/MailWorkspacePage.tsx:199-201` 的 `credSecret` 是组件 state；成功 411 和「取消」549 才 `setCredSecret('')`；点「更新凭据」来回切换 477-481 只 `setShowCreds(v => !v)`；账号 chip 459-462 只换 id。不 `setCredSecret('')` 也不 `setShowCreds(false)`。
- 风险/触发：在 A 的凭据面板打了新授权码后切 B，面板和新值还在；点保存会把 A 的秘密发到 B 的 `updateCredentials`（probe 可能过，见 R52-04）→ 写入错误账号。建议：切账号/折叠面板/卸载时统一清空并 `setShowCreds(false)`；输入框加 `key={selectedAccountId}`。

**R52-13（P2）`mail_workspace::apply_remote_with_store` 先改远端再改本地，本地失败没有对账**

- 位置：`src-tauri/src/mail_workspace.rs:319-320`：`mailbox.apply_action(...)?; index.apply_local_action(...)?;` 若第二步 SQLite 失败，返回 `Err` 但服务器邮件已动（移动/删除），本地列表还显示旧条目；下一次刷新前状态误导。建议：本地失败时标记需重新同步并返回可识别状态，触发 `syncFolder`；本地更新改成 `UPDATE ... RETURNING` 校验；补本地失败注入测试。

### P3 低危 / 加固

**R52-14（P3）`OAuthTokenSet` 派生 `Debug` 会打印令牌值；OAuth HTTP 请求/响应串未 `Zeroizing`**

- 位置：`src-tauri/src/mail_client/oauth.rs:8-13` `#[derive(Clone, Debug, PartialEq, Eq)]` + `Zeroizing<String>` 的 Debug 委托内部字符串（并非自动脱敏）；`118-122` 的 `encoded` 表单串（含 code/verifier/refresh_token）与 180 的响应 `String` 都是普通 `String`。全仓无日志调用，仅内存/panic 面；建议去掉 Debug 或手写 redacted，`encoded`/响应体也 Zeroizing，测试改 `assert_eq!` 输出时避免整结构 debug。

**R52-15（P3）`wire.rs` 留着一份错误的 `sha256` 死代码（49 个 K 常量、循环 0..49）**

- 位置：`src-tauri/src/mail_client/wire.rs:111-175`，`#[allow(dead_code)] fn sha256`，数组只有 49 项、常量错位，结果不可能正确；生产用的 `mail_accounts::sha256` 是对的。建议删除该副本，避免未来有人调用；用真实测试向量固定 `sha256("abc")`。

**R52-16（P3）OAuth 回环监听遇到第一次畸形连接就整体失败（本机端口占位 DoS）**

- 位置：`src-tauri/src/mail_accounts.rs:604-609` 的 `wait_for_callback` 对 `read_loopback_request(stream, port)?` 的 Err 直接 `?` 返回，循环不再等；任何本地进程连上发一行垃圾即可中止整次授权。`read_loopback_request` 622-651 也只在读先 `GET` 后写响应。建议对单次坏请求 continue（记次数上限），不把 `?` 抛到外层；保留 deadline 重算 `now_ms`（当前 593 的 now 是传入常量）。`wait_for_callback` 未测任何负例。

**R52-17（P3）`MailWorkspacePage` 的读信响应无请求代号/取消：慢响应可覆盖当前选择**

- 位置：`src/MailWorkspacePage.tsx:325-347` 的 `openMessage` await 后无条件 `setBody(res.body)`/`setSelectedMessage(msg)`（msg 在开头已 set）；无 request id/AbortController。快速点 A→B 时 A 的响应晚到会把 A 正文盖在 B 的标题下（376 行的 busy 只显示 loading 不防）。与 R52-03 的切换账号叠加尤重。建议用递增 token 只采纳最新一次响应，切账号/切邮件时 invalidate。

**R52-18（P3）`MailWorkspacePage` 的 `viewMode` 在切邮件后不复位（沿用上一封的 HTML 模式）**

- 位置：`src/MailWorkspacePage.tsx:210-211` 的 `viewMode` 只在 339-341 首次 `!text && sanitizedHtml` 才被置 html；`openMessage` 325-347 不 `setViewMode('plain')`。若上一封看过 HTML，切到下一封默认仍 html（虽仍是净化后），与「默认纯文本视图优先」的文案/预期不一致；建议 openMessage 时重置 plain。

### 观察

- 白名单净化器是手写字节 parser（`sanitize.rs:282-651`），本轮只做静态走读并复核了两个单元测试，未做 fuzz。边界仍建议 06 用 corpus：嵌套 drop tag 的不同闭合（`drop_stack.rsplit` 的 `truncate(pos)` 可能在 `</object>` 内嵌 `<script>` 场景提前清空整个栈）、重复属性、`<a/href>` 这类无空格属性、numeric entity 无分号、截断点在 tag 中间。未发现可直接利用的绕过，但手写 parser 的 reparse 差异不能用一两个用例担保（见 `sanitize.rs:657-714` 只有 2 个测试）。
- `sanitize.rs` 只对 `img` 的 src 做 scheme 判断并对 href 要求 no username/password；`mailto:` 允许任意地址（可带 `?subject=`），点击本身要过 R52-06 的确认。`blocked_remote_images` 在 allow=true 时对 http（仍 Block）不计提示（`evaluate_image_src` 270-277）——用户点「加载」后 banner 消失（742-754 的 `!body.remoteImagesAllowed` 条件），被拦的 http 图无剩余提示，P3 文案问题。
- `mail_workspace::apply_remote_with_store Action::ApplyMessageAction` 把 `caps == MailCapabilities::default()` 当作未探测（311-314），「已探测且全假」每次重探；无功能/安全影响。
- `mail_accounts::BridgeConfig` 的 hex 校验接受大小写与首尾空白，`parse_pin` 用 to_digit 大小写都可；一致性可以。`validate_webmail_url` 允许 `https://localhost` / IP 字面量，on_navigation exact origin 比较后仍只同源，不算漏洞。
- `mail_workspace.rs:112-122` `clean_folder` 只是 trim/控制字符检查；作为 IMAP 命令参数在 `imap.rs` 的 `encode` 里只转义 `\` 和 `"`，未发现注入（此前 1.51 已审）。
- 未复跑任何测试；第 6 节 01–04 的记录（Rust 76→83、Vitest 51→54 等）仅转述。

## 通过项（静态）

- **凭据存储**：`CredentialKey::target` 仅 `SocialDeck/mail/v1/{workspace}/{account}/{imap|smtp|refresh|access|bearer|app}`（`mail_credentials.rs:28-45`）；无枚举/fallback；`SecretBytes` 的 Debug 输出 `SecretBytes([redacted])`（69-73）；`CredentialBlob` 读后 `blob.zeroize()`（133-136）；无一处生产 `println!`/日志包含凭据。
- **不落盘**：`mail_messages` 列只有 subject/sender/flags/state（001.sql:42-52，004 未加正文列）；`MailBody` 自定义 Debug 省略 text/sanitized_html（`mail.rs:281-291`），仅经 `mail_workspace::Response` 内存返回；全仓无 `MailBody` 写入 SQLite 路径。
- **TLS**：`wire::config`（13-22）只用 `webpki_roots`，`ServerName::try_from(host)` 带主机名校验；`Wire::upgrade`（212-232）在握手未完成前不发送凭据、验证失败映射 `CertificateMismatch`；`Client::new` 只允许 `MailConnection::Standard`，没有跳过验证开关；STARTTLS 由 `imap.rs` 在认证前 `secure()`。未发现明文降级。
- **WebView2 隔离**：`tauri.conf.json:11` 的 `local-shell` capability 仅 `"webviews":["shell"]`；`lib.rs:170-176` 每个命令都 `authorize()`（label==shell 且 URL 为 local）；`manager.rs:595-609` 内嵌 webview 的 on_navigation 限制 `target.origin()==allowed_origin` 且无 userinfo；`manager.rs:589-590` 用 `webmail_profile`→`storage::verified_dir` 逐段 `identify`/hold 句柄（`storage.rs:176-205`）并在 623 `native::verified` 复核 UserDataFolder 身份；`on_new_window` 均 Deny；name 前缀 mail-web- 不带 capability。
- **四站恢复**：`manager/panes.rs:97-200 place` 在 `Panel::Mail` 下只 hide 四站 view（不 close/不改 deck），回 Rail 时按原 `deck` 的 split/ratio/focus 重新 bounds；`show_mail`（225-232）不 `remember`/不改 deck、`CloseMail`/`WebmailShortcut` 走 `select` 还原；`smoke/ui06.rs` 覆盖 55% 双栏、focus 右、JS 状态保持、窄 960x640、workspace 切换销毁旧 webmail。未发现状态丢失路径。
- **迁移**：004 全在 `BEGIN IMMEDIATE` 内、`v4_guard` 复核 application_id=0x53444d31/user_version=3/foreign_keys=1（004.sql:3-9）；只 ADD COLUMN（可空或带默认），保留旧 `imap_auth` 列（新 AccessToken 写入 legacy 'oauth'+auth_mode='accessToken'，index.rs:46-55）；`mail_storage.rs:23-32` 的 (3,7)→V4、版本>4 为 NewerVersion；`tests/mail_migration.py:95-118` 覆盖 001→2→3→4 与错误回滚、quick_check。表无秘密/正文（新列均为端点/客户端id/scope 等公开配置）。
- **无自动发信**：`mail_client::smtp::send_test` 在生产无调用（grep 只 tests），`check_submission` 只做 EHLO/AUTH/QUIT；`mail_accounts::TestConnection` 注释与代码不调用 `send_test`（948-956）；没有发送 IPC。**话术**：`MailWorkspacePage.tsx:434-442` 仅 `bridge.copyText(text)`（Rust `snippets::copy_text:204-220` 只写不读剪贴板），无 DOM 读取。**删除**：UI 717-740 确认框 + `runAction(...'deleteMessages', true)`；Rust `mail.rs:209-215 requires_confirmation` 在 `mail_workspace.rs:283-285` 再验。

## 未覆盖 / 需人工实测

- 上述静态结论不代表真实 Windows Credential Manager 的读写/失败语义（`WindowsCredentialStore` 只在单测用 MemoryStore 替身）；真实凭据库的权限拒绝、CredWrite 写入失败、`zeroize` 后行为需 06 用测试替身加失败注入。
- 真实密码 / OAuth 服务端：Gmail/Outlook 的 PKCE、state、redirect_uri 校验、token 刷新与 XOAUTH2；QQ/网易授权码、STARTTLS 升级、证书主机名/链错误；均未联网。
- 内嵌 WebView2 的实际隔离（消息通道、下载、权限、cookie 共享）只在 `smoke/ui06` 有 window 级验证，未在此轮复跑；真实邮件页面的 iframe/表单/cookie 行为未覆盖。
- 150% DPI/960×640/真实窗口焦点恢复、四站登录态、通知中心点击后的真实跳转、提示音不回退均未人工验收；01–04 记录的数字未复跑。
- 测试覆盖缺口：`sanitize.rs` 只有 2 个用例（657-714）、`mail_credentials.rs` 的原子替换无失败用例（225-245）、`mail_accounts.rs` OAuth 只有单测无 IPC 集成（1204-1320）、`MailWorkspace.test.tsx:54-97` 未覆盖账号切换/能力位/外链。

## 其他观察

- 第 01 轮记录的「OAuth PKCE 一次性 127.0.0.1 回环监听、HTTPS Token 交换/刷新接口、本地桥接回环与证书指纹校验」字面属实但都只是单元函数，不能当作「验收已覆盖」；06 应把这 2 个 P0 当作新增实施项，不要只打勾。
- 本轮未改任何源码、配置、测试或用户数据；本报告新增后，仓库只多此文件与计划文档第 6/7 节的文字。

## 06 复核处理（2026-12-21）

06 轮逐项复核并关闭 05 的 18 项。复核与自动验证结果见 [ACCEPTANCE-v1.52.md](./ACCEPTANCE-v1.52.md) 与 [SUPPORT-MATRIX-v1.52.md](./SUPPORT-MATRIX-v1.52.md)。

| 05 项 | 06 复核处理 |
| --- | --- |
| R52-01 | 新增 `Action::OAuthStart` / `OAuthReauthorize` 与 manager 后台分派、`run_oauth_flow`（`start_loopback`→系统浏览器→`wait_for_callback`→换码→凭据库），`MailAccountsPage` 启用 oauth 选项并收集自有端点/Client ID/scope；`OAuthStart` 成功后注册账号、失败清理凭据。 |
| R52-02 | `MailAccount.oauth/bridge` + 004 列读写；`Client::new` 仅当显式回环 bridge 匹配时用 `bridge_tls_config`（pin 为回环信任锚），其余 WebPKI；`AccessToken` 选项、bridge 勾选/指纹输入、`OAuthStart` 均达 UI；`Index::set_login` 落库。 |
| R52-03 | `selectedAccountId` 变化清空 `selectedMessage/body/viewMode/confirmAction/credSecret`；`openMessage`/`runAction` 校验 `msg.scope.accountId === selectedAccount.scope.accountId`；新增 UI 回归。 |
| R52-04 | `credential_kinds_for(auth)` 推导允许凭据种类；`UpdateCredentials` 不匹配即拒；`ProbeSecret::new(secret, kinds)` 仅应答预期 kind；新增单测。 |
| R52-05 | `replace_atomically` 回滚逐项 readback 校验、失败返 `CredentialStore`；新增两次失败注入测试（中间写失败回滚、回滚再失败可识别）。 |
| R52-06 | 新增 `open_external_link` 命令（`external_link_url` 仅 https、无 userinfo、域名含点）、`Event::ExternalLink`→`transfers::external` 确认框；`MailWorkspacePage` HTML 容器 click/auxclick 委派；新增权限、capability 与 UI 单测。 |
| R52-07 | `mail_workspace::Response.capabilities` 由 `capabilities_map`/`probe_writable` 填充；前端按 `capabilities` 门控已读/星标/移动/归档/删除；新增目标文件夹选择、归档/移动二次确认与 UI/单测。 |
| R52-08 | `Index::set_login` 落库；`UpdateCredentials` 成功写 login_name；邮箱工作台增加可选登录名输入。 |
| R52-09 | 通知事件新增「打开邮件」按钮，传 `accountId + remoteId` 给 `onOpenMail`；App 存 `targetMailRemoteId` 传 `initialRemoteId`，工作台按 folder 加载并选中该 remote id；新增测试。 |
| R52-10 | `oauth::exchange_code` 加 `redirect_uri` 表单字段（`OauthConsumed.redirect_uri` 传入），测试断言。 |
| R52-11 | `PendingOauth` 加 `account_id`，`start/start_loopback/consume/wait_for_callback` 全链绑定 account id，新增跨账号 state 拒绝断言。 |
| R52-12 | 账号切换/折叠凭据面板统一清 `credSecret`、`credLogin`、`showCreds`，账号切换另清阅读状态。 |
| R52-13 | `apply_local_action` 失败时按旧 cursor `invalidate` 强制重同步，不让本地旧列表冒充已成功。 |
| R52-14 | 去 `OAuthTokenSet` 的 `Debug` 派生；`encoded` 表单与响应体 `Zeroizing<String>`。 |
| R52-15 | 删除 `wire.rs` 的 49 常量死 `sha256` 副本。 |
| R52-16 | `wait_for_callback` 对畸形请求继续轮询、设 2s 读超时、deadline/now 重算、限 64 次；实回环测试先发 POST 垃圾再发合法回调。 |
| R52-17 | `MailWorkspacePage.openMessage` 加 `bodyRev` token，晚到响应丢弃；切账号/切信/删除后失效。 |
| R52-18 | `openMessage` 起始 `setViewMode('plain')`；切账号也复位。 |

**复核补充（06 轮回归新发现）**：1.52 左侧新增的「邮箱」按钮使 `smoke/perf.rs` 原 `querySelectorAll('button.site-button')` 由 4 个变 5 个，性能脚本在 `buttons.length !== 4` 处必失败；已改为 `button.site-button:not(.mail)`，并调整 `smoke.rs` 的 `SOCIALDECK_PERF` 优先分支使本地 loopback fixture 可做离线 perf。直接外网 `pnpm run test:perf` 在本机两次因外网 TLS 不可用（四站全 Failed）失败，不记通过；本地 loopback fixture 的等价 perf 通过（详见 ACCEPTANCE-v1.52）。
