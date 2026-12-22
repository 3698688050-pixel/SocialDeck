# SocialDeck 1.51 邮箱与通知架构 · 01–08

第 01–08 轮已完成领域契约、SQLite v1→v3 迁移、IMAP/SMTP 连接器（含经确认的远端写操作）、账号向导与隔离网页邮箱窗口、通知 broker、通知中心界面、三级提示音与音频导入校验。桌面启动时：仅当数据根已存在 `mail/index.sqlite3` 时，`Hub::new` 会打开并核验生产库；若当前空间已保存 `mailSync=true`，才按需启动该空间的标准邮箱监控线程；首次全新启动且未启用邮箱前不创建邮箱库、不访问凭据管理器、不发起协议连接。四站 WebView、工作空间索引和 1.5 行为保持不变。

## 02 连接器调用顺序

1. [discovery::discover](../src-tauri/src/mail_client/discovery.rs) 只接收规范化的 ASCII 域名，国际化域名先转为 ASCII。Windows DNS 查询 `_imaps`、`_imap`、`_submissions`、`_submission` 的 TCP SRV。优先隐式 TLS，同组按优先级、权重选择，最多 16 个候选。目标 `.` 表示该服务不可用。空列表转入手动配置。返回值没有授权效力，尤其跨域目标、内网地址和非标准端口须展示给用户确认。发现失败不自动改投其他服务器。
2. 由原生端从已核验的活动账号构造 [Client](../src-tauri/src/mail_client.rs)，传入单独的登录标识、`CredentialStore` 和可选的 `AccessTokens`。只接受标准连接器，禁止把任意主机和已有账号凭据通过 IPC 自由组合。用专用阻塞工作线程运行。`mailbox(folder).probe()` 只测试 IMAP，`check_submission()` 独立测试 SMTP，后者成功才可将 `smtpSubmission` 置为可用。取消或切空间时停止旧任务，并按代次丢弃过期结果。
3. [连接层](../src-tauri/src/mail_client/wire.rs) 使用 rustls 默认提供程序、WebPKI 公共根和端点主机名。每次最多尝试 4 个解析地址，单地址连接超时 5 秒，默认读写超时 15 秒。系统 DNS 解析由 Windows 控制。隐式 TLS 先握手，STARTTLS 强制升级且丢弃升级前能力，重新 CAPABILITY 或 EHLO 成功后才调用凭据提供者。不信任自签或私有根，无忽略证书开关。只在单测进程内注入临时 CA。SASL PLAIN 支持账号密码或应用专用密码，XOAUTH2 只消费访问令牌。刷新流程、浏览器回调和服务商授权范围由 03 的原生提供者负责。
4. [IMAP](../src-tauri/src/mail_client/imap.rs) 日常同步使用只读 EXAMINE，rev2 使用 ESEARCH，rev1 支持修改版 UTF-7 文件夹名。用 UID 搜索并按升序去重，过滤 `n:*` 可能返回的旧 UID。一次最多 100 封，单条头 literal 上限 64 KiB，单命令响应上限 4 MiB。只用 BODY.PEEK 获取 Subject 和 From，同时解析 FLAGS、INTERNALDATE，不下载正文。写能力通过 `probe_writable` 发送 `SELECT` 核实 `[READ-WRITE]` 与 `MOVE`/`UIDPLUS`/`IMAP4rev2` 后再持久化；远程写操作（`apply_action`）须经前端确认与 Rust 复验，并再次检查 `[READ-WRITE]` 与 `UIDVALIDITY` 精确匹配，不匹配立即返回 `SyncConflict`。
5. [Index::open](../src-tauri/src/mail_client/index.rs) 接收原生端已验证的专用 rusqlite 连接，顺序执行 `001.sql`→`002.sql`→`003.sql`（v3 增加 `webmail_url`、`capabilities`、`sound_settings`、`imported_sounds`）及版本、外键、结构和快速完整性检查。`open_production_index`、`webmail_profile`、`import_audio` 统一通过 `storage::verified_dir`（逐级持有目录句柄）与 `storage::check_regular_file`（拒绝重解析点与硬链接）防护路径穿越和 TOCTOU。UIDVALIDITY 变化时停止并报 `sync_conflict`，用户确认后通过 `Action::ResolveConflict` 调用 `Index::invalidate` 清理该文件夹旧游标和失效提醒并重新同步。
6. [Monitor::run](../src-tauri/src/mail_client/worker.rs) 每次最多 4 页，每页 50 封。IDLE 以 30 秒为一轮，无变化也发 DONE。缺失或被拒绝时按 30–900 秒间隔轮询。有积压时分轮补拉。可恢复断线最多重试 6 次，间隔为 1、2、4、8、16、32 秒。认证、证书、游标冲突不自动重试。通过通道发出取消信号或释放发送端可中断轮询与退避，正在进行的同步网络调用须等当前操作结束。状态回调只报告数量和错误类别。
7. [SMTP](../src-tauri/src/mail_client/smtp.rs) 普通探测完成认证即 QUIT。测试发送只接受用户重新输入并明确确认的本账号地址，限常用 ASCII 地址格式。`TestSend::confirm` 产生一次性、绑定空间及账号的请求，`send_test` 消费请求，仅发固定测试文本，不开放任意收件人、批量、附件或重发。若提交后断线，应提示投递状态未知，不能自动发送第二次。03 连接测试不得自动构造确认请求。

