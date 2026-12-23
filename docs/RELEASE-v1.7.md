# SocialDeck v1.7 · Windows x64

2026-12-23 · 应用内部版本 1.7.0 · [下载便携包](https://github.com/3698688050-pixel/SocialDeck/releases/download/v1.7/SocialDeck-v1.7-win-x64.zip)

## 从 v1.61 升级

保存草稿并等待上传结束，完全退出旧进程。将便携包解压到新目录，直接运行 `SocialDeck.exe`。需要 Windows 10/11 x64 和 Edge WebView2 Runtime。程序未签名。保留原有用户数据目录（`%LOCALAPPDATA%\app.socialdeck.desktop`），不要在两个版本间同时打开同一份数据。

## 本次改动

### 1. 轻量微动效（零新增依赖）
- **共用弹窗入场**：话术编辑/删除、空间管理、语言确认共用 `.dialog-backdrop > .confirm-dialog` 的 `@starting-style` 150 ms `translateY(4px → 0)` 入场动画，首帧文字不透明、遮罩静止。
- **成功状态反馈**：话术、设置与空间状态栏的成功对勾图标新增 100 ms `opacity(0.4 → 1)` 淡入；失败时不显示对勾，筛选恢复不重播动画。
- **侧栏按压反馈**：话术、通知、设置三个工具按钮图标新增 100 ms `scale(0.94)` 按压与释放反馈，禁用或移出按钮无残留缩放。
- **通知确认区试点**：行内确认区 `.nc-dialog` 新增 100 ms `opacity(0.9 → 1)` 淡入，不绑定 5 秒自动刷新逻辑，刷新期间输入值与焦点保持稳定。
- **完整降级**：所有新增动效均限定在 `@media (prefers-reduced-motion: no-preference) and (forced-colors: none)` 且 `.app-frame:not([data-glass='off'])` 下生效。

### 2. UI 布局与交互改进
- **输入法组合输入保护**：为话术对话框 Esc、话术搜索框 Esc、空间管理对话框 Esc 补充 `isComposing` 保护，避免组合输入期间误关弹窗或清空搜索。
- **分屏窄栏与容器查询**：为 `.deck-bar` 启用容器查询，新增 `<=520px` 窄栏规则（隐藏域名与重试文字仅留图标），保持 112/52/10/3px 原生边界。
- **间距与断点统一**：将 `src/rail.css` 中的非 4px 间距统一至 `--space-*`，窄屏断点由 `820px` 调整为 `980px` 以适配 960×640 最小窗口。

### 3. 文档与计划
- 新增 [轻量动效计划书与验证记录](SocialDeck-Motion-Plan.md)。
- 新增 [UI 布局优化计划（Fluent 2 规范与验收）](SocialDeck-UI-Layout-Plan.md)。

## 隐私与安全说明

本仓库及发布附件仅包含干净源码、构建脚本与未包含任何用户数据的便携程序。不包含本地登录信息、Cookie、浏览器配置、API 密钥、令牌、`.env`、日志、测试数据或用户话术。

## 验证情况

- 前端单元测试：`pnpm run test:ui`（11 文件 / 62 用例通过）。
- 前端生产构建：`pnpm run build`（`tsc --noEmit && vite build` 通过）。
- 隔离桌面窗口回归：`pnpm run test:window`（6 passed / 0 failed / 1 ignored）。
- 玻璃过渡专项：`glass_overlay`（1 passed）。
- 隔离 WebView2 动效探针：18 组场景全部通过，759 项断言 0 失败（含深/浅主题、英文/繁体中文、960×640 与 1440×900、DPR 1.5/2 模拟、`reduce` / `forced-colors` / `data-glass=off` 降级）。

**未覆盖项**：实体中文输入法候选窗人工复测、物理高 DPI 显示器缩放、旧版不支持 `@starting-style` 的 WebView2、`liquid-glass` 原生覆盖层专项。
