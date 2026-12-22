# SocialDeck 1.51 第 07 轮独立只读审查

- 日期：2026-12-21
- 仓库：`C:\Users\Admin\Documents\SocialDeck`，分支 `feature/v1.51-mail`，HEAD `3efcf00`，工作树含 01–06 未提交改动
- 方法：只读静态审查。未修改业务代码、测试代码、配置或 Git 状态；未运行构建、测试或打包（避免写入 `target`、`node_modules` 等）；未读取真实凭据、账号或邮件。测试数字引用 06 记录，不代表本轮复跑。

## 总体结论

**可进入第 08 轮修复与联调；当前不可发布，也不可进入人工验收。**

- 凭据与 TLS 主链的静态设计通过：密码/令牌不进入 `settings.json`、SQLite 或错误字符串；Windows Credential Manager 目标只含 workspace/account 与用途；受控字节用 `zeroize` 清理；IMAP/SMTP 仅隐式 TLS 或强制 STARTTLS，升级失败立即中止，rustls 使用 WebPKI 根并校验主机名。
- 但第 05–06 轮的核心界面/模块大多只存在于组件和单元测试中，真实应用不可达；通知中心没有事件读取或状态变更 IPC，提示音没有导入/持久化/播放，网页邮箱 URL 不落库且 WebView 未创建，OAuth 流程未实现，邮箱写能力位永远为 false。这些是发布阻断项（P0）。
- 严重度：**P0 阻断** = 阻止第 08 轮完成验收或发布；**P1 高危** = 安全/数据高风险，接入后会造成误操作；**P2 中等** = 恢复、一致性、边界缺陷；**P3 低危** = 轻微不一致或死代码；**观察** = 未验证或需产品确认。

## 逐项结论（11 项）

| # | 审查项 | 结论 | 摘要 |
| --- | --- | --- | --- |
| 1 | 凭据泄露 | 通过（静态）；实机未覆盖 | 凭据只走 `CredentialStore`；密码或令牌不进入 SQLite、日志、错误串；目标名只含 workspace/account/用途；`SecretBytes`/SASL 缓冲使用 `zeroize`。Windows 凭据库实库和发布包未验。 |
| 2 | TLS 降级与证书校验 | 通过（静态）；真实服务商未覆盖 | 仅 `Implicit`/`StartTls`；STARTTLS 失败即中止，升级前不认证；升级后重取能力；rustls WebPKI + 主机名校验，无跳过校验开关；未发现明文认证路径。 |
| 3 | OAuth 回调 | 缺陷（未接通） | 校验函数严格限制回环、重复参数和错误参数，但没有调用方、无一次性 state 存储/消费、无 PKCE/浏览器/换 token；UI OAuth 选项禁用。 |
| 4 | IMAP UID 复用与同步一致性 | 通过（核心）；有风险（恢复死路） | 复合键含 workspace+account+folder+UIDVALIDITY+UID；UIDVALIDITY 变化报 `SyncConflict`；缺失 FETCH 不推进游标；commit 用 IMMEDIATE 事务且失败回滚。但 `Index::invalidate` 仅测试调用，冲突后无法恢复。 |
| 5 | 重复通知与通知边界 | 通过（后端静态）；有风险 | `dedupe_key` 5 分钟窗口 + 邮件远程键永久去重；历史/已读过滤、6 次重连上限、来源静音、跨午夜免打扰、Toast 固定文案均有实现。免打扰期间事件被永久写 `muted`，不补发；通知中心未接通。 |
| 6 | 跨空间串号 | 通过（后端静态）；有风险（前端） | 账号、游标、事件、设置、凭据键均带 workspace；Hub 按空间重建，worker 有 generation，异步结果按 epoch 丢弃，IPC 校验 `authorize` 与 `mail_allowed`。通知中心选择集不随筛选/空间清理。 |
| 7 | 批量操作误操作 | 缺陷 | 单条删除/移动/归档无确认；批量移动/删除不按邮箱来源与能力位过滤；选择集跨筛选残留；批量静音是 toggle，且仅作用于可见选中项。 |
| 8 | WebView 权限与隔离 | 通过（通知权限静态）；未覆盖（网页邮箱） | 通知权限先 `DENY`，仅允许已授权且 origin 匹配的站点，`SetSavesInProfile(false)`，只读 Tag/Timestamp/IsSilent，不读 DOM/正文；网页 URL 仅 HTTPS 且拒绝内嵌凭据。网页 WebView 实际未创建。 |
| 9 | 路径穿越与重解析点 | 有风险 | 生产 SQLite/旁文件有打开前叶子检查，但无句柄/TOCTOU 防护；`webmail_profile_path` 只查最终叶子；`import_audio` 完全不查重解析点；未查硬链接。 |
| 10 | 音频文件处理 | 缺陷 | 后端有扩展名/5 MiB/RIFF-WAVE/ID3-MPEG 魔数校验，但 `import_audio` 未接线；前端只校验文件名/大小、不读字节、不复制、不持久化、无实际试听/播放；导入目录无重解析点检查。 |
| 11 | 其他实际缺陷 | 缺陷 | 见 P0–P3 发现：未接线、字段/能力位缺失、文档过期、死代码、缺失筛选/时间显示等。 |

