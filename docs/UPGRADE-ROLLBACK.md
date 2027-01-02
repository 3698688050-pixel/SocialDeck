# SocialDeck 升级与回退

## v1.7.4 · Windows x64 便携版

1. 保存草稿、等待传输结束并完全退出旧版。解压 [v1.7.4 便携包](https://github.com/3698688050-pixel/SocialDeck/releases/tag/v1.7.4) 至新目录，核对 `SHA256SUMS.txt`。
2. 原来直接运行 EXE 的用户仍用 `SocialDeck.exe`；已使用共享模式的用户请继续用 `SocialDeck-Shared.cmd`。两种模式的网页登录状态独立，不需要搬动或合并目录。
3. 在设置中确认版本号为 1.7.4。回退前请切换至旧版支持的平台、退出应用并备份应用数据，再运行兼容版本。旧版本不支持 Muse，切换程序不会撤销使用期间的数据变化。

## v1.7.3 · Windows x64 便携版

1. 保存未发送内容，等待上传和下载完成。退出 SocialDeck；若使用后台驻留，请确认旧进程已退出。
2. 下载 [v1.7.3 发布附件](https://github.com/3698688050-pixel/SocialDeck/releases/tag/v1.7.3)中的便携包与 `SHA256SUMS.txt`。可运行 `Get-FileHash .\SocialDeck-v1.7.3-win-x64.zip -Algorithm SHA256`，与同名行核对。
3. 解压到新目录，运行 `SocialDeck.exe`，打开设置核对版本为 `1.7.3`。若使用快捷方式，请确保它指向新文件。
4. 回退时先退出新版，再从保留的旧目录运行 v1.7.1 或 v1.7。不要在两个版本间同时使用同一份数据。

本次相对 v1.7.1 不改变应用标识、用户目录或数据库结构。无需删除或移动 `%LOCALAPPDATA%\app.socialdeck.desktop`。更换 EXE 不能撤销使用期间的账号或内容变更。

## v1.7.1 · Windows x64 便携版

1. 保存未发送内容，等待上传和下载完成。退出 SocialDeck；若使用后台驻留，请确认旧进程已退出。
2. 下载 [v1.7.1 发布附件](https://github.com/3698688050-pixel/SocialDeck/releases/tag/v1.7.1)中的便携包与 `SHA256SUMS.txt`。可运行 `Get-FileHash .\SocialDeck-v1.7.1-win-x64.zip -Algorithm SHA256`，与同名行核对。
3. 解压到新目录，运行 `SocialDeck.exe`，打开设置核对版本为 1.7.1。若使用快捷方式，请确保它指向新文件。
4. 回退时先退出新版，再从保留的旧目录运行 v1.7。不要在两个版本间同时使用同一份数据。

本次相对 v1.7 不改变应用标识、用户目录或数据库结构。无需删除或移动 `%LOCALAPPDATA%\app.socialdeck.desktop`。更换 EXE 不能撤销使用期间的账号或内容变更。

## 历史记录：1.5 升级与回退

日期：2026-12-20。适用于 01–07 轮累计的 1.5 累积测试版（程序包版本仍是 `0.1.0`，未打发布标签）。

本轮交付物位于开发机 `SocialDeck/.build/v15-07/`，该目录不入 Git、不随精简源码包分发：

| 文件 | 用途 |
| --- | --- |
| `SocialDeck.exe` | 便携版（新版） |
| `SocialDeck_0.1.0_x64-setup.exe` | NSIS 安装包（当前用户安装） |

升级和回退前请先彻底退出 SocialDeck。**只在自己的数据副本上演练**；下面提到的真实数据根不要提交、截图或随发布包分发。

## 数据放在哪里

- 默认数据根：`%LOCALAPPDATA%\app.socialdeck.desktop`（应用标识 `app.socialdeck.desktop`，与旧版相同）。
- 旧版文件原样保留：`profiles\<站点>`、`last-site`、`settings.json`。
- 1.5 新增或扩展（都在同一个数据根内，不搬移、不复制、不合并任何浏览数据）：
  - `workspaces.json`（空间索引）与 `workspaces.previous.json`（上一份有效索引）；
  - `workspaces\<空间 UUID>\profiles\<站点>`（成员空间自己的 WebView2 目录）；
  - `snippets.json`（默认空间话术）与 `workspaces\<空间 UUID>\snippets.json`（成员空间话术）；
  - `settings.json` 增加 `languages` 字段，仍保留 `theme`。
- 1.51 新增（位于同一数据根内，不触碰四站登录数据；凭据独立存放于 Windows Credential Manager）：
  - `mail\index.sqlite3`（SQLite v3 邮箱头、同步游标、通知事件、通知偏好与提示音配置）；
  - `mail\web\<空间 ID>\<账号 UUID>`（通用网页邮箱独立 WebView2 浏览数据目录）；
  - `sounds\<音频 UUID>.<wav|mp3>`（用户导入的自定义提示音副本，不记录原始文件名）；
  - Windows Credential Manager 条目：`SocialDeck/mail/v1/<空间>/<账号>/<imap|smtp|app|refresh>`（卸载默认保留；删除单个账号时仅按精确键清理该账号凭据）。
- 默认空间继续指向原来的 `profiles\<站点>`。首次启动且没有索引时只是新增 `workspaces.json`，并把旧 `last-site`、旧主题读入默认空间；旧数据文件不删除。旧版只写主题的 `settings.json` 仍能被新版读取。
- 索引损坏时新版会弹出确认框，确认后把损坏文件另存为 `workspaces.damaged-<uuid>.json` 并从 `workspaces.previous.json` 恢复；点「否」直接退出，不会静默重建。

## 便携版升级

1. 彻底退出旧版（确认任务管理器中没有 `SocialDeck.exe`）。单实例保护按数据根生效，换一个临时数据根才可并行。
2. 先备份整个 `%LOCALAPPDATA%\app.socialdeck.desktop` 文件夹，并保留旧版可执行文件作为回退副本。本轮在 `.build/SocialDeck-before-07.exe` 保留了升级前的 v0.1.0 修复版，在 `.build/v15-05/SocialDeck.exe` 保留了 05 轮测试版。
3. 运行 `.build/v15-07/SocialDeck.exe`。首次启动会创建索引；不需要重新登录。
4. 按第 5 节逐项人工确认：旧账号仍在、主题、上次站点、两个空间与语言设置、话术内容。

## NSIS 安装包（当前用户）

- `bundle.active=true`、`targets=["nsis"]`、`installMode="currentUser"`。不弹 UAC，不需要管理员。
- **新装**：双击 `SocialDeck_0.1.0_x64-setup.exe` 按向导安装，默认目录 `%LOCALAPPDATA%\SocialDeck`，并创建开始菜单快捷方式。静默安装：`SocialDeck_0.1.0_x64-setup.exe /S`。
- **覆盖升级**：先退出已安装的 SocialDeck，再运行新版安装包。安装器会识别已安装项并覆盖程序文件，数据根不动。也可以用 `/S` 静默覆盖。
- **卸载**：设置 → 应用 → SocialDeck，或运行 `%LOCALAPPDATA%\SocialDeck\uninstall.exe`。卸载确认页有 `Delete app data` 复选框，**默认不勾选**；不勾选时只会移除程序文件和卸载注册信息，用户数据保留。
- 静默卸载：`"%LOCALAPPDATA%\SocialDeck\uninstall.exe" /S`。没有确认页就不会设置该复选框，因此不会删除数据。
- 卸载后可能留下 `HKCU\Software\socialdeck\SocialDeck`（默认值记住安装位置，Tauri NSIS 的现有行为），它不属于账号或浏览数据。

### 本轮实测结果（开发机，使用真实数据根但未启动安装后的程序）

- 静默新装：退出码 0；`%LOCALAPPDATA%\SocialDeck\socialdeck.exe`（9,130,496 字节，SHA-256 `018BBC42B715CCFE28EA3B3AE56CCE83E7C3E5C0A4D89349FE7267D14B75924F`）与 `uninstall.exe` 存在；注册表卸载项 DisplayName `SocialDeck`、DisplayVersion `0.1.0`、InstallLocation `%LOCALAPPDATA%\SocialDeck`；开始菜单快捷方式存在。
- 覆盖升级演练：把已安装的 `socialdeck.exe` 换成 05 轮测试版（`8B5435E9…0B42`），再静默运行新安装包，退出码 0；安装目录里的 `socialdeck.exe` 回到新版（`018BBC42…`），卸载注册项保留，数据根未变化。这里是以旧版 EXE 模拟“已安装旧程序”，不是从真实历史版本 NSIS 安装包升级。
- 默认静默卸载：退出码 0；安装目录、卸载注册项、开始菜单快捷方式均移除；数据根 `%LOCALAPPDATA%\app.socialdeck.desktop` 仍有 6,433 个文件、842,069,722 字节，`settings.json`、`last-site` 前后一致（`settings.json` SHA-256 前缀 `30AF62543C69355A`，`last-site`=`telegram`）。说明默认卸载保留用户数据。
- 没有用安装后的正式程序去启动真实账号数据；登录/账号保持仍按验收表人工验证。

## 回退到旧版

1. 彻底退出当前版本；不要在退出前切换空间或保存编辑中的内容。
2. 任选其一：
   - 卸载新版，但**不要勾选** `Delete app data`；或
   - 不卸载，直接运行旧版便携文件（例如 `.build/SocialDeck-before-07.exe`）。
3. 用旧版打开原来的数据根。旧版不认识 `workspaces.json`、`workspaces\`、`snippets.json` 和 `settings.json.languages`，会忽略它们，只读原来的 `profiles\<站点>`、`last-site` 和 `theme`。不要手删这些新文件，再次升级时还要使用。

### 回退边界

- 旧版本只能显示和使用默认空间的浏览数据；成员空间的登录、布局、语言例外和话术只在新版中显示，不会丢，但旧版看不到。
- 回退到 1.5 时，`mail\`、`sounds\` 目录与 Windows 凭据条目均保留在原地；1.5 旧版会完全忽略它们，不影响四站登录与工作空间。再次升级到 1.51 时账号、通知设置与已导入提示音自动恢复。
- 在旧版使用期间它只会更新 `last-site`；新版索引里默认空间的 `last_site` 不会自动回读。**回退后再升级时，默认空间可能仍停在新版索引记录的上次站点，而不是旧版最后的站点**，请人工再选一次。
- 新版 `settings.json` 中手动选的界面语言在旧版会被忽略（旧版界面始终是简体中文）；主题照常读取。再升级回来语言设置仍在。
- 回退时旧版可能沿用新版已更新的 WebView2 运行时；未对真实账号做跨版本会话实测。只在数据副本上演练，确认无误后再决定是否正式回退。
- 未改动包版本或发布标签；不要把这个测试版当作正式稳定版对外发布。
