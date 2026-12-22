# SocialDeck 1.5 累积测试版验收记录

日期：2026-12-20。基线 `3efcf00` 加 01–07 轮工作区改动；包版本仍为 `0.1.0`，未提交发布标签，也未自动推送或对外发布。来源是 06 独立审查的 3 项 P3 及 07 轮回归/打包证据；**最终状态：待人工验收**。

## 交付物（开发机 `.build/v15-07/`，不随源码包）

| 文件 | 字节数 | SHA-256 |
| --- | ---: | --- |
| `SocialDeck.exe`（便携版，同时覆盖仓库根 `SocialDeck.exe`） | 9,130,496 | `A65316DC8B12CD512D6079D52D2A9244632F04E87C219F7778E31C06FE378642` |
| `SocialDeck_0.1.0_x64-setup.exe`（NSIS，currentUser） | 2,028,114 | `77F11CDA5DA210593F2CDD6696E023789200CCD241950050E26991D6913114D8` |
| `SocialDeck-v1.5-source.zip`（精简源码） | — | 见交接 MD 的 07 行 |
| 旧版回退副本 `.build/SocialDeck-before-07.exe` | 8,487,936 | `58B917FFDF72A216494AC6748F6DCF98F51C7613926F274A51B69A472E738C09` |
| 第 05 轮测试版 `.build/v15-05/SocialDeck.exe` | 9,120,256 | `8B5435E90868B4EFF1A85A9E5D596F2B7B2C7A7D72C308BF61BB0FEFDC070B42` |

NSIS 实际安装出的 `socialdeck.exe` 为 9,130,496 字节，SHA-256 `018BBC42B715CCFE28EA3B3AE56CCE83E7C3E5C0A4D89349FE7267D14B75924F`（Tauri bundler 打包时的资源补丁使它与直接构建的便携版字节不同）。安装位置 `%LOCALAPPDATA%\SocialDeck`；另有 `uninstall.exe` 79,452 字节。

## 06 审查修复

| 06 项 | 修复（文件） | 自动证据 |
| --- | --- | --- |
| P3-1 话术 10,000 条写读不一致 | [snippets.rs](../src-tauri/src/snippets.rs)：`MAX_SNIPPETS` 同时用于 `valid_document` 与 `Create`，满额返回 `snippet_limit`、不写文件；[SnippetsPage.tsx](../src/SnippetsPage.tsx) 三语提示并保留编辑框内容 | Rust `the_create_limit_keeps_every_saved_document_loadable`（满额拒绝、原字节不变、删除后可再新增）；UI `keeps the editor open and explains the snippet limit` |
| P3-2 resize 失败残留 Display | [panes.rs](../src-tauri/src/manager/panes.rs)：`next_resize_issue`，成功 `place` 后只清 `Phase::Display`，其他站点错误保留 | Rust `successful_resize_clears_only_the_display_issue` |
| P3-3 旧配置损坏/空时丢失中文回退 | [settings.rs](../src-tauri/src/settings.rs)：`has_saved_languages`，仅当存在有效 `languages` 时才不回退；缺失、`{`、`{}`、未知 theme 的 legacy 仍 `ui=zhHans` | Rust `legacy_fallback_survives_damaged_or_empty_preferences_but_respects_saved_languages` |
| 回归中发现的测试不稳定 | [App.test.tsx](../src/App.test.tsx) 主题恢复断言改为 `waitFor`（11:08 首轮曾失败一次，随后与最终回归均通过） | 38/38 连续通过 |

06 的三条“观察”未计入缺陷、本轮未改：空间切换时页面先显示而侧栏名后更新、启动期原生错误/恢复框仅简体中文、话术内容含 U+0000 时剪贴板会被截断。仍留在 MD 的 06 记录中，后续可按优先级处理。

## 自动验证（最终源码）