## 发现（按严重程度）

### P0 阻断

**R07-01（P0）通知中心未挂载，后端也没有通知事件读取/管理 IPC**

- 位置：`src/App.tsx:710-737`（只渲染 SettingsPage 等，未引入 NotificationCenterPage）；`src/SettingsPage.tsx:205-206`（只渲染 NotificationSettings）；`src/NotificationCenterPage.tsx` 仅被 `src/NotificationCenter.test.tsx:4` 引用；`src-tauri/src/notifications.rs:100-107` 的 `Action` 只有 `Status/Save/Test/Reconnect`；`src-tauri/src/lib.rs:351-365` 无事件列表、事件状态变更或邮件写操作命令；`src/bridge.ts:6-22` 无对应 bridge 方法。
- 风险/触发：启动应用 → 设置页只能看到通知设置和标准邮箱，没有通知中心入口。`notification_events` 的读取、已读/未读、静音、关闭、星标/移动/归档/删除均无 IPC；05/06 的批量界面和测试中的回调都不会在真实应用发生。
- 建议：08 增加 `notification_list`、`notification_event_action`、`mail_message_action` 等命令、capability 与 bridge 类型，挂载到设置/主导航；每个操作在 Rust 复验 active workspace、epoch、capability 和确认；补接线后的集成测试。

**R07-02（P0）提示音设置未挂载，`sound.rs` 未接线，导入/持久化/播放均未发生**

- 位置：`src/SoundSettings.tsx` 只被 `SoundSettings.test.tsx:3` 引用；`src-tauri/src/notifications/sound.rs` 只在自身模块和测试中被引用，`lib.rs` 没有 sound 命令；`SoundSettings.tsx:208-217` 只调用 `validateAudioFileName(file.name, file.size)` 后把文件名放进本地 state；`154-158` 是组件本地 state；`194-206` 的 `onPreview?.()` 只是可选回调；`src-tauri/src/notifications/toast.rs:6-31` 只输出固定文案和 `silent`，不消费 `SoundRule` 或音频文件。
- 风险/触发：应用内没有提示音设置入口；即使直接挂载，`handleImport` 不读取 `File` 字节、不调用 Rust 的 `validate_audio_bytes`/`import_audio`，不复制到应用数据目录、不持久化，重启丢失；试听没有真实播放，音量/静音规则不进入 Toast。
- 建议：接入 get/save/import/preview 命令；后端持久化 `SoundSettings`、校验字节和路径、写文件；按优先级应用到 Toast/播放；补重启恢复、静音不试听、非法音频拒绝的集成测试。