### 02 本地复测与限制

- 首次构建需用 Cargo 获取锁定包，并具备 MSVC、CMake 和 NASM 等本机构建工具。之后可执行 `cargo test --manifest-path src-tauri/Cargo.toml --release --offline --locked --target-dir src-tauri/target --lib mail_client::`。测试在本机生成临时 CA、进程内模拟认证及回环服务器，不安装证书、不写 Windows 凭据、不对外投递。服务发现用注入的 SRV 记录测试，没有查询真实服务商 DNS。
- [连接器测试](../src-tauri/src/mail_client/tests.rs) 覆盖隐式 TLS、STARTTLS、错误主机名、不可信 CA、升级拒绝、认证失败、单次自测、分页与去重、收件箱空闲和断开、轮询、临时数据库重开、跨空间和过期游标、故障回滚。原 01 夹具保留移动与删除拒绝脚本。真实服务商兼容性、Windows 凭据库、长时间在线、账号向导和授权回调均未验收。
- 本轮回退先在仓库根运行 `git apply --reverse --check -p2 .build/v151-before-02/round02.patch`，确认无后续改动冲突后才考虑反向应用。该补丁仅涵盖 02 工程差异。回退到 1.5 前先按轮次逆序核对，勿直接清理工作树。

## 数据流与授权

1. 后续由本地 shell 通过 `authorize` 进入管理器。管理器核对已验证的工作空间索引、当前活动空间、归档状态和账号归属。接收异步结果时再次检查空间与会话代次，丢弃过期结果。`MailWorkspaceId` 只校验 `default` 或规范 UUID 的语法。
2. Rust 生成不可变 UUID v4。`AccountScope` 将空间和账号绑定，地址和名称只作展示。凭据键由两者和用途生成。任何 WebView 不得传递凭据目标名、磁盘路径或原始协议指令。
3. [Rust 契约](../src-tauri/src/mail.rs) 和 [前端类型](../src/mail.ts) 使用 camelCase，时间使用 UTC Unix 毫秒。`MailAccount` 只含账号元数据，`MailMessage` 只含必要头信息、标记、通知状态与服务器标识。没有收件人清单、正文或附件字段。正文将来按需加载，退出即丢弃。普通数据库中的标题、地址和发件人仍属隐私，禁止输出到日志、崩溃快照和发布包。
4. `MailCapabilities` 只采用当次探测和授权交集。网页模式、未探测账号和来源或空间不匹配时禁用远程操作。`canManageMail` 仅用于界面提示，执行前由 Rust 重验。删除与批量移动要求明确确认。社交通知只允许本地管理和打开原站，不读 DOM，不推算未读数。权限拒绝或站点不支持时显示不可用。

## 接入边界

| 路径 | 后续实现约束 |
| --- | --- |
| 网页 | 仅允许经检查的 HTTPS 官方入口，禁止 URL 内嵌凭据。浏览数据目录按已验证空间和账号 UUID 独立建立，与四站、shell 和数据库分离。禁止本地 IPC。 |
| IMAP | `MailConnector` 负责探测、分页和有超时的 IDLE。先验证服务发现结果、主机名与证书链，隐式 TLS 或强制 STARTTLS，升级失败立即中止。无 IDLE 时退回有限轮询，断线重连按上限退避。文件夹、UIDVALIDITY 和 UID 共同标识邮件，不能使用序号代替 UID。 |
| SMTP Submission | 认证方式可与 IMAP 独立。`SubmissionProbe` 无收件人、正文或发送方法。检查连接和 EHLO 不得投递。第 02 轮的测试发送默认关闭，仅接受用户单次明确操作，不做自动重发。 |
| OAuth / 官方 API | 授权码和访问令牌仅在进程内短暂使用，刷新凭据通过 `CredentialStore` 管理。后续用系统浏览器、PKCE、一次性 state、严格回调匹配和最小授权范围。失效时提示重授权。非 IMAP 服务需扩展原生远程标识，禁止伪造 UID。 |

`NotificationEvent` 按邮件、四站或应用区分来源。`dedupe_key` 使用空间、来源、账号、远程键、类型和原始发生时间的 5 分钟窗口。重复轮询沿用原始时间，稳定的消息主键和通知状态用于防止跨窗口重报。社交来源用空间、站点和本地不透明事件 ID 隔离，缺少可靠 ID 时由 04 轮明确降级。窗口长度是当前默认值。事件本地 `unread` 与服务器 `seen` 分开维护，静音或关闭提醒不修改服务器邮件。

## 凭据生命周期