| 命令 | 结果 |
| --- | --- |
| `pnpm run build` | 通过；dist 入口 `index-GtsSlOHe.js` / `index-CQ9jnZur.css` |
| `pnpm run test:ui` | 5 文件 **38 项通过**（较 05 增加 1 项限额提示） |
| `pnpm run test:rust` | **34 项通过**（较 05 增加 3 项） |
| `cargo test --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --target-dir src-tauri/target --lib` | **36 项通过** |
| `pnpm run test:window` | **5 项通过**，117.44 s（含 01–04 回归、05 双空间话术/重启、960×640 检查） |
| `pnpm run test:perf` | 通过；`frame_ms=127`、`shell_ms=629`；200 次切换中位 3.00 ms、P95 4.20 ms、最大 6.80 ms、超 200 ms 0 次；首次 Instagram 为 Partial，重试一次后四站 Ready，最终仍四站 Ready、`resume_ms=[3.40, 2.80, 3.20, 3.00]`；闲置三次均 35 个进程，工作集 1,758.2 / 1,760.0 / 1,769.0 MiB，私有工作集 752.1 / 750.0 / 751.8 MiB；`within_ws_1200_mib_target=false`（1.2 GB 工作集目标仍未达） |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | 通过 |
| `cargo clippy --offline --locked --release --manifest-path src-tauri/Cargo.toml --features smoke --all-targets --target-dir src-tauri/target -- -D warnings` | 通过 |
| `git -c core.safecrlf=false diff --check` | 通过 |
| `pnpm install --frozen-lockfile` | 在 `pnpm-workspace.yaml` 记录 `allowBuilds: esbuild: true` 后通过 |

说明：性能为隐藏窗口、未登录、临时配置的单轮样本。与 04/05 记录相比，此轮工作集更高（约 1.76 GiB），且 200 次切换是在重试 Instagram 后测得；不构成长期稳定性结论。双栏/两空间交替的采样沿用 04 记录。

## NSIS 实测（本轮）

1. **静默新装** `SocialDeck_0.1.0_x64-setup.exe /S`：退出码 0；`%LOCALAPPDATA%\SocialDeck` 有 `socialdeck.exe`（0.1.0，文件版本 0.1.0）和 `uninstall.exe`；`HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SocialDeck` 存在（DisplayName SocialDeck，DisplayVersion 0.1.0）；开始菜单 `SocialDeck.lnk` 存在。
2. **覆盖升级演练**：把已安装 `socialdeck.exe` 换成 `.build/v15-05/SocialDeck.exe`（哈希 `8B54…`），再静默运行新安装包：退出码 0，安装目录中的 `socialdeck.exe` 回到 `018BBC42…`，注册项与卸载器仍在，数据根未改动。这是用旧测试版 EXE 模拟已安装旧程序，不是历史 NSIS 安装包的升级实测。
3. **默认静默卸载** `uninstall.exe /S`：退出码 0；安装目录、卸载注册项、开始菜单快捷方式移除。真实数据根 `%LOCALAPPDATA%\app.socialdeck.desktop` 前后均为 **6,433 个文件 / 842,069,722 字节**；`settings.json` SHA-256 前缀 `30AF62543C69355A` 未变，`last-site` 仍为 `telegram`。卸载后仍留 `HKCU\Software\socialdeck\SocialDeck` 默认值（安装位置，Tauri NSIS 的现有行为，不是账号数据）。
4. 未做：交互式安装向导点击、非静默卸载取消/勾选 `Delete app data` 的破坏性路径、SmartScreen/签名、用安装后的正式程序启动真实账号数据。安装后的 EXE 仅核文件与哈希，启动行为由上述 smoke 构建覆盖。详见 [UPGRADE-ROLLBACK.md](UPGRADE-ROLLBACK.md)。

## 四站验收表（结论：均待人工验收）

| 平台 | 可见登录 | 切换与重启保持 | 媒体及附件 | 分屏与焦点 | 单站退出不影响其他站 | 语言（登录前 / 后） |
| --- | --- | --- | --- | --- | --- | --- |
| WhatsApp | 待验 | 待验 | 待验 | 待验 | 待验 | 待验 |
| X | 待验 | 待验 | 待验 | 待验 | 待验 | 待验 |
| Instagram | 待验 | 待验 | 待验 | 待验 | 待验 | 待验 |
| Telegram | 待验 | 待验 | 待验 | 待验 | 待验 | 待验 |