**R07-03（P0）通用网页邮箱未实现：URL 未持久化、profile path 未使用、入口被隐藏**

- 位置：`src-tauri/src/mail_accounts.rs:400-419` 的 `AddWeb` 只 `validate_webmail_url` 后 `register_web(&account)`，`webmail_url` 被丢弃；`src-tauri/migrations/mail/001.sql:12-32` 的 `mail_accounts` 无 URL 列；`mail_accounts.rs:135-146` 的 `webmail_profile_path` 无调用；`src/NotificationSettings.tsx:149` 给 `MailAccountsPage` 固定 `standardOnly`，而 `MailAccountsPage.tsx:401-418` 仅在 `!standardOnly` 显示网页 tab；`lib.rs`/`manager.rs` 无创建 webmail WebView 的代码。
- 风险/触发：应用内无法添加网页邮箱（网页 tab 不显示）；即使通过 IPC 调用 `addWeb`，也只留下 `connection: web` 元数据，重启后 URL 丢失，永远不打开网页。1.51 的“通用网页邮箱”不可用。
- 建议：保存规范化后的 HTTPS URL；用 `webmail_profile_path` 按 workspace/account UUID 创建独立 WebView2 profile；限制导航到该 origin 并拒绝本地 IPC；补入口和集成测试。

**R07-04（P0）OAuth 回调校验是孤岛，无完整流程与一次性 state**

- 位置：`src-tauri/src/mail_accounts.rs:166-205` 的 `validate_oauth_callback` 只有定义和单测引用（`mail_accounts.rs:491-508`）；无 state 生成/保存/消费、PKCE、系统浏览器、回调监听、token 交换；`AccessTokens` 只有 `mail_client.rs:35-41` 的 trait 和测试中的 `Synthetic`，生产无实现；`mail_accounts.rs:370` 的 `AddStandard` 遇 OAuth 直接返回 `Unsupported`；`MailAccountsPage.tsx:491` 的 OAuth 选项 disabled。
- 风险/触发：OAuth 登录完全不可用。若 08 只把现有函数接到 IPC：它不记录已消费 state，也不绑定发起时的 redirect URI（任意回环端口/路径都能过 state 比较），同一回调可被重放。
- 建议：实现完整授权流程或明确保持禁用。实现时生成高熵一次性 state，与 workspace/account、redirect URI（含端口/路径）、PKCE verifier、过期时间绑定，首次回调即消费并拒绝重放；只监听回环 IP；错误参数只映射固定错误码；补重放、错 state、重复参数、端口不符测试。

**R07-05（P0）邮箱写能力与写操作未实现，能力位不持久化**

- 位置：`src-tauri/src/mail_client/imap.rs:185-192` 探测只设置 `read/incremental_sync/idle`，写位全部走 `Default::default()`（false）；`src-tauri/src/mail.rs:269-271` 的 `MailConnector` 无标记/星标/移动/归档/删除方法；`mail_accounts.rs`/`lib.rs` 无对应 IPC；`mail_accounts` 表无 capabilities 列，`TestResult.capabilities` 仅一次返回；`MailAccount::capabilities`（`mail.rs:129-140`）和 `NotificationEvent::remote_actions`（`mail.rs:233-247`）只有测试调用；`src/mail.ts:122-130` 的 `canManageMail` 只是界面提示。
- 风险/触发：真实账号下写能力位永远为 false，单条星标/移动/归档/删除按钮永不显示（按能力位隐藏本身正确）；但 `NotificationCenterPage` 的批量移动/删除按钮不查能力位，仍会显示（见 R07-07）。1.51 验收表中的邮箱移动/归档/删除没有实现。
- 建议：08 要么实现服务器写操作（权限探测、Rust 复验、确认、失败处理、能力位持久化/刷新），要么在界面隐藏所有写操作并明确不交付；不要保留误导性提示或批量按钮。

### P1 高危

**R07-06（P1）单条删除/移动/归档无确认，移动没有目标文件夹**

