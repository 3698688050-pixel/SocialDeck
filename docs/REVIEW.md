# 独立代码审查

审查日期：2026-12-20。范围：`src-tauri/src/{manager,lib,native,settings,scheduling,model,smoke}.rs`、`src/{App,SettingsPage,bridge}` 及其测试和性能脚本。审查以静态核对为主，并复核现有单元测试：React 测试 10 项通过，Rust 测试 11 项通过；测试通过不代表以下边界已被覆盖。

本轮只记录问题，没有修改产品源码。

## 发现的问题

<a id="r-01"></a>

### R-01（P2，中）设置读取错误被静默降级

- **位置**：`src-tauri/src/settings.rs` 的 `Preferences::load`、`SettingsStore::new`；`src/App.tsx` 的设置读取流程。
- **现象**：`Preferences::load` 用 `.ok()` 吞掉读取和 JSON 解析错误，随后回退默认 `system`。权限不足、`settings.json` 是目录、文件被锁等 I/O 错误与“文件不存在”无法区分；`get_preferences` 始终返回 `Ok(System)`，页面的读取失败提示分支不会触发。
- **影响**：用户看到错误主题、启动底色判断错误，并可能在下一次保存时覆盖原有设置文件。
- **建议**：区分 `NotFound`（默认系统）、JSON 损坏（可提示并保留原文件）、读取 I/O 错误（返回错误让页面重试）；补不可读文件和目录场景测试。

<a id="r-02"></a>

### R-02（P2，中）无响应渲染进程未进入异常状态

- **位置**：`src-tauri/src/native.rs` 的 `ProcessFailed` 回调。
- **现象**：只处理 `BROWSER_PROCESS_EXITED` 和 `RENDER_PROCESS_EXITED`；`COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE` 被忽略。
- **影响**：页面卡死但进程未退出时不再收到导航完成事件。此前若为 Ready，会一直显示「已加载」且没有重试入口；若正在加载，要等 45 秒超时。
- **建议**：把无响应映射为独立/Crashed 状态并显示目标站重试；为进程失败类型到 UI 状态的映射加单元测试。
- **验证边界**：来自 WebView2 枚举与回调的静态核对，未人为挂起真实站点。

<a id="r-03"></a>

### R-03（P2，中）性能测试不会拦截不达标轮次

- **位置**：`src-tauri/src/smoke/perf.rs`、`tests/performance.ps1`。
- **现象**：`perf.rs` 在某站为 `Failed`、`Timeout` 或 `Partial` 时只打印 `PERF incomplete navigation` 并继续；`over_200` 只打印不失败。`performance.ps1` 只检查进程退出码和 `last-site`，不检查四站 Ready、切换阈值或采样完整性。
- **影响**：`pnpm run test:perf` 可能在未全部加载或切换超过 200 ms 时仍以 0 退出，指标被误当作达标证据。
- **建议**：未全部 Ready 的轮次直接判定无效并退出非零；把阈值做成显式断言或输出带通过/失败结论的结构化报告，保留原始样本。

<a id="r-04"></a>

### R-04（P3，一般）保存失败后正常退出不会补写

- **位置**：`src-tauri/src/scheduling.rs` 的 `LastSite::flush`；`src-tauri/src/manager.rs` 的退出 `flush_selection`。
- **现象**：`flush` 先取走 `pending`，写入失败后 `pending` 为空。正常关闭时再次执行 `flush_selection` 不会重试失败的那次写入。
- **影响**：若停止切换后的延迟写入暂时失败，界面虽提示「未保存选择」，正常退出也不能再补写，重开可能回到更早的站点。
- **建议**：保留失败的待写站点，在退出前重试；区分已落盘与待重试，并补真实文件失败场景集成测试。

## 文档已标记的未完成风险

- **单实例与运行时目录核验仍缺失**：未见单实例锁；`Site::save` / `Preferences::save` 使用固定临时文件名；首次联网前尚未核对实际 `UserDataFolder`。启动第二实例或目录异常时可能写入竞态或目录争用，不能视为已通过隔离验收。
- **真实登录、会话保持、150% 系统缩放和 8 小时连续运行未验证**。
- **延迟保存窗口**：350 ms 内强制结束可能回到上次写入的平台，这是已记录取舍；与 R-04 的失败退出缺口分开处理。
- 工作集总和包含共享页重复计数；1.2 GB 目标尚未稳定达成；性能数据仅代表未登录、隐藏测试窗口、独立临时配置。

## 建议顺序

1. 先修 R-01、R-02：直接关系到用户看到错误状态、缺少恢复入口。
2. 再修 R-03：让回归测试真的能失败，才能可靠验证后续修复。
3. 补 R-04，并推进单实例、目录核验、真实登录、150% 缩放与 8 小时稳定性。

**结论**：主要切换、设置、权限与原子保存路径未发现新的越权入口或必现崩溃；以上四点尚未修复，不能把“全部测试通过”理解为所有边界已稳定。
