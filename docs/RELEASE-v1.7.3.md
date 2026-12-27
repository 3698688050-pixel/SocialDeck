# SocialDeck v1.7.3 · Windows x64

2026-12-27 · [下载便携包](https://github.com/3698688050-pixel/SocialDeck/releases/download/v1.7.3/SocialDeck-v1.7.3-win-x64.zip) · [全部附件及校验值](https://github.com/3698688050-pixel/SocialDeck/releases/tag/v1.7.3)

## 更新内容

本版本包含 v1.7.1 之后的全部改动（含原本地 v1.7.2 与 v1.7.3）：

### 1. Gmail 原生深浅色主题同步
- 新增 `src-tauri/src/gmail_theme.rs`，在 `gmail-primary` 模式下为内置 Gmail WebView2 同步原生背景色、`ICoreWebView2Profile::SetPreferredColorScheme` 与 `Emulation.setAutoDarkModeOverride`。
- 监听主题设置读写与系统 `WindowEvent::ThemeChanged`，并在登录重定向完成导航后重新应用，不重载页面、不丢失未发送编辑内容，也不影响其他社交站点。
- 固定深色/浅色覆盖系统设置；选择“跟随系统”时自动随系统主题切换。

### 2. 分屏左右标记、焦点配色与分隔条提示
- **左右栏标记**：分屏模式下，左侧栏对应站点按钮和顶部工具栏显示 `左`/`右`（繁体 `左`/`右`，英文 `L`/`R`）角标，随实际左右位置与交换操作实时更新，切到邮箱或退出分屏时自动隐藏。
- **焦点配色区分**：左栏与右栏使用独立色相区分（深色 `#a69aff` / `#4dd8bd`，浅色 `#6253ce` / `#087f72`），同步应用于侧栏选中胶囊、焦点栏工具栏底色与原生内容框边框，并支持 `forced-colors: active` 高对比度模式。
- **分隔条与百分比提示**：改进分隔条抓手样式；基于容器实际宽度与原生 `420px` 最小栏宽动态计算 `aria-valuemin` / `aria-valuemax` / `aria-valuenow` 与比例文案（如 `55% · 45%`）；悬停、聚焦或拖动时显示实时比例气泡。

## 升级和回退

需要 Windows 10/11 x64 和 Edge WebView2 Runtime，程序未签名。请先保存草稿并完成上传，完全退出旧版，将便携包解压到新目录并运行 `SocialDeck.exe`。设置中应显示 `1.7.3`。本次不变更应用标识、数据库结构或站点隔离方式。保留旧目录，回退时退出新版再打开旧版。请勿同时运行两个版本。

## 验证范围

- **前端构建与单元测试**：`pnpm run build`（`tsc --noEmit && vite build`）通过；`pnpm run test:ui` 通过（11 文件 / 64 项）。覆盖分屏左右角标映射、交换左右位置、切出邮箱与退回单栏清除角标，以及折叠双栏与分隔条比例文案（`src/App.test.tsx`、`src/BrowserDeck.test.tsx`）。
- **原生与窗口测试**：`tests/window.rs` 中两项回归通过（`gmail_follows_the_app_theme_without_reloading` 与 `round04_split_navigation_and_transfers`，2 passed / 0 failed，耗时 25.58s）：
  - `gmail_follows_the_app_theme_without_reloading`：light / dark / system 切换均与外壳一致，编辑框内容保留，其他社交站点不受影响。
  - `round04_split_navigation_and_transfers`：覆盖左右角标、焦点框随交换同步、55% 拖动比例、窄栏折叠与恢复、单栏重试、50 次工作空间/分屏切换、下载/外链钩子及重启恢复。
- **未覆盖项**：真实 Google 登录页面下的深色渲染观感与长期运行、实体输入法、物理跨屏 DPI 切换尚未作为已通过项。