- 位置：`src/NotificationCenterPage.tsx:428-447`（`onMailAction?.(event.id, ...)` 直接调用）；对比批量有 `pendingBatchMail` 弹窗 `369-379`；`164` 的回调类型没有 target folder 参数。
- 风险/触发：接入真实后端后，具备 `deleteMessages`/`moveMessages` 能力的单条邮件点击“删除”/“移动”立即触发回调，无二次确认；移动也无法指定目的地。违反“删除或批量移动需要确认”。
- 建议：单条删除/移动与批量共用确认状态；移动增加目标文件夹选择（来自服务器文件夹列表）；确认后再调用，Rust 再验 scope/capability；失败要显示且不静默清空。

**R07-07（P1）批量移动/删除不按邮箱来源与能力位过滤，社交/应用事件也进入确认与执行**

- 位置：`src/NotificationCenterPage.tsx:352-366`（两个按钮只 `disabled={selectedIds.length === 0}`）；`253-257` 的 `confirmBatchMail` 对 `pendingBatchMail.ids` 全部调用 `onMailAction`；`369-372` 文案用 `ids.length`；单条 gating `392-395` 未用于批量。
- 风险/触发：选择一条社交通知或应用状态 → 批量删除/移动按钮可点 → 确认 → `onMailAction(eventId, 'deleteMessages')` 被调用；混合选择时非邮箱也被计数，若父层按事件 id 处理可能误删或报错。
- 建议：先算 `eligibleIds = selectedIds.filter(id => event 为 mail 且 canManageMail(...) 为 true)`；无 eligible 则禁用/隐藏批量按钮；确认文案只计 eligible；只对 eligible 回调；Rust 对每个 id 再验 origin、scope、capability、confirmation，并拒绝非邮件 id。

**R07-08（P1）选择集跨筛选/跨空间残留；批量已读/关闭作用于隐藏项，批量静音仅作用于可见项且是 toggle**

- 位置：`src/NotificationCenterPage.tsx:193` 的 `selectedIds`；`203-217` 的 `filtered`；`222-230` 全选/单选；`232-234` 的 `runBatchRead` 遍历 `selectedIds`；`236-246` 的 `runBatchMute` 遍历 `filtered` 并调用 `onToggleMute`；`248-250` 的 `runBatchDismiss` 遍历 `selectedIds`；`352-365` 批量移动/删除取 `[...selectedIds]`。
- 风险/触发：选中一封邮件 → 切到“仅未读”或“来源=社交”把该邮件隐藏 → 点批量删除 → 弹窗仍包含隐藏邮件（`ids` 未与 `filtered` 取交集），确认后误操作；切空间若组件未重建，旧 workspace id 仍可被批量已读/关闭。批量静音遍历 `filtered`，隐藏选中项不会被静音；对已静音来源调用 `onToggleMute` 会取消静音，而不是“批量静音”。
- 建议：在 `filtered`/`workspaceId`/`events` 变化时清理或与当前 filtered 求交；所有批量动作使用同一 eligible 集合；把 `onToggleMute` 拆成 `setSourceMuted(source, true/false)`，批量静音只对未静音来源 set true；组件以 workspaceId 作 key 或在 effect 中清空选择；补跨筛选/跨空间测试。

### P2 中等

**R07-09（P2）UIDVALIDITY 冲突后无恢复路径（`invalidate` 只存在于测试）**

