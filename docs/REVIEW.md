# 独立代码审查

> 注：本页记录 v0.1.0 阶段的 R-01 至 R-04。1.5 第 06 轮的只读审查与第 07 轮修复摘要见 [ACCEPTANCE-v1.5.md](ACCEPTANCE-v1.5.md)。

审查日期：2026-12-20。范围：`src-tauri/src/{manager,lib,native,settings,scheduling,model,smoke}.rs`、`src/{App,SettingsPage,bridge}` 及其测试和性能脚本。审查以静态核对为主，并复核现有单元测试：React 测试 10 项通过，Rust 测试 11 项通过；测试通过不代表以下边界已被覆盖。

R-01 至 R-04 已于同日修复并补充单元、前端及性能断言测试；未完成的高风险事项见下方「文档已标记的未完成风险」。

## 发现的问题

<a id="r-01"></a>

### R-01（P2，中，已修复）设置读取错误被静默降级

- **位置**：`src-tauri/src/settings.rs` 的 `Preferences::load`、`SettingsStore::new`；`src/App.tsx` 的设置读取流程。
- **现象**：`Preferences::load` 用 `.ok()` 吞掉读取和 JSON 解析错误，随后回退默认 `system`。权限不足、`settings.json` 是目录、文件被锁等 I/O 错误与“文件不存在”无法区分；`get_preferences` 始终返回 `Ok(System)`，页面的读取失败提示分支不会触发。
- **影响**：用户看到错误主题、启动底色判断错误，并可能在下一次保存时覆盖原有设置文件。
- **建议**：区分 `NotFound`（默认系统）、JSON 损坏（可提示并保留原文件）、读取 I/O 错误（返回错误让页面重试）；补不可读文件和目录场景测试。
- **修复与验证**：新增 `Preferences::try_load` 区分 `ErrorKind::NotFound` 与其他 I/O 错误；`SettingsStore::new` 与 `SettingsStore::reload` 保留并重新检测读取错误，`get_preferences` 命令改为调用 `store.reload()` 使界面点击「重新读取」可恢复；损坏 JSON 仍按原约定回退默认且不覆盖原文件。已补充 `settings.json` 为目录及被独占锁定的单元测试并全部通过。

<a id="r-02"></a>

### R-02（P2，中，已修复）无响应渲染进程未进入异常状态

- **位置**：`src-tauri/src/native.rs` 的 `ProcessFailed` 回调。
- **现象**：只处理 `BROWSER_PROCESS_EXITED` 和 `RENDER_PROCESS_EXITED`；`COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE` 被忽略。
- **影响**：页面卡死但进程未退出时不再收到导航完成事件。此前若为 Ready，会一直显示「已加载」且没有重试入口；若正在加载，要等 45 秒超时。
- **建议**：把无响应映射为独立/Crashed 状态并显示目标站重试；为进程失败类型到 UI 状态的映射加单元测试。
- **验证边界**：来自 WebView2 枚举与回调的静态核对，未人为挂起真实站点。
- **修复与验证**：在 `native.rs` 提取 `classify_process_failure` 将 `COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE` 映射为 `Signal::Unresponsive`；在 `model.rs` / `manager.rs` / `src/model.ts` 增加 `Phase::Unresponsive`（界面显示「页面无响应」并提供单站重试按钮）。已补充 Rust 枚举分类与状态转移单元测试，并在 `App.test.tsx` 验证无响应提示及重试调用。真实页面人为挂起仍未测试。

<a id="r-03"></a>

### R-03（P2，中，已修复）性能测试不会拦截不达标轮次

- **位置**：`src-tauri/src/smoke/perf.rs`、`tests/performance.ps1`。
- **现象**：`perf.rs` 在某站为 `Failed`、`Timeout` 或 `Partial` 时只打印 `PERF incomplete navigation` 并继续；`over_200` 只打印不失败。`performance.ps1` 只检查进程退出码和 `last-site`，不检查四站 Ready、切换阈值或采样完整性。
- **影响**：`pnpm run test:perf` 可能在未全部加载或切换超过 200 ms 时仍以 0 退出，指标被误当作达标证据。
- **建议**：未全部 Ready 的轮次直接判定无效并退出非零；把阈值做成显式断言或输出带通过/失败结论的结构化报告，保留原始样本。
- **修复与验证**：`perf.rs` 逐站等待前台加载后校验四站全部 `Ready`（允许一次显式重试），对 200 次切换及 4 次恢复切换强制检查 `<= 200 ms`，并在 `manager.rs` 修复了后台页尚在 `Loading` 时提前切入低内存模式的问题。`tests/performance.ps1` 增加四站 Ready、切换/冷启动阈值、采样数完整性校验，并将原始样本及结论写入 `.build/perf-report.json`。已通过合成不合格输出负向测试（`exit=1`）和真实 WebView2 性能基准实测（`passed=True`）。

<a id="r-04"></a>

### R-04（P3，一般，已修复）保存失败后正常退出不会补写

- **位置**：`src-tauri/src/scheduling.rs` 的 `LastSite::flush`；`src-tauri/src/manager.rs` 的退出 `flush_selection`。
- **现象**：`flush` 先取走 `pending`，写入失败后 `pending` 为空。正常关闭时再次执行 `flush_selection` 不会重试失败的那次写入。
- **影响**：若停止切换后的延迟写入暂时失败，界面虽提示「未保存选择」，正常退出也不能再补写，重开可能回到更早的站点。
- **建议**：保留失败的待写站点，在退出前重试；区分已落盘与待重试，并补真实文件失败场景集成测试。
- **修复与验证**：`LastSite` 改用 `failed_site: Option<Site>` 保留写入失败的站点，并新增 `flush_on_exit` 在退出时同时检查待落盘或曾失败的站点；`manager.rs` 正常退出改为调用 `flush_selection_on_exit`。已补充基于真实文件目录阻塞与解除的单元测试并验证通过。

## 文档已标记的未完成风险

- **单实例与运行时目录核验仍缺失**：未见单实例锁；`Site::save` / `Preferences::save` 使用固定临时文件名；首次联网前尚未核对实际 `UserDataFolder`。启动第二实例或目录异常时可能写入竞态或目录争用，不能视为已通过隔离验收。
- **真实登录、会话保持、150% 系统缩放和 8 小时连续运行未验证**。
- **延迟保存窗口**：350 ms 内强制结束可能回到上次写入的平台，这是已记录取舍；与 R-04 的失败退出缺口分开处理。
- 工作集总和包含共享页重复计数；1.2 GB 目标尚未稳定达成；性能数据仅代表未登录、隐藏测试窗口、独立临时配置。

## 建议顺序

1. R-01 至 R-04 已完成修复与自动化验证。
2. 接下来重点推进单实例、运行时目录核验、真实账号登录、150% 系统缩放与 8 小时连续运行稳定性。

**结论**：R-01 至 R-04 已修复并经对应测试覆盖；但单实例、运行时目录核验、真实登录与 150% 缩放仍未实现或未验证，第一阶段尚未完全收口。