自动化只证明回环测试页、真实 WebView2 DOM 与临时数据根下的界面/桥接；不证明真实账号、账号地区强制的页面语言、150% Windows 缩放、真实输入法抢焦、真实系统浏览器/另存为对话框和长时间运行。四站验收表不能标为已通过。

## 待人工验收清单

- 用新安装包做一次**交互式**安装 → 启动 → 退出 → 覆盖安装 → 卸载（确认 `Delete app data` 默认未勾选、数据保留、再安装可恢复账号）；若有真实的旧版安装，请补一次真正旧安装包升级。
- 四站逐站真实登录，切走再回、彻底退出重开、媒体与附件；异常时用同网 Edge 对照。
- 两个空间同站两个账号不串号；新建/重命名/切换/归档恢复、未提交警告取消、重启保持。
- 界面语言与网页首选语言：简体中文在重启/切换网络后保持，「现在重新加载」与「下次启动生效」，其它空间的继承，单站例外与恢复跟随（如有美国出口再测）。
- 100%/150% 系统缩放、960×640 / 1440×900 / 最大化还原；两栏分别点输入框试打字但不发送；焦点边框、`Ctrl+1…4`、`Ctrl+R`、`Alt+←/→/Home`、`Ctrl+R` 在 WebView2 焦点内；拖动分隔条、交换、单栏、设置返回不丢布局。
- 真实 HTTPS 外链确认、真实下载「另存为/取消」；两个空间同名话术增删改查，复制到记事本核对多行/中文/Emoji 与重启保持（真机 Win32 剪贴板）。
- 8 小时可见窗口长跑（休眠唤醒、断网恢复、最小化、重启）与资源趋势；隐藏窗口单轮 perf 不能替代。

## 08 内存优化追加记录（2026-12-21）

用户反馈四站同时打开时内存占用过大。本轮新增 [memory.rs](../src-tauri/src/memory.rs)、[MemorySettings.tsx](../src/MemorySettings.tsx) 和 [MEMORY.md](MEMORY.md)。默认保留后台网页和实时连接，隐藏站点请求 WebView2 低内存目标并尝试回收冷工作集。设置页增加当前空间的手动释放和自动释放开关，默认关闭。确认释放只关闭当前布局外的站点，保留分屏两栏，跳过加载、播放声音和可检测下载。释放后保留原数据目录，重新点击会重建新实例并重新加载。

最终内存回归在 `scale=2` 的临时未登录环境完成。四站 Ready，`shell_ms=514`，200 次切换中位 2.80 ms、P95 3.80 ms、最大 6.20 ms。常驻阶段 34 进程，工作集 1,026.6–1,118.4 MiB，私有工作集 417.3–466.0 MiB，提交量 2,072.8–2,107.0 MiB。确认释放 3 个后台站点后为 13 进程，工作集 997.2 MiB，私有工作集 441.9 MiB，提交量 785.1 MiB。随后 WhatsApp 重新打开，Telegram 仍保持原实例。四站空间隔离测试、UI、Rust、clippy、完整窗口回归均通过。真实账号页面、媒体、上传、消息和长时间运行仍待人工验证。详见 [MEMORY.md](MEMORY.md)。

内存版交付物位于 `.build/v15-memory/`。

- `SocialDeck.exe`，SHA-256 `84DC10D3E8AFA7B6479B0764EBD4B46A7B1394639D81D7D8B56B84EB975D29B6`
- `SocialDeck_0.1.0_x64-setup.exe`，SHA-256 `9ABF01351D558554BC0C12ED987A6DF856543C678D77B5DBCCA19A1FCDD5743B`
- `SocialDeck-v1.5-memory-source.zip`，SHA-256 `98EEEFCA8CA63450D92B75B26B0F009022F08A8AA58A3DD052A8CE5A19CCD6BE`

## 最终状态

**待人工验收**。08 完成本轮后停止，不自动进入下一轮。上述人工项全部有结论前只作测试版，不对外发布。