- 位置：`src-tauri/src/mail_client/worker.rs:61-64` 非可重试错误直接返回；`src-tauri/src/notifications.rs:398-401` 把 `SyncConflict` 标为 `Link::Conflict`；`src-tauri/src/mail_client/index.rs:338-366` 的 `Index::invalidate` 只有测试 `mail_client/tests.rs:406,572` 调用；`notifications.rs:268-271` 的 `Reconnect` 只是清空 worker 重建；冲突检查见 `index.rs:289-305`。
- 风险/触发：服务器 UIDVALIDITY 改变（邮箱重建/迁移）→ `Session::page` 或 `is_update` 返回 `SyncConflict` → worker 退出，Hub 显示 conflict；点“重新连接”仍用旧游标，再次冲突；没有 IPC/界面能调用 `invalidate`，账号永久停止同步，只能删除重建。
- 建议：增加经用户确认的冲突恢复动作（绑定 workspace/account/folder/旧 uidvalidity），事务内 invalidate 后限制补拉；或确认冲突类型后自动恢复并记录；测试 UIDVALIDITY 变化、旧事件清理、重新拉取与重复通知抑制。
- 说明：核心的“UIDVALIDITY 变化停止并报 `sync_conflict`”通过，缺的是恢复路径。

**R07-10（P2）重解析点/路径核验不完整**

- 位置：`src-tauri/src/mail_accounts.rs:116-131` 的 `open_production_index` 只在打开前用 `symlink_metadata` 查 root/mail/index 及 `-wal/-shm/-journal` 叶子；`Connection::open` 后不再核验，未持有目录句柄；`mail_accounts.rs:135-146` 的 `webmail_profile_path` 只查最终路径，不查 root/mail/web 父级；`src-tauri/src/notifications/sound.rs:136-151` 的 `import_audio` 仅检查 `root.is_absolute()`，完全不查 reparse，`fs::create_dir_all`/`fs::write` 可跟随 junction/symlink；未检测硬链接。
- 风险/触发：同机攻击者在 `mail`、`mail/web/<ws>`、`sounds` 或 SQLite 旁文件位置预置 junction/symlink（或在 check 与 open 之间替换）→ 读写落到预期目录外。`..`/绝对路径/非法字符方面：`AccountScope`/`MailAccountId` 已限定 UUID，`file_name` 有检查，root 要求绝对路径；但这些叶子核验不覆盖整条链。
- 建议：沿用 `storage::profile` 的句柄 + `Identity` 方式，对 root 到叶子逐级做 reparse 检查并持有句柄防替换；打开 SQLite 后复核；旁文件与 `sounds` 同样处理；用 `create_new` 写音频；拒绝硬链接或验证同卷身份；补 junction/TOCTOU 负向测试。

**R07-11（P2）通知中心缺少计划要求的筛选与时间显示**

- 位置：`src/NotificationCenterPage.tsx:190-192` 只有 `sourceFilter/accountFilter/unreadOnly`；渲染 `398-412` 没有 `occurredAtMs`，也没有消息类型、静音或时间筛选。
- 风险/触发：计划 3.2 要求按来源、空间、账号、消息类型、未读、静音和时间筛选并显示时间；当前无法按类型/静音/时间筛选，也不显示时间；空间只是隐式 current workspace。
- 建议：补齐 type、muted、time（今天/7 天/自定义）筛选与时间显示，并补对应 UI 测试与空状态。

**R07-12（P2）静音/免打扰 `suppressed` 直接写成永久 `muted`，退出后不补发**

- 位置：`src-tauri/src/notifications/queue.rs:76-80`（`insert` 中 `prefs.suppressed` → state `muted`）；`queue.rs:130-139`（`mail_page` 中 historic/suppressed → muted）；`queue.rs:204-221`（`dispatch` 中 suppressed → `Delivery::Muted` 并写 state）；判定见 `notifications.rs:80-98`。
- 风险/触发：邮件在免打扰时段到达，或用户关闭 Windows 通知后打开 mail_sync：事件被标 `muted`，免打扰结束/重新启用后 `dispatch` 只选 `state='pending'`，不会补发；若通知中心未接通（R07-01），用户完全看不到。
- 建议：把“当前被抑制”和“永久静音/关闭”分开：前者保持 pending，按 quiet 结束/启用时间重试；或至少在通知中心保留可见记录并说明未弹 Toast。请产品确认“关闭通知”是否等同丢弃。

### P3 低危