[Windows 适配器](../src-tauri/src/mail_credentials.rs) 只按 `SocialDeck/mail/v1/<空间>/<账号>/<用途>` 访问当前用户的 Generic Credential，采用 `CRED_PERSIST_LOCAL_MACHINE`。支持 IMAP、SMTP、应用专用密码与 OAuth 刷新凭据，不枚举。值以非空有界字节传递，禁止序列化，调试输出脱敏，释放时用 `zeroize` 清理受控缓冲区。凭据过长或系统拒绝时返回固定错误，禁止截断、分段明文保存或回退到配置文件。日志只保留账号 UUID、服务类别和 `MailError` 错误码。

凭据管理器与 SQLite 无跨库事务。新增账号先用新 UUID 写凭据，再提交本地账号，失败补偿删除本次新建的目标。删除时先显示影响并等待确认，停止任务，按精确键逐项删除，缺失视为成功，失败保留本地记录供重试。随后事务删除本地账号及其索引。发生中断且凭据缺失时提示重新授权。默认保留网页数据，不删除远端邮件。自动测试只调用内存替身，尚未验证系统凭据库的实际读写与权限错误。

## SQLite 迁移和回退

拟在已核验的数据根下使用独立 `mail/index.sqlite3`，一个应用数据库，所有从属数据按空间隔离。1.5 没有邮箱库，升级无需读取或转换已有偏好、话术、浏览器目录及站点登录数据。后续启用时再由原生端核验目录、文件与旁文件，拒绝重解析点和不安全链接，使用当前用户访问控制。路径不接受外部参数。

1. 每个连接先开启并核验 `foreign_keys`，独占迁移写入。使用 SQLite 3.16+，读取 `application_id`、`user_version` 和用户表数，调用 [migration](../src-tauri/src/mail_storage.rs)。未知库、高版本或残缺结构停止，禁止覆盖。已是 v1 时跳过建表，运行结构、完整性和外键检查，检查失败保留现场。
2. 仅空库执行 [001.sql](../src-tauri/migrations/mail/001.sql)。独立连接在事务外开始脚本，`BEGIN IMMEDIATE` 内复核空库，建立账号、文件夹游标、邮件头、事件四张表及索引，最后写入 `0x53444d31` 和版本 1。首个错误立即停止并显式 rollback，禁止忽略错误继续执行。02 已接入 rusqlite，桌面启动仍不打开生产库。
3. 每页在同一事务写头、事件和游标，唯一键冲突不得重置本地已读或提醒状态。flags 低四位依次为 seen、flagged、answered、deleted。事件来源落为 mail、具体站点或 application，`remote_key` 只存序列化的远程标识或不透明事件 ID。UIDVALIDITY 变化时停止使用旧游标，在事务内清理该文件夹旧索引、处理失效提醒、重建游标并限制补拉量，避免旧操作作用于复用的 UID。
4. 将来升级非空库前停写，使用 SQLite 在线备份并核验一致性，备份与数据库同等保护。失败关闭连接，保留故障副本，经确认恢复可验证的备份。回到 1.5 时保留整个邮箱目录和凭据，旧版忽略它们。导出源码和安装包排除运行库、日志、WAL、SHM、备份、浏览数据及凭据。

## 离线验证

- `python tests/mail_migration.py -v` 在内存和临时目录执行同一 SQL，验证回滚、重开、拒绝覆盖、隔离、外键级联及去重。
- `pnpm run test:rust` 包括 [01 测试夹具](../src-tauri/src/mail_mock.rs)。`Server::start` 只监听 `127.0.0.1:0`，提供一次性固定命令和响应脚本。IMAP 使用 PREAUTH 模拟已授权会话，SMTP 拒绝信封和 TLS 升级，不接收 DATA。内存替身另测认证与证书错误分类、分页重试及游标冲突。02 使用单独的临时 TLS 服务端验证握手及投递流程。
- `pnpm run build` 和 `pnpm run test:ui` 检查前端类型和能力显示规则。只运行 `cargo test --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --target-dir src-tauri/target --test window -- --skip manages_views_across_two_processes` 可限制现有窗口回归到四组本地页面。

## 01 代码回退

`feature/v1.51-mail` 从 `3efcf00` 分出。1.5 有未提交内容，单独切分支无法还原该工作树。已保留 `.build/v151-before-01/SocialDeck-before-v1.51-source.zip`，实测 SHA-256 为 `B0C4F01394172CA93799719E270A46803149FB72EC5F65BB086A6E9E0BEC9773`，与 1.5 验收表中的包哈希不同。已按文件核对本轮触及的原文件。回退时先另存后续改动，把副本解到临时目录，仅比对并反向合并 `.gitignore`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`src-tauri/src/lib.rs` 的本轮差异，移出本轮新建的四个 `mail*.rs`、迁移 SQL、前端两个 `mail*.ts`、迁移测试与本文。勿整包覆盖、硬重置或清理未跟踪文件。1.5 验收状态见 [原记录](ACCEPTANCE-v1.5.md)。