**R07-13（P3）`mail_sync=false` 时 `mail_messages` 留下永久 `notification_state='pending'`**

- 位置：`src-tauri/src/notifications/queue.rs:95-102` 在 `!prefs.mail_sync` 时直接返回；`src-tauri/src/mail_client/index.rs:326-329` 插入 mail_messages 时默认 `pending`；`notifications.rs:238-252` 再次启用时 `since=now`。
- 风险/触发：关闭“同步当前空间 IMAP 邮件头”但仍有邮件写入时，已写入的邮件行状态一直为 pending；之后启用 mail_sync 也不会为这些旧行补事件（since=now，游标已前进）。当前无读取接口，暂不泄露，但状态不一致。
- 建议：同步关闭时不写 mail_messages，或统一设为 muted/skipped；启用时校正遗留 pending；补测试。

**R07-14（P3）音频魔数校验偏宽**

- 位置：`src-tauri/src/notifications/sound.rs:114-130`：WAV 只看前 12 字节 RIFF/WAVE；MP3 只要 `0xFF` 且次字节高 3 位为 111（连 layer=00 的保留帧头也会通过）或前 3 字节 ID3 即通过；不校验块长度或帧同步完整性。若 08 只接前端，这个后端校验根本不会执行（见 R07-02）。
- 建议：增加长度/结构下限或明确标注为“魔数启发式”；真正播放前由系统解码器拒绝无效文件。

**R07-15（P3）文档与实现漂移、死代码**

- `docs/MAIL-v1.51.md:3` 仍称“当前桌面程序不会自动打开邮箱库、查询凭据或启动协议客户端”；实际 `manager.rs:221` 每次 `Manager::new` 都构造 `Hub`，`notifications.rs:174-188` 在 `mail/index.sqlite3` 存在时打开生产库，且已保存 `mail_sync=true` 时会启动监控线程。`docs/MAIL-v1.51.md:11` 的冲突后 `invalidate` 恢复也未接线（R07-09）。
- 只被测试或模块内部引用、生产未用的代码：`Index::register`、`TestSend`/`send_test`、`AccessTokens`（无实现）、`MailAccount::capabilities`、`NotificationEvent::remote_actions`、`validate_oauth_callback`、`webmail_profile_path`、`import_audio`、Rust `SoundSettings` 等。`src/mail.ts:122` 注释称 Rust 会复验 mutation，但 Rust 没有 mutation command。
- 建议：08 删除或接线并在文档标注；同步更新 `MAIL-v1.51.md` 的启动/恢复描述。

**R07-16（P3）静音徽标与按钮文案不一致**

- 位置：`src/NotificationCenterPage.tsx:387` 的 `muted = mutedSources.includes(src) || event.state === 'muted'`；`417-418` 的按钮文案只看 `mutedSources.includes(src)`。
- 风险/触发：事件因历史邮件/免打扰 `state==='muted'` 但来源未静音时，徽标显示“声音已静音”，按钮仍显示“静音来源”。
- 建议：统一用 `muted` 或分别显示“事件已静音”和“来源静音”。

## 未覆盖 / 需人工实测项

- Windows Credential Manager 实库读写、权限拒绝、删除重试与 `zeroize` 行为（当前只验证内存替身）。
- 真实 DNS SRV、真实 IMAP/SMTP 服务商（Gmail、Outlook/Microsoft 365、QQ/网易/Yahoo、自建、Proton Bridge）的 TLS 1.2/1.3、STARTTLS 升级、证书主机名/链错误、认证、IDLE 长连、断网恢复、轮询退避、UIDVALIDITY 变化。
- OAuth 浏览器流程、PKCE、state 重放、回调端口/路径绑定（目前未实现）。
- Windows Toast 实际显示、系统通知开关/聚焦助手/免打扰、AUMID 注册、点击行为；WebView2 通知权限请求/撤销/重载/非目标源、`SetSavesInProfile` 实际行为；其他权限类型仍走 WebView2 默认提示。
- 网页邮箱 WebView2 隔离、profile 目录、重启保持（目前未创建）。
- 音频导入/复制/重启恢复/试听静音/音量（目前未接线）。
- 安装包/便携版是否排除运行数据、升级/回滚、真实旧 v1 库迁移、150% 缩放、8 小时稳定性。
- 1.5 的既有待人工验收项仍未完成；本轮未复跑测试，上轮记录的 66/66 Rust、48/48 UI、迁移 4/4 只覆盖单元/组件，不覆盖上述接线缺口。

## 其他观察

- 未发现 P0 级凭据泄露或 TLS 降级问题。`SecretBytes` 使用 `Zeroizing<Vec<u8>>`，Windows 读取时复制后清零原 blob；SASL 明文/Base64 缓冲也使用 `Zeroizing`。前端密码保存在 React state，保存成功/自动检测/切 tab 会清空，测试后保留到保存或卸载；JS 字符串无法 `zeroize`，未写入本地存储或日志。
- `validate_oauth_callback` 接受任意回环端口/路径；接入时需与发起时的 redirect URI 绑定（见 R07-04）。
- `queue::dispatch` 的投递语义：最多重试 3 次（5/30/120 秒），15 分钟未投递即 muted，`Blocked` 立即 muted；请确认产品预期。
- `mail_page` 的 `since` 用本机时钟，`received_at_ms` 来自服务器 INTERNALDATE；时钟偏差可能把新邮件判成历史或把旧邮件判成新。
- `Monitor::cycle` 每轮最多 4 页（约 200 封），仍有积压时等待 90 秒轮询间隔再继续；积压大时补拉较慢，请确认是否符合预期。
- 每次 `mail_accounts_action`（含 `List`）及异步 `TestConnection` 线程都会打开新连接，Hub 的 `Status` 只在尚未打开时连接；`busy_timeout` 为 750 ms，并发下可能短暂 `operation_failed`。
- `MailAccountsPage` 的 test/save/delete 异步结果未按 workspace 代次自行丢弃，依赖父组件 key 重新挂载和 manager 的 epoch；若以后从其他入口挂载需补代次保护。
- `web::install` 只接管通知权限；相机/麦克风/剪贴板等其他权限仍为 WebView2 默认行为（与 1.5 一致，不属本轮通知权限要求）。

## 第 08 轮修复与验证摘要（2026-12-21）

| 编号 | 级别 | 修复摘要 | 验证方式 |
| --- | --- | --- | --- |
| R07-01 | P0 | 在 `App.tsx` 侧栏挂载「通知」入口与 `NotificationCenterOverlay`；在 `notifications.rs` 与 `queue.rs` 补全 `ListEvents` / `SetEventsRead` / `SetSourceMuted` / `DismissEvents` / `MailAction` / `ResolveConflict` 全套 IPC | `App.test.tsx`、`NotificationCenter.test.tsx`、Rust `notifications::tests` |
| R07-02 | P0 | 在 `SettingsPage.tsx` 挂载可折叠 `SoundSettings`，连接 `bridge.notifications` 实现加载、SQLite v3 持久化、读取真实 `File` 字节转 Base64 调用 Rust `import_audio`、以及尊重静音与音量的安全试听和 Toast 静音控制 | `SoundSettings.test.tsx`、Rust `notifications::sound::tests` |
| R07-03 | P0 | `003.sql` 增加 `mail_accounts.webmail_url`；`AddWeb` 持久化规范化 HTTPS URL；新增 `Action::OpenWebmail` 在 `manager.rs` 创建隔离 WebView2 窗口（独立 `webmail_profile` 目录、`native::verified` 校验、同源 HTTPS 限制、禁止本地 IPC、切空间/退出关闭）；`NotificationSettings` 开放网页邮箱 tab | `mail_accounts::tests::webmail_url_persists_and_junctions_are_rejected`、`App.test.tsx` |
| R07-04 | P0 | 在 `mail_accounts.rs` 实现有状态的 `OauthFlowGuard`（256-bit 随机一次性 state、内联 SHA-256 PKCE S256、严格绑定 workspace + 精确回环端口/路径 + TTL + 消费防重放）；UI 与支持矩阵明确标注官方 OAuth 客户端暂未启用，保留禁用状态 | `mail_accounts::tests::oauth_flow_guard_enforces_single_use_pkce_port_path_and_expiry` |
| R07-05 | P0 | 在 `imap.rs` 实现 `probe_writable` 与 `UIDVALIDITY` 校验的 `apply_action`（标星/已读/移动/归档/删除），并在 `mail_accounts.capabilities` 持久化探测结果；Rust `MailAction` 复验 active workspace、来源、能力位与 `confirmed` | `mail_client::tests::imap_write_actions_require_read_write_and_matching_uid_validity`、`notifications::tests` |
| R07-06 | P1 | `NotificationCenterPage.tsx` 单条删除/移动/归档统一走确认弹窗，移动弹窗支持自定义目标文件夹 | `NotificationCenter.test.tsx` |
| R07-07 | P1 | 批量移动/归档/删除先过滤出可见选中集合中 `origin==='mail'` 且 `canManageMail===true` 的 `eligibleIds`；无权限不展示/禁用；Rust 端对非邮件或未确认操作直接拒绝 | `NotificationCenter.test.tsx`、`notifications::tests` |
| R07-08 | P1 | 切空间清空选择集；批量操作仅基于 `visibleSelectedIds`；批量静音改为幂等 `setSourceMuted(src, true)` | `NotificationCenter.test.tsx` |
| R07-09 | P2 | 新增 `Action::ResolveConflict`，确认后停止 worker、调用 `Index::invalidate` 清理冲突游标并重建同步；通知中心与设置页均提供带确认按钮 | `NotificationCenter.test.tsx`、Rust 编译与单元测试 |
| R07-10 | P2 | `storage.rs` 新增 `verified_dir`（逐级持有目录句柄防 TOCTOU/junction）与 `check_regular_file`（句柄检查拒绝 reparse point 与硬链接），统一用于 `open_production_index`（含打开前后与旁文件）、`webmail_profile`、`import_audio`（`create_new`）及 `read_audio` | `storage::tests::verified_dir_and_regular_file_reject_junctions_and_hardlinks` |
| R07-11 | P2 | `NotificationCenterPage.tsx` 补齐类型、静音状态、时间范围（全部/今天/近 7 天）筛选器、工作空间标题与时间戳显示 | `NotificationCenter.test.tsx` |
| R07-12 | P2 | `queue.rs` 免打扰期间保持 `pending` 并将 `retry_at_ms` 推迟至免打扰结束，结束后自动补发 | `notifications::tests::quiet_hours_defer_without_permanently_muting_and_mail_action_rejects_non_mail_or_unconfirmed` |
| R07-13 | P3 | `queue.rs::mail_page` 在 `!prefs.mail_sync` 时把本批 `mail_messages` 状态置为 `muted`，消除遗留 `pending` | Rust `notifications::tests` |
| R07-14 | P3 | `sound.rs::validate_audio_bytes` 要求 WAV >= 44 字节含 `fmt ` 块，MP3 校验 ID3v2 synchsafe 头或有效非保留 MPEG 帧头 | `notifications::sound::tests` |
| R07-15 | P3 | 同步更新 `MAIL-v1.51.md`、`UPGRADE-ROLLBACK.md`，新增 `SUPPORT-MATRIX-v1.51.md`；原孤岛函数已接线或明确收口 | 文档核对 + `cargo clippy --all-targets -- -D warnings` |
| R07-16 | P3 | `NotificationCenterPage.tsx` 区分「声音已静音（来源静音）」与「免打扰/事件静音」徽标，与单条按钮文案一致 | `NotificationCenter.test.tsx` |
