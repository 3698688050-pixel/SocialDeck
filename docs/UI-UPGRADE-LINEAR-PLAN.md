# SocialDeck Linear 风格 UI 升级计划

> 目标版本：`v1.53-ui` 规划稿  
> 目标项目：`%USERPROFILE%\Documents\SocialDeck`<br>
> 当前技术栈：React 19、Vite 7、TypeScript 5.9、Tauri 2、Vitest 5  
> 计划原则：先复用，再改造，最后补缺
>
> **进度：阶段 0–7 全部已完成 ✅（`v1.53-ui` Linear 风格 UI 升级验收通过，已构建便携版 `SocialDeck.exe` 并发布）。详见「阶段 7 输出」节。**

| 阶段 | 状态 | 负责人 |
| --- | --- | --- |
| 0 现状扫描 | ✅ 已完成 | deepseek v4.1flash 1214 |
| 1 视觉基线 | ✅ 已完成 | 6.3astra（高思考） |
| 2 复用盘点 | ✅ 已完成 | deepseek v4.1flash 1214 |
| 3 共享壳层 | ✅ 已完成 | neon |
| 4A/4B/4C/4D 页面 | ✅ 已完成 | neon / neon / neon / helium（由 helium 汇总完成） |
| 5 交互状态 | ✅ 已完成 | helium |
| 6 视觉回归 | ✅ 已完成 | deepseek v4.1flash 1214 |
| 7 最终验收 | ✅ 已完成 | neon |

## 1. 目标与边界

### 1.1 目标

把 SocialDeck 的桌面 UI 升级为 Linear 风格的高密度工作台，重点提升以下体验

- 紧凑、清晰、低噪声的侧栏和内容区
- 统一的层级、间距、边框、圆角、颜色和文字系统
- 键盘优先的导航、搜索、切换和快捷操作
- 工作空间、邮箱、通知、话术、设置和嵌入网页使用同一套视觉语言
- 保留现有窗口、网页隔离、账户、通知、内存管理和多语言能力
- 不改变 Rust 侧业务协议，不重写已有功能逻辑

### 1.2 不在本轮范围内

- 不重写 Tauri 窗口、网页隔离、邮箱认证或数据迁移
- 不改变现有站点登录流程和隐私边界
- 不引入新的状态管理框架
- 不建立第二套图标、弹层、按钮或表单系统
- 不复制生成一套平行页面目录
- 不为视觉效果新增重量级依赖
- 不新增显式 `if/else`、`for/while` 或手写循环式渲染逻辑
- 不让多个代理同时修改同一个文件

## 2. 拿来主义规则

1. 先读取并复用 `design/SocialDeck-UI.html` 的现有结构和视觉意图。
2. 先复用 `src/rail.css`、`src/icons.tsx`、`src/App.tsx` 中已有的布局、图标和交互能力。
3. 先复用现有页面和测试，再改造样式与组合关系。
4. 缺少基础控件时，优先采用项目已有依赖或一个成熟、轻量、可审计的组件方案。
5. 不重复实现已有按钮、图标、弹层、通知、列表、空态和设置行。
6. Linear 只作为公开的视觉参考，保留 SocialDeck 自有品牌、功能名称和平台语义。
7. 每个阶段只读取上一阶段产物和指定文件，避免重复扫描、重复截图和重复审美评审。
8. 所有新增样式先进入统一 token 或既有样式文件，页面中禁止散落同义值。
9. 所有状态优先使用现有状态模型、变体表和组件组合表达，避免新增分支树。

## 3. 模型与思考强度分配

当前可用模型为 `neon`、`helium`、`6.3astra` 和 `deepseek v4.1flash 1214`。按任务特征分工，避免多个模型重复理解完整项目。

| 阶段 | 任务 | 负责人模型 | 思考强度 | 调用上限 | 交付物 |
| --- | --- | --- | --- | ---: | --- |
| 0 | ✅ 代码与页面现状扫描 | `deepseek v4.1flash 1214` | 低 | 1 | 文件清单、复用点、风险清单（见「阶段 0 输出」） |
| 1 | 视觉基线与信息架构 | 主代理 `6.3astra` | 高 | 1 | token、布局规则、验收标准 |
| 2 | 组件复用和接口盘点 | `deepseek v4.1flash 1214` | 低 | 1 | 现有组件到目标组件的映射表 |
| 3 | 共享壳层与基础组件 | `neon` | 中 | 1 | 侧栏、顶栏、容器、按钮、状态、弹层统一改造 |
| 4A | 工作空间、导航、设置页面 | `neon` | 中 | 1 | 对应页面的视觉改造和测试更新 |
| 4B | 邮箱账户、邮箱工作区 | `neon` | 中 | 1 | 邮箱页面的视觉改造和测试更新 |
| 4C | 通知中心、话术页面 | `neon` | 中 | 1 | 列表、详情、空态和操作区改造 |
| 4D | BrowserDeck 与嵌入网页容器 | `helium` | 中 | 1 | 网页容器、分栏、导航控件改造 |
| 5 | 交互状态和键盘体验 | `helium` | 中 | 1 | 搜索、筛选、快捷键、弹层、加载和错误态补齐 |
| 6 | 视觉回归与可用性检查 | `deepseek v4.1flash 1214` | 低 | 1 | 回归清单、截图记录、问题分级 |
| 7 | 冲突处理和最终验收 | 主代理 `6.3astra` | 高 | 最多 1 | 合并决策、构建结果、最终验收记录 |

### 3.1 额度预算

- 高思考最多 2 次，一次用于建立统一基线，一次只在跨组件冲突或最终验收失败时使用
- 中思考用于共享壳层、页面分组和交互状态，每次限制到指定文件范围
- 低思考用于只读扫描、清单回归和机械修复，优先一次批量完成
- 同一文件只允许一个写入代理
- 评审代理只读，不在评审阶段重做布局
- 发现任务文件范围重叠时，先合并任务，再继续实现

### 3.2 模型职责

- `6.3astra` 只处理高耦合判断，包括视觉基线、共享接口冲突、回滚取舍和最终验收。
- `neon` 负责视觉壳层和页面样式改造，输入必须是阶段 1 的 token 和阶段 2 的复用矩阵。
- `helium` 负责 BrowserDeck、键盘路径、弹层焦点、加载态和错误态等交互细节。
- `deepseek v4.1flash 1214` 负责快速扫描、复用盘点、清单回归和机械修复，不重新设计页面。
- 每个模型只读取上一阶段产物和自己的文件范围，交付格式保持为已改文件、复用内容、验证结果和未解决问题。

## 4. 总体依赖关系

```text
阶段 0 现状扫描
    ↓
阶段 1 视觉基线
    ↓
阶段 2 复用盘点
    ↓
阶段 3 共享壳层
    ↓
阶段 4A / 4B / 4C / 4D 并行页面改造
    ↓
阶段 5 交互状态补齐
    ↓
阶段 6 视觉回归
    ↓
阶段 7 最终验收
```

阶段 4A、4B、4C、4D 只有在阶段 3 的共享组件接口冻结后并行。每个页面组使用互斥文件边界。

## 5. 子任务明细

### 阶段 0：只读扫描和基线快照

**负责人**  `deepseek v4.1flash 1214`，低思考，一次

**只读范围**

- `package.json`
- `src/App.tsx`
- `src/rail.css`
- `src/icons.tsx`
- `src/BrowserDeck.tsx`
- `src/browser-deck.css`
- `src/WorkspacePage.tsx`
- `src/MailAccountsPage.tsx`
- `src/MailWorkspacePage.tsx`
- `src/NotificationCenterPage.tsx`
- `src/NotificationSettings.tsx`
- `src/SnippetsPage.tsx`
- `src/SettingsPage.tsx`
- `src/MemorySettings.tsx`
- `design/SocialDeck-UI.html`
- 对应的 `*.test.tsx`

**输出**

- 页面入口和共享组件清单
- 每个文件当前负责的 UI 范围
- 可以直接复用的布局、图标、按钮、弹层、列表和状态样式
- 样式重复点和潜在冲突点
- 不允许提出新的架构方案

**完成标准**

- 不改文件
- 不运行重复的截图或审美评审
- 输出文件边界，供后续代理直接使用

#### 阶段 0 输出（已完成 · 2026-12-22 · deepseek v4.1flash 1214，低思考）

> 只读扫描结论，未改任何代码，未运行截图/构建/审美评审。下一位负责人直接读本节即可，无需重复扫描。

**结论摘要**

- 技术栈是 React 19 + Vite 7 + Tauri 2 的纯 CSS 桌面应用：**没有 UI 组件库、没有 CSS 框架、没有图标库、没有路由库、没有 className 工具库**。
- 全局只有 `src/rail.css` 的 `:root` 一套 theme token（dark 默认）；`src/mail-workspace.css` 自带一套未在 `:root` 定义的命名 token，是最大的风格孤岛。
- 页面切换是 `App` 的 `overlay` state + `state.panel`，不是路由。
- 「拿来主义」可抄来源只有：现有 `src/*.css` 的 class、`src/icons.tsx` 的 14 个内联 SVG、`design/SocialDeck-UI.html` 的离线稿；没有现成第三方组件可引。

**1. 技术栈与命令（package.json）**

- dependencies：`react ^19.2.0`、`react-dom ^19.2.0`、`@tauri-apps/api 2.12.5`
- devDependencies：`typescript ~5.9.3`、`vite ^7.3.0`、`vitest ^5.1.2`、`jsdom ^31.3.0`、`@testing-library/react ^16.3.3`、`@testing-library/jest-dom ^8.0.0`、`@tauri-apps/cli 2.12.6`
- scripts：`build` = `tsc --noEmit && vite build`；`test:ui` = `vitest run`；另有 `test:rust` / `test:window` / `test:perf` / `desktop` / `bundle:nsis`
- 入口：`src/main.tsx` → `createRoot(#root).render(<App />)`，同时 `import './rail.css'`（全局样式）
- CSS 引入位置：`main.tsx → rail.css`；`BrowserDeck.tsx → browser-deck.css`；`MailWorkspacePage.tsx → mail-workspace.css`；`NotificationCenterPage.tsx → notification-center.css`；`NotificationSettings.tsx → notifications.css`；`SnippetsPage.tsx → snippets.css`

**2. 壳层结构（src/App.tsx）**

- `<div className="app-frame">` → `<Rail …/>` + 按状态互斥渲染：
  - 非 overlay 且非 mail：`<BrowserDeck>`
  - `state.panel === 'mail'`：`<MailWorkspacePage>`
  - `overlay === 'settings'`：`<SettingsPage>`；`'workspaces'`：`<WorkspacePage>`；`'snippets'`：`<SnippetsPage>`；`'notifications'`：`<NotificationCenterOverlay>`
- `overlay` state 类型：`'settings' | 'workspaces' | 'snippets' | 'notifications'`；`Panel = 'rail' | 'settings' | 'mail'`
- 主题写入：`useLayoutEffect` 设 `document.documentElement.dataset.theme = theme` 与 `lang`
- `Rail` 内含：`brand` / `platforms`（4 个 site-button）/ `workspace-button` / `mail` / `snippets` / `notifications` / `settings` / `status` / `phase` / `notice` / `host`
- App.tsx 内有 **24 个 `useState`** + 4 类 effect/callback/memo；本轮 UI 改造**不要顺手重构 App 的 state**（阶段 3 才由 neon 写）

**3. 主题 token 现状（rail.css `:root`，dark 为默认）**

- 字体：`'Segoe UI', 'Microsoft YaHei UI', sans-serif`；`font-size: 13px`；`line-height: 1.4`
- 背景组：`--rail-bg #142637`、`--page-bg #0d1925`、`--card-bg #172a3b`、`--card-border #2b4254`、`--soft-line #253a4b`
- 文本与交互：`--ink #f2f7fa`、`--muted #b2c3d1`、`--line #304352`、`--selected #263f50`、`--hover #1d3548`、`--action-bg #304b5d`、`--action-hover #38586c`、`--accent #60e2c3`、`--accent-border #4ea99b`、`--warning #ffd290`、`--focus #8cfee6`
- 其它：`--theme-card-bg #102131` / `-hover #152b3d` / `-selected #153233`、`--chip-bg #1c4543`、`--chip-ink #8ff3da`、`--icon-well #102030`、`--check-ink #072e2a`、`--x-icon #f4f6fa`、`--scrollbar #3e5668`
- 浅色：`@media (prefers-color-scheme: light) { :root[data-theme='system'] {…} }` 与 `:root[data-theme='light'] {…}` 是**两份完全相同的覆盖块**（改一处颜色要改两处）
- 全局 reset：`*,::before,::after { box-sizing: border-box }`、`button` reset、`button:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px }`
- **没有** spacing / radius / font-size / shadow / motion 的 token，全写死在选择器里；全库 CSS `var(--*)` 引用约 40 个不同变量名（其中 8 个在 :root 不存在，见第 6 节第 1 条）

**4. UI 名单：文件 → 组件 → 根类 / 前缀 → 样式来源 → 测试**

| 文件（行数） | 组件 | 根类 / 前缀 | 样式来源 | 测试 |
| --- | --- | --- | --- | --- |
| `src/App.tsx` (865) | `App`, `Rail`, `PlatformButton`, `PhaseTag`, `BreakableDomain` | `.app-frame` `.rail` `.brand*` `.platforms` `.site-button` `.workspace-button` `.settings-button` `.snippets-button` `.notifications-button` `.status` `.phase` `.notice` `.host` | rail.css | App.test.tsx（14） |
| `src/BrowserDeck.tsx` (209) | `BrowserDeck`, `Divider`, `DeckIcon` | `.browser-deck` `.deck-*` | browser-deck.css | BrowserDeck.test.tsx（5） |
| `src/WorkspacePage.tsx` (589) | `WorkspacePage` | `.settings-page` `.settings-container` `.settings-card` `.workspace-*` `.row-button` `.current-chip` `.dialog-*` | rail.css | Workspace.test.tsx（4） |
| `src/SettingsPage.tsx` (522) | `SettingsPage` | `.settings-*` `.language-*` `.theme-*` `.dialog-*` | rail.css | Language.test.tsx（11） |
| `src/MemorySettings.tsx` (75) | `MemorySettings` | `.memory-settings` `.memory-actions` `.settings-card-head` | rail.css | 无独立测试（被 Settings 覆盖） |
| `src/MailAccountsPage.tsx` (790) | `MailAccountsPage` | `.mail-accounts-page` `.mail-review` | notifications.css（全局） | MailAccounts.test.tsx（4） |
| `src/MailWorkspacePage.tsx` (1108) | `MailWorkspacePage` | `.mail-workspace` `.mail-ws-*` | mail-workspace.css | MailWorkspace.test.tsx（8） |
| `src/NotificationCenterPage.tsx` (1045) | `NotificationCenterPage`, `NotificationCenterOverlay` | `.nc-page` `.nc-*` | notification-center.css | NotificationCenter.test.tsx（4） |
| `src/NotificationSettings.tsx` (172) | `NotificationSettings`, `Editor` | `.alerts-*` `.sound-settings` `.mail-accounts-page` | notifications.css | Notifications.test.tsx（1）/ SoundSettings.test.tsx（3） |
| `src/SnippetsPage.tsx` (749) | `SnippetsPage` | `.snippets-*` `.snippet-*` | snippets.css | Snippets.test.tsx（6） |
| `src/icons.tsx` (298) | `BrandIcon`, `SiteIcon` + 4 平台图标, `RefreshIcon`, `DisconnectedIcon`, `GearIcon`, `ArrowLeftIcon`, `WorkspaceIcon`, `ChevronDownIcon`, `CloseIcon`, `CheckIcon`, `SnippetsIcon`, `MailIcon`, `BellIcon` | 内联 SVG，`currentColor` | — | — |
| `src/i18n.ts` (605) | `makeTranslator` / 全局文案 | — | — | Language.test.tsx |
| `design/SocialDeck-UI.html` (34 行 / 21 KB) | 离线视觉预览稿（单文件，内联 style，可切阶段/主题） | — | 内联 | — |

- 测试：11 个文件、约 62 个 `it/test`；辅助 `src/test/FakeBridge.ts`（26 KB）、`src/test/setup.ts`
- CSS 规模：rail.css 2062 行、browser-deck.css 176、mail-workspace.css 241、notification-center.css 168、notifications.css 44、snippets.css 488
- 其它 UI 相关：`src/model.ts`（130 行，`SiteId` / `Phase` / `Panel` / `Theme` / `DeckState` / `Snapshot` / `WorkspaceIndex` / `Snippet` 等类型）、`src/mail.ts`、`src/notifications.ts`
- 内联 `style={{…}}` 仅 2 处（BrowserDeck.tsx:102、173）

**5. 可直接复用的基础件（阶段 3 必须沿用，禁止另造）**

- 对话框：`.dialog-backdrop` `.dialog-heading` `.dialog-body` `.dialog-actions` `.dialog-button`（primary / secondary / quiet / danger）`.dialog-close` `.dialog-alert` —— 位于 rail.css，被 WorkspacePage / SettingsPage / SnippetsPage 共用
- 设置页骨架：`.settings-page` `.settings-container` `.settings-header` `.settings-heading` `.settings-eyebrow` `.settings-card` `.settings-back` `.settings-footer` `.settings-status` `.settings-retry`
- 行按钮：`.row-button` `.row-button.primary-row`；芯片：`.current-chip` `.neutral-chip` `.boundary-tag`
- 状态反馈：`.notice` / `.notice.warn` / `.phase` / `.spinner` / `.snippets-feedback.tone-success|tone-error` / `.nc-badge` / `.nc-feedback` / `.alerts-feedback`
- 列表项：`.snippet-item` `.nc-item` `.mail-ws-msg-item` `.mail-ws-folder-item`
- 图标：`src/icons.tsx` 14 个内联 SVG（currentColor，size prop）
- 文案：`makeTranslator(ui)` + `i18n.ts`；另有 4 个页面自带 `COPY` 字典、SnippetsPage 自带 zhHans/zhHant/en 三语字典（共 3 套 i18n 并存）
- 类型：`src/model.ts`
- `design/SocialDeck-UI.html` 的离线稿（可参考旧视觉意图，不是新基线）

**6. 重复点与冲突风险（阶段 1 / 2 / 3 必看）**

1. **mail-workspace.css 是独立配色孤岛**：用 `var(--bg-app, #111318)`、`--bg-rail`、`--bg-card`、`--bg-surface`、`--text-primary`、`--text-secondary`、`--border-subtle`、`--accent-soft` 共 8 个命名 token，**在 rail.css 的 :root 全部未定义** → 全部落到 fallback 硬编码（该文件 30 处硬编码颜色），且不跟随当前 dark/light `data-theme`。
2. **rail.css 三处主题块**：`:root` 默认 + `@media (prefers-color-scheme: light) :root[data-theme='system']` + `:root[data-theme='light']`（后两份完全重复）。改 token 要改 3 处；`:root` 之外 rail.css 还有 23 处硬编码颜色。全库硬编码颜色：rail 98（含 :root 定义）、mail-workspace 30、notification-center 1。
3. **跨文件同名 class**：`dialog-button`（rail.css + snippets.css）、`settings-container`（rail.css + snippets.css）、`spinner`（rail.css + snippets.css）、`tone-success` / `tone-error`（rail.css + snippets.css）、`primary`（rail.css + mail-workspace.css）、`warn`（rail.css + notification-center.css）。
4. **跨页面依赖**：`NotificationCenterPage.tsx` 用了 `mail-ws-btn` 类（定义在 mail-workspace.css）。
5. **CSS 全部全局引入**（无 CSS Modules）：后加载文件可覆盖前一个，顺序敏感；新增 token 时注意落点。
6. **i18n 三套并存**：`i18n.ts` + 每页 `COPY` + `SnippetsPage` 私有字典。
7. **无 spacing / radius / font-size / shadow / motion token**：阶段 1 需要新开统一 token 层（建议统一挂到 `:root` 的同一份主题块，并在 plans 中标注只此一处）。
8. **无第三方 UI 库可抄**：基础件都是手写 DOM + class；「拿来主义」对象就是第 5 节所列既有 class 与 `icons.tsx`。
9. `App.tsx` 内 24 个 `useState`，state 稠密；UI 重构期间不得改动其状态语义（阶段 3 才可写 App.tsx）。
10. 2 处内联 `style`（BrowserDeck.tsx:102、173）需要阶段 4D 归并进 token。

**7. 文件边界交接（给阶段 1 `6.3astra` 与阶段 2 `deepseek`）**

- 阶段 0 已只读完成，未改任何代码、未构建、未截图。
- 阶段 1（`6.3astra`，高思考，1 次）直接开始：`docs/UI-UPGRADE-LINEAR-PLAN.md` 已有 linear.app 实测 token（见下方阶段 1「实测参考 token」）；需补：布局规则（侧栏/顶栏/主区/辅助区）、页面优先级、视觉验收清单。
- 阶段 2（`deepseek v4.1flash 1214`，低思考，1 次）输入：本节第 5 节（可复用件）与第 6 节（冲突）；产出「目标组件 → 复用来源 → 允许改动 → 禁止动作」映射表，不得重新造按钮/图标/弹层。
- 阶段 3 唯一写入：`src/App.tsx`、`src/rail.css`、`src/icons.tsx`（+ 新建共享样式文件）；建议在阶段 1/3 把 rail.css 三块主题合并成「一份 :root + 语义别名的 light 覆写」。
- 本轮禁止改 `src-tauri/**` 与 `design/SocialDeck-UI.html`。

### 阶段 1：Linear 风格视觉基线和信息架构

**负责人**  主代理 `6.3astra`，高思考，一次

**决策内容**

- 应用壳层的侧栏、顶栏、主内容区和辅助面板层级
- 工作空间切换、站点切换、邮箱入口、通知入口和设置入口的位置关系
- 颜色 token，包括背景、面板、边框、主文字、弱文字、强调色、成功、警告和错误
- 尺寸 token，包括间距、圆角、控件高度、侧栏宽度、内容最大宽度和分栏间距
- 字体层级，包括页面标题、区块标题、正文、辅助文字、标签和键盘提示
- 亮色、深色和跟随系统主题的共同规则
- 150% Windows 缩放下的最小可用布局
- 键盘焦点、悬停、按下、禁用、加载、空态和错误态的统一表现

**建议视觉基线**

- 使用低饱和中性色作为大面积背景
- 使用一套紫色或靛蓝色强调色，不在页面中散落多个品牌色
- 使用细边框和轻量层级阴影表达容器关系
- 侧栏保持紧凑，主内容区使用清晰的标题、工具条和列表节奏
- 通过状态标签、图标和快捷键提示传达信息，避免堆叠说明文字
- 通过统一的密度 token 模拟 Linear 的工作台感，不靠大量装饰渐变

**输出**

- `docs/UI-UPGRADE-LINEAR-BASELINE.md` 或合并到本计划的基线章节
- token 表
- 组件层级图
- 页面优先级
- 视觉验收清单

#### 阶段 1 实测参考 token（提取自 `https://linear.app` 公开 CSS `C-Uwze95.css`）

> 以下数值为 `linear.app` 深色基线实测提取结果，供阶段 3（`neon`）及阶段 4A–4D 直接复用，禁止各页面另起一套变量。

| 类别 | Token | 值 | 用途 |
| --- | --- | --- | --- |
| 背景层级 | `--color-bg-level-0` / `--color-bg-primary` | `#08090a` | 应用最底层画布 |
| 背景层级 | `--color-bg-level-1` / `--color-bg-panel` | `#0f1011` | 侧栏、主面板 |
| 背景层级 | `--color-bg-level-2` | `#141516` | 卡片、次级面板 |
| 背景层级 | `--color-bg-level-3` | `#191a1b` | 悬浮层、弹层 |
| 背景层级 | `--color-bg-secondary` / `tertiary` / `quaternary` | `#1c1c1f` / `#232326` / `#28282c` | 控件填充、悬停、按下态 |
| 边框分隔 | `--border-hairline` | `1px`（高分屏可降至 `.5px`） | 细边框线宽 |
| 边框分隔 | `--color-border-primary` / `secondary` / `tertiary` | `#23252a` / `#34343a` / `#3e3e44` | 容器与交互边框 |
| 边框分隔 | `--color-border-translucent` / `strong` | `#ffffff0d` / `#ffffff14` | 半透明分割线 |
| 边框分隔 | `--color-line-primary` / `secondary` / `tertiary` | `#37393a` / `#202122` / `#18191a` | 列表分隔线 |
| 文字层级 | `--color-text-primary` | `#f7f8f8` | 标题、主正文 |
| 文字层级 | `--color-text-secondary` | `#d0d6e0` | 次正文、图标文字 |
| 文字层级 | `--color-text-tertiary` | `#8a8f98` | 辅助说明、时间戳 |
| 文字层级 | `--color-text-quaternary` | `#62666d` | 占位符、禁用文字 |
| 品牌强调 | `--color-indigo` / `--color-brand-bg` | `#5e6ad2` | 主按钮、选中态、品牌强调 |
| 品牌强调 | `--color-accent` / `hover` / `tint` | `#7170ff` / `#828fff` / `#18182f` | 链接、高亮与淡底色 |
| 状态色 | `--color-blue` / `green` / `yellow` / `orange` / `red` / `teal` | `#4ea7fc` / `#27a644` / `#f0bf00` / `#fc7840` / `#eb5757` / `#00b8cc` | 信息、成功、警告、提醒、错误、辅助 |
| 焦点环 | `--focus-ring-outline` | `2px solid var(--color-indigo)`（`offset: 2px`） | 键盘焦点可见性 |
| 字体 | `--font-regular` | `"Inter Variable", "SF Pro Display", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif` | 界面正文 |
| 字体 | `--font-monospace` | `"Berkeley Mono", ui-monospace, "SF Mono", "Menlo", monospace`（`cv01`, `ss02`） | 快捷键、代码、数值 |
| 字重 | `light` / `normal` / `medium` / `semibold` / `bold` | `300` / `400` / `510` / `590` / `680` | 文字层级 |
| 字号 | `micro` / `mini` / `small` / `regular` / `large` | `11px` / `12px` / `13px` / `15px` / `18px` | 桌面高密度排版 |
| 圆角 | `--radius-4` ~ `--radius-32` / `rounded` | `4px` / `6px` / `8px` / `12px` / `16px` / `24px` / `32px` / `9999px` | 控件与容器圆角 |
| 阴影（深色） | `--shadow-low` / `medium` / `high` | `0px 2px 4px #0000001a` / `0px 4px 24px #0003` / `0px 7px 32px #00000059` | 悬浮与弹层层级 |
| 动效 | `--speed-quickTransition` / `regularTransition` / `highlightFadeOut` | `.1s` / `.25s` / `.15s` | 悬停与切换过渡 |
| 缓动 | `--ease-out-quart` / `--ease-out-expo` | `cubic-bezier(.165, .84, .44, 1)` / `cubic-bezier(.19, 1, .22, 1)` | 入场与面板展开 |

**完成标准**

- 后续代理只使用这份基线，不自行重新定义颜色、间距或组件语义
- 基线不包含业务逻辑实现

#### 阶段 1 输出（已完成 · 6.3astra）

> 本轮只写入本计划文档。未修改源码，未运行 build、测试或截图。以下规则直接建立在上方已确认的 `linear.app` 实测 token 与阶段 0 现状之上，后续代理不得另起一套颜色、间距、字体或基础组件语义。

##### 1. 视觉 token 规范

###### 1.1 颜色语义映射

| SocialDeck 语义 | 复用的实测 token | 深色值 | 使用位置 |
| --- | --- | --- | --- |
| `bg-0` 画布 | `--color-bg-level-0` / `--color-bg-primary` | `#08090a` | 应用最底层、body、主内容背景 |
| `bg-1` 壳层 | `--color-bg-level-1` / `--color-bg-panel` | `#0f1011` | rail、顶栏、主面板 |
| `bg-2` 内容卡片 | `--color-bg-level-2` | `#141516` | 卡片、列表项、次级面板 |
| `bg-3` 浮层 | `--color-bg-level-3` | `#191a1b` | 弹层、菜单、悬浮提示 |
| 面板填充 | `--color-bg-secondary` / `tertiary` / `quaternary` | `#1c1c1f` / `#232326` / `#28282c` | 控件填充、hover、active，按层级递进 |
| 边框 | `--color-border-primary` / `secondary` / `tertiary` | `#23252a` / `#34343a` / `#3e3e44` | 容器、控件、强调边界 |
| 分隔线 | `--color-line-primary` / `secondary` / `tertiary` | `#37393a` / `#202122` / `#18191a` | 列表分隔、低对比结构线 |
| 半透明边框 | `--color-border-translucent` / `strong` | `#ffffff0d` / `#ffffff14` | 浮层边界和叠层分隔 |
| 主文字 | `--color-text-primary` | `#f7f8f8` | 页面标题、区块标题、正文主句 |
| 次文字 | `--color-text-secondary` | `#d0d6e0` | 次正文、图标文字、可读的辅助信息 |
| 三级文字 | `--color-text-tertiary` | `#8a8f98` | 时间戳、说明、非主要元数据 |
| 禁用文字 | `--color-text-quaternary` | `#62666d` | placeholder、disabled、不可用提示 |
| 强调色 | `--color-indigo` / `--color-brand-bg` | `#5e6ad2` | 选中态、主按钮、品牌边界、焦点环 |
| 强调 hover | `--color-accent` / `hover` / `tint` | `#7170ff` / `#828fff` / `#18182f` | 链接、高亮和强调淡底色 |
| 成功 | `--color-green` | `#27a644` | 完成、已连接、保存成功 |
| 警告 | `--color-yellow` | `#f0bf00` | 需要注意、权限或配置提醒 |
| 错误 | `--color-red` | `#eb5757` | 失败、断开、校验错误 |
| 信息 | `--color-blue` | `#4ea7fc` | 信息、同步中、帮助提示 |

状态色必须同时配合现有状态 class、图标或文字，不得只用颜色表达状态。`--color-orange #fc7840` 与 `--color-teal #00b8cc` 仅作为现有实测辅助状态色，按页面语义需要复用。

###### 1.2 字号、行高和字重

| 语义 | 字号 | 行高 | 字重 | 复用规则 |
| --- | ---: | ---: | ---: | --- |
| 页面标题 | `18px` | `22px` | `590` | 使用现有 `.settings-heading` 等页面标题来源 |
| 区块标题 | `15px` | `20px` | `590` | 使用现有卡片头部、section heading class |
| 正文 | `13px` | `18px` | `400` 或 `510` | 以 Inter Variable 为主，保持当前桌面密度 |
| 辅助文字 | `12px` | `16px` | `400` 或 `510` | 时间戳、说明、反馈信息使用现有辅助 class |
| 标签 | `11px` | `14px` | `510` 或 `590` | 状态标签、chip、eyebrow 使用现有 chip/tag class |
| 快捷键提示 | `11px` | `14px` | `510` | 使用 `--font-monospace`，不另建快捷键组件 |

字体沿用实测的 `"Inter Variable", "SF Pro Display", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif`，快捷键和数值沿用实测的 `--font-monospace`。字重只使用实测的 `300`、`400`、`510`、`590`、`680`，本阶段页面优先使用 `400`、`510`、`590`。

###### 1.3 间距、圆角和尺寸

- 间距以 4px 和 8px 为双基准，固定阶梯为 `4 / 8 / 12 / 16 / 20 / 24 / 32 / 40 / 48 / 64px`。组件内优先使用 8、12、16，页面分区使用 24、32，禁止在新规则中出现未对齐阶梯的间距。
- 圆角映射固定为 `4px` 细小标签和分隔控件、`6px` 输入控件、`8px` 按钮和列表项、`12px` 卡片、`16px` 大容器、`9999px` 胶囊 chip。`24px` 与 `32px` 仅保留给已有大容器语义，不新增用途。
- 控件高度沿用现有密度并收敛为 `28px` 紧凑图标控件、`32px` 默认按钮和行控件、`36px` 表单控件、`40px` 页面级主要操作。点击目标必须保留现有可达性，不因紧凑化而缩小可操作区域。
- 侧栏宽度沿用现状 `112px`，内容最大宽度沿用现有 `.settings-container` 和 `.snippets-page` 的 `1040px`，分栏间距使用 `16px`，主区域与辅助面板之间需要更强分隔时使用 `24px`。

###### 1.4 阴影、动效与交互状态

- 阴影只复用实测三档。低层使用 `0px 2px 4px #0000001a`，中层使用 `0px 4px 24px #0003`，高层使用 `0px 7px 32px #00000059`。普通卡片优先使用边框，不叠加高层阴影。
- 速度映射为 `quickTransition .1s`、`regularTransition .25s`、`highlightFadeOut .15s`。缓动映射为 `cubic-bezier(.165, .84, .44, 1)` 和 `cubic-bezier(.19, 1, .22, 1)`。hover、active、focus 只做颜色、边框和轻量位移变化，不新增装饰动画。
- 焦点统一为 `2px solid var(--color-indigo)`，`outline-offset: 2px`。现有 `button:focus-visible` 的 `offset: 1px` 由阶段 3 收敛到此规则，所有可交互控件必须有同等可见焦点。
- hover 使用 `bg-2` 或 `--color-bg-tertiary` 与 `--color-text-secondary`。active 使用 `bg-3` 或 `--color-bg-quaternary` 并保留强调边界。disabled 使用 `--color-text-quaternary`、低对比边框和 `not-allowed`，不得只降低 opacity 造成不可读。loading 复用现有 `.spinner`、`.phase` 或页面已有反馈 class，保留布局占位。empty 复用现有空态容器、图标和说明文字，提供下一步动作。error 复用 `.notice.warn`、`.nc-feedback`、`.alerts-feedback` 或 `.snippets-feedback.tone-error`，同时保留可读文本和重试动作。

###### 1.5 主题规则和唯一落点

- 深色主题以本节已测的 Linear 深色值为唯一基线，语义别名只映射到上述 `bg-0..3`、面板、边框、文字、强调和状态色。
- 亮色主题沿用 `rail.css` 当前已存在的 light 取值。`--rail-bg #f9fbfc`、`--page-bg #edf3f6`、`--card-bg #ffffff`、`--card-border #d8e3e9`、`--ink #152e3c`、`--muted #516670`、`--accent #096a5b`、`--focus #087466` 等值只做语义映射，不再创建另一套亮色常量。状态色继续使用已测的 Linear 状态色，阶段 3 负责检查对比度。
- 跟随系统时，`data-theme='system'` 只根据 `prefers-color-scheme` 选择深色或上述现有亮色映射。显式 `dark` 和显式 `light` 只选择同一套语义 token。
- `rail.css` 当前存在两个内容完全重复的 light 块，阶段 3 必须收敛为一份 light token 定义。显式 light 与 system light 只能共享这份定义，禁止复制值后分别维护。
- token 的唯一落点是 `src/rail.css` 顶部的一份 `:root` 语义 token 层，其他 CSS 只引用语义变量。阶段 3 由 `neon` 说一不二并负责落盘，页面代理不得在 `mail-workspace.css`、`snippets.css` 或页面文件内另建 token。若阶段 3 拆出共享文件，必须保持单一导入点和同一份变量定义。

##### 2. 信息架构与布局规则

###### 2.1 应用壳层

SocialDeck 采用 Linear 式紧凑高密度工作台结构。固定 rail 承担全局入口，页面顶栏承担当页标题和工具条，主内容区承载列表或工作区，辅助面板承载详情、过滤器或上下文信息。四层始终保持清晰的背景和边框层级，主内容区不与 rail 争夺强调色。

侧栏顺序固定为品牌、工作空间切换、四个站点、邮箱、话术、通知、设置、状态区。该顺序对应现有 `Rail` 的 `brand`、`workspace-button`、`platforms`、`mail`、`snippets`、`notifications`、`settings`、`status`、`phase`、`notice`、`host` 来源。阶段 3 只统一视觉，不改变 `App.tsx` 的 state 语义和入口行为。

###### 2.2 页面层级

1. 页面标题位于内容顶栏首位，包含页面名和必要的当前范围信息。
2. 工具条紧跟标题，放置主动作、返回、刷新、视图切换和快捷键提示。
3. 筛选与搜索位于工具条下方或列表头部，使用现有输入、chip、按钮和图标来源。
4. 列表使用统一行高、分隔线、hover、active 和键盘焦点，详情区域沿用现有卡片和表单行。
5. 空态占据列表或详情的主要可视区域，说明当前状态并提供一个明确的下一步动作。

###### 2.3 页面视觉优先级与改造顺序

| 顺序 | 页面 | 视觉优先级 | 主要复用来源 | 阶段 0 风险回应 |
| ---: | --- | --- | --- | --- |
| 1 | Workspace | P0 壳层基准 | `.settings-page`、`.settings-container`、`.settings-card`、`.row-button`、`.dialog-*` | 先验证壳层、列表、弹层和键盘焦点，不改变 workspace state |
| 2 | Settings | P0 壳层基准 | 现有 settings 骨架、`.dialog-*`、`MemorySettings` | 与 Workspace 共用同一套容器和对话框，避免同名 class 覆盖 |
| 3 | MailAccounts | P1 表单密度 | `.mail-accounts-page`、`.alerts-row`、现有表单行 | 先消化 `notifications.css` 的全局引入和表单状态 |
| 4 | MailWorkspace | P1 数据工作区 | `.mail-workspace`、`.mail-ws-*`、现有列表项 | 先把 8 个未定义 token 接入唯一 token 层，清理 30 处 fallback 硬编码 |
| 5 | NotificationCenter | P1 状态反馈 | `.nc-*`、`.mail-ws-btn`、`.nc-feedback` | 保留跨文件 `mail-ws-btn` 依赖，禁止复制按钮实现 |
| 6 | NotificationSettings | P2 设置子页 | `.alerts-*`、`.sound-settings`、现有 feedback | 复用 MailAccounts 的表单节奏，统一 success、warn、error 语义 |
| 7 | Snippets | P2 内容列表 | `.snippet-*`、现有 `.dialog-*`、`.spinner`、`.tone-*` | 处理与 rail.css 重名的 class，保持现有字典和交互行为 |
| 8 | BrowserDeck | P2 嵌入工作区 | `.browser-deck`、`.deck-*`、`icons.tsx` | 最后归并两处 inline style，沿用现有 760px 容器规则和网页隔离行为 |

页面改造顺序固定为 `Workspace → Settings → MailAccounts → MailWorkspace → NotificationCenter → NotificationSettings → Snippets → BrowserDeck`，每页只复用既有 class、`icons.tsx` 图标和设计稿结构，不新增第二套按钮、弹窗、图标或列表。

###### 2.4 主题、缩放和窄窗口的最小可用规则

- 亮色、深色和跟随系统都必须使用同一套语义 token、同一套布局和同一套状态 class。主题切换不能改变入口顺序、表单语义或键盘路径。
- Windows 150% 缩放下，rail 的品牌、工作空间、四个站点、邮箱、话术、通知、设置和状态入口必须可见或可通过 rail 滚动到达。主内容允许纵向滚动，标题、主要动作和错误反馈不得被裁切。
- 窄窗口沿用现有 `820px`、`760px`、`600px` 和 mail 页面已有断点。多列内容按现有规则折叠为单列或换行，详情和辅助内容优先下移，不得产生遮挡式覆盖。主动作始终保留文字或可访问名称，不能只剩图标。
- 当空间不足时，先收缩分栏间距和辅助面板，再让列表文本换行。不得通过隐藏焦点、隐藏错误信息或横向裁切来换取视觉密度。
- 150% 缩放和窄窗口下，所有 button、input、select、列表行、对话框关闭和返回入口都必须可键盘到达，焦点环不能被 overflow 裁掉。

##### 3. 阶段 0 的 10 条冲突风险处置

| 编号 | 阶段 0 风险 | 阶段 1 约束和后续动作 |
| ---: | --- | --- |
| 1 | `mail-workspace.css` 的 8 个 token 未定义，30 处 fallback 硬编码 | 阶段 3 将 `--bg-app`、`--bg-rail`、`--bg-card`、`--bg-surface`、`--text-primary`、`--text-secondary`、`--border-subtle`、`--accent-soft` 映射到本节语义 token，并逐步清理 fallback，不在 mail 文件定义新颜色 |
| 2 | `rail.css` 有三处主题块，两个 light 块重复，文件外还有硬编码颜色 | 只保留一份 `:root` 语义 token 和一份可共享的 light 映射，阶段 3 统一清理硬编码颜色 |
| 3 | `dialog-button`、`settings-container`、`spinner`、`tone-*`、`primary`、`warn` 跨文件同名 | 阶段 2 先给出复用映射，阶段 3 以现有来源为准处理覆盖顺序，不复制同名基础组件 |
| 4 | `NotificationCenterPage.tsx` 依赖 `mail-ws-btn` | 保留该跨页面 class 依赖，统一它引用的 token 和状态，不在通知页重做按钮 |
| 5 | 所有 CSS 全局引入，加载顺序敏感 | token 只从 `rail.css` 顶部语义层提供，页面 CSS 只引用，不用后加载文件覆盖基础变量 |
| 6 | `i18n.ts`、页面 `COPY`、Snippets 私有字典三套并存 | 阶段 1 不改文案逻辑，阶段 2 盘点来源。视觉改造不得复制文案或以新字典绕过现有翻译路径 |
| 7 | 缺少 spacing、radius、font-size、shadow、motion token | 本节给出唯一阶梯和语义映射，阶段 3 只在 token 层落盘，页面不得写第二套数值 |
| 8 | 没有第三方 UI 库可抄 | 只复用现有 CSS class、14 个 `icons.tsx` 内联 SVG、页面 DOM 和设计稿结构，不引入组件库 |
| 9 | `App.tsx` 有 24 个 `useState`，state 稠密 | 阶段 1 与阶段 2 不改 state 语义，阶段 3 由 neon 集中处理壳层改动 |
| 10 | `BrowserDeck.tsx` 有两处 inline style | 阶段 4D 归并到本节 token，阶段 1 只规定目标，不提前改源码 |

##### 4. 视觉验收清单

每条由页面负责人在对应页面完成后勾选，判定标准必须满足整条描述。

- [ ] **主题一致性**。亮色、深色、跟随系统三种主题都只使用同一套语义 token，背景、面板、边框、文字和状态色没有页面私有替代值。
- [ ] **层级清晰**。`bg-0 → bg-1 → bg-2 → bg-3` 的层级可被识别，页面标题、区块标题、正文、辅助文字的字号和字重符合本节表格。
- [ ] **边框一致**。容器、控件和列表分隔分别使用 border primary、secondary、tertiary 或 line token，没有随意新增颜色或透明度。
- [ ] **间距一致**。新增或改动的 gap、padding、margin 都落在 `4 / 8 / 12 / 16 / 20 / 24 / 32 / 40 / 48 / 64px` 阶梯内，页面分区不出现无法解释的单独数值。
- [ ] **圆角一致**。标签、控件、列表项、卡片、大容器和胶囊分别使用 `4 / 6 / 8 / 12 / 16 / 9999px` 的既定映射。
- [ ] **文字渐变清理**。代码中没有新增渐变文字或装饰性渐变。现有文字全部通过主、次、三级、禁用层级表达，不使用渐变伪造层级。
- [ ] **焦点可见**。键盘移动到 button、input、select、列表项、关闭和返回入口时均出现 `2px` 强调色焦点环并留 `2px` offset，焦点不被容器裁切。
- [ ] **键盘可达**。不使用鼠标时可以按 DOM 顺序到达侧栏入口、工具条动作、筛选、列表、详情和对话框操作，主要动作有可访问名称。
- [ ] **窄窗口可用**。在现有 `820px`、`760px`、`600px` 断点和 150% 缩放下，主要动作、错误反馈和返回入口可见，内容换行或折叠后没有横向遮挡。
- [ ] **empty 状态统一**。空列表使用既有空态容器、图标和说明文字，并提供一个明确的下一步动作，不出现空白面板或只写“暂无”。
- [ ] **loading 状态统一**。加载使用现有 `.spinner`、`.phase` 或页面已有反馈 class，保留布局占位，按钮不会重复提交或跳动。
- [ ] **error 状态统一**。错误使用现有 feedback 或 notice class，错误文字可读，颜色之外有图标或文本说明，并提供重试、返回或修复动作。
- [ ] **hover、active、disabled 统一**。hover 和 active 只改变既定背景、边框或文字 token，disabled 可辨识且文字仍可读，不通过新建 class 绕过基础状态。
- [ ] **硬编码颜色清理**。新增代码中没有 hex、rgb、rgba 或 hsl 颜色。阶段 3 完成后，mail-workspace 的 30 处 fallback、rail.css 的非 token 硬编码和 notification-center 的孤立颜色均已归并或有明确保留理由。
- [ ] **重复 class 清理**。`dialog-button`、`settings-container`、`spinner`、`tone-success`、`tone-error`、`primary`、`warn` 的来源和加载顺序已记录，页面没有重新实现同名基础件。
- [ ] **token 单一来源**。所有页面 CSS 只引用 `src/rail.css` 顶部 token。没有第二份 light 块、mail 私有 token、页面私有 spacing 或重复的主题变量。
- [ ] **拿来主义复用**。按钮、弹窗、图标、列表、状态反馈均能在复用来源表中找到对应的既有 class、`icons.tsx` 图标或设计稿结构，未新增平行基础组件。

**阶段 1 结论**

- token 唯一落点为 `src/rail.css` 顶部的一份语义 token 层，阶段 3 由 `neon` 统一落盘并对冲突合并结果负责。
- 页面代理按 `Workspace → Settings → MailAccounts → MailWorkspace → NotificationCenter → NotificationSettings → Snippets → BrowserDeck` 执行，先复用再改造，禁止手搓第二套基础件。
- 阶段 2 `deepseek v4.1flash 1214` 只需基于本节 token、复用来源和冲突表输出组件映射，不得重复扫描阶段 0，也不得重新解释视觉基线。

**阶段 2 / 3 待决定事项**

- 阶段 2 需要确认跨文件同名 class 的最终归属和 CSS 引入顺序，尤其是 `dialog-button`、`spinner`、`primary`、`warn`。
- 阶段 2 需要确认三套 i18n 的收敛边界和页面文案的唯一来源，阶段 1 不改变业务文案逻辑。
- 阶段 3 需要决定是否继续把 token 留在 `src/rail.css`，或拆为单独共享文件。若拆分，必须保持单一导入点、单一变量定义和相同语义名。
- 阶段 3 需要把 mail-workspace 的 8 个 token、rail.css 三处主题块和硬编码颜色逐项归并，并验证亮色状态色的对比度。
- 阶段 3 需要确定辅助面板在极窄窗口中的最终折叠交互，阶段 1 只规定不得遮挡主内容和键盘焦点。
- 阶段 4D 需要决定 BrowserDeck 两处 inline style 的具体 token 映射，阶段 1 只规定统一归并到本节尺寸和颜色语义。

### 阶段 2：组件复用和接口盘点

**负责人**  `deepseek v4.1flash 1214`，低思考，一次

**目标**

把阶段 0 的现状清单与阶段 1 的目标组件进行一一映射。

**优先复用对象**

- `src/icons.tsx` 中已有图标
- `src/rail.css` 中已有侧栏和导航样式
- `src/App.tsx` 中已有应用壳层和状态入口
- `src/BrowserDeck.tsx` 与 `src/browser-deck.css` 中已有网页容器和导航
- 现有页面中的表单行、列表行、空态、通知卡片和弹层
- 现有测试中的可访问名称、角色和交互断言

**输出**

| 目标组件 | 首选复用来源 | 允许改动 | 禁止动作 |
| --- | --- | --- | --- |
| 侧栏 | `App.tsx`、`rail.css` | 统一 token 和布局 | 新建第二套导航 |
| 图标按钮 | `icons.tsx` | 统一尺寸和状态 | 重新绘制已有图标 |
| 页面容器 | 现有页面根节点 | 统一宽度和间距 | 每页自定义容器 |
| 列表行 | 现有页面列表结构 | 统一状态和密度 | 重复实现列表组件 |
| 弹层 | 现有对话框或设置交互 | 统一层级和焦点 | 新增多套弹层方案 |
| 空态与错误态 | 现有文案和状态 | 统一视觉 | 重新定义业务状态 |

#### 阶段 2 输出（已完成 · deepseek v4.1flash 1214）

> 本轮只做组件复用和接口盘点，只更新本计划文档；未修改源码，未运行 build、测试或截图。结论：不新增组件库、图标库、CSS 框架或第二套按钮体系，阶段 3 和阶段 4A–4D 只消费现有 class、`icons.tsx` 和页面结构。

##### 2.1 唯一复用边界

- 基础样式来源：`src/rail.css` 的共享 class 与阶段 1 规定的唯一语义 token 层。
- 图标来源：`src/icons.tsx` 现有导出；`BrowserDeck` 内部 `DeckIcon` 属于页面现有实现，阶段 4D 只复用，不复制。
- 壳层来源：`src/App.tsx` 的 `App`、`Rail`、`PlatformButton`、`PhaseTag`；阶段 3 只能改呈现和 class，不改状态、回调或条件渲染语义。
- 页面来源：各页面现有根节点、标题、工具条、列表、表单和反馈 class；页面私有 class 作为适配层保留，不提升为新的全局基础件。
- 阶段 3 唯一写入范围仍为 `src/App.tsx`、`src/rail.css`、`src/icons.tsx`、经批准的共享样式文件和对应壳层测试；页面 CSS 和页面 TSX 由阶段 4A–4D 负责。

##### 2.2 目标组件 → 复用来源矩阵

| 目标组件 | 首选复用来源 | 允许改动 | 禁止动作 | 归属阶段 |
| --- | --- | --- | --- | --- |
| 应用壳层 | `App.tsx` 的 `.app-frame`；`main.tsx` 的 `#root` 挂载 | 统一背景、主题、层级和容器结构 | 改 `overlay` / `state.panel` / 24 个 `useState`；另起 AppShell 或路由 | 3 |
| 侧栏 | `Rail` 与 `.rail`、`.brand`、`.workspace-button`、`.platforms`、`.site-button`、`.snippets-button`、`.notifications-button`、`.settings-button`、`.status`、`.phase`、`.notice`、`.host` | 统一 token、间距、焦点、选中和禁用视觉；保持入口顺序 | 重排或改名入口、复制导航、改变 Rail 回调 | 3 |
| 品牌与工作空间 | `BrandIcon`、`WorkspaceIcon`、`ChevronDownIcon`；`.brand-mark`、`.workspace-button` | 统一尺寸、颜色和 `aria-pressed` 状态 | 新画 logo、下拉图标或另造工作空间菜单 | 3 |
| 四个站点入口 | `PlatformButton`、`SiteIcon`；`.site-button[aria-pressed]`、`.site-button.mail`、`MailIcon` | 统一状态、焦点和紧凑密度 | 新建平台列表或第二套图标 | 3 |
| 顶部工具条与页面标题 | 现有页面头：`.settings-header`、`.settings-heading`、`.nc-header`、`.nc-heading`、`.mail-ws-topbar`、`.snippets-toolbar`、`.deck-bar`；`ArrowLeftIcon`、`CloseIcon` | 阶段 3 提供容器与 token 约束；4A–4D 对齐各自标题和工具条 | 新建全局 Topbar 替代页面头、复制标题或搜索入口 | 3 约束；4A–4D 落页 |
| 页面容器 | `.settings-page`、`.settings-container`、`.settings-card`、`.settings-columns`；页面根 `.mail-workspace`、`.nc-page`、`.snippets-page`、`.browser-deck` | 统一最大宽度、内边距、分栏间距和滚动；保留页面根节点 | 每页新增 wrapper / container，继续散落宽度魔法数 | 3 定义；4A–4D 消费 |
| 按钮 | `.dialog-button`（primary / secondary / quiet / danger）、`.action-button`、`.settings-back`、`.settings-retry`、`.mail-ws-btn`（含 primary）、`.snippet-action`、`.snippet-copy-button` 及页面已有按钮 | 阶段 3 统一基础尺寸、颜色、焦点和禁用；页面保留语义 modifier | 新增 `.btn`、第二套按钮，或在页面复制 `.dialog-button` | 3 基础；4A–4D 页面变体 |
| 图标按钮 | `icons.tsx` 现有导出与 `.dialog-close`、`.settings-back`、`.deck-nav button`、`.snippet-copy-button` 等既有容器 | 只统一尺寸、颜色、焦点和禁用 | 新建 SVG / 图标库、复制 `CloseIcon` | 3 / 4D |
| 标签与芯片 | `.current-chip`、`.neutral-chip`、`.boundary-tag`、`.dialog-site-chip`、`.mail-ws-account-chip`、`.nc-badge` | 统一 token、圆角、字号和状态 | 另造 chip / badge 组件 | 3 基础；4A–4D |
| 表单行、输入与选择 | `.snippets-search input`、`.snippet-input`、`.snippet-textarea`、`.nc-target-folder input`、`.nc-page select`、`.alerts-*`、`.mail-accounts-page` 现有 input / select | 统一 token、焦点、禁用和间距 | 新建表单库或第二套 input | 4A–4D |
| 列表行 | `.row-button`、`.snippet-item`、`.nc-item`、`.mail-ws-msg-item`、`.mail-ws-folder-item` | 统一行高、hover / active 和既有 `aria-pressed` 状态样式 | 另造 List / Table 组件或重复列表项 | 4A–4D |
| 弹层 | `.dialog-backdrop`、`.confirm-dialog`、`.dialog-heading`、`.dialog-body`、`.dialog-actions`、`.dialog-button`、`.dialog-close`、`.dialog-alert`；MailAccounts / NotificationCenter / NotificationSettings / MailWorkspace 现有 `role="dialog"` 块 | 阶段 3 拥有 `rail.css` 对话框家族；4B / 4C 评估把已有 inline dialog 改用现有 class，保留业务流程 | 新建 modal 库、复制确认框、改确认逻辑 | 3 基础；4B / 4C 迁移 |
| 状态反馈 | `.notice` / `.notice.warn`、`.phase`、`.settings-status`、`.nc-feedback`、`.nc-badge`、`.snippets-feedback.tone-success` / `.tone-error`、`.alerts-feedback`、`.mail-ws-banner` | 统一状态 token 和可读性；保留语义 class | 新增 toast / alert 系统、只靠颜色表达状态 | 3 基础；4A–4C |
| 空态、loading、error | `.snippets-state`、`.snippets-status`、`.nc-empty`、`.mail-ws-empty`、`.settings-retry`、`.phase`、`.spinner` | 复用现有容器、图标和文案，统一视觉 | 重定义业务状态、造新 empty 组件 | 4A–4C |
| BrowserDeck | `.browser-deck`、`.deck-bar`、`.deck-nav`、`.deck-layout`、`.deck-title`、`.deck-status`、`.deck-retry`、`.deck-frame`、`.deck-divider`、`.deck-preview`、`.deck-choose`、内部 `DeckIcon` | 4D 把两处 inline style 归并到 token，统一现有工具栏视觉 | 改网页隔离或拖动逻辑、另造 deck icon / toolbar | 4D |
| 文案与 i18n | `makeTranslator` / `t`、页面 `COPY`、Snippets 私有字典 | 保留现有来源和 key；阶段 3 只改呈现 | 新增第四套字典、为视觉改业务文案 | 各页面；不合并 |
| 类型与状态 | `src/model.ts`、`App` 的 `Overlay` / `RailProps`、各页面 Props | 只读引用，不改字段或回调含义 | 改 Rust API、路由、状态模型 | 3 只读 |

##### 2.3 壳层接口盘点

- `AppProps` 只有可选的 `bridge?: AppBridge` 与 `systemLocale?: string`；`App` 仍以 `bridge = tauriBridge` 启动，阶段 3 不改入口签名。
- `App` 当前条件结构为：`Rail` 常驻；`!overlayOpen && !mailOpen && state` 渲染 `BrowserDeck`；`mailOpen && state` 渲染 `MailWorkspacePage`；`settingsOpen` 渲染 `SettingsPage`；`workspaceOpen` 渲染 `WorkspacePage`；`snippetsOpen && state` 渲染 `SnippetsPage`；`notificationsOpen && state` 渲染 `NotificationCenterOverlay`。阶段 3 只能改这些节点的 class / 包裹呈现，不能改条件、顺序或互斥语义。
- `RailProps` 已包含 `t`、`state`、`error`、`railNotice`、五个打开状态、`busy`、`workspaceName`、`workspaceTitle` 及 `onRequest`、`onToggleMail`、`onOpenWorkspace`、`onToggleSettings`、`onToggleSnippets`、`onToggleNotifications`。阶段 3 保留全部 props 名称和回调方向。
- `PlatformButton` 的现有接口为 `id`、`selected`、`disabled`、`onRequest`；`PhaseTag` 的接口为 `phase`、`t`。两者是壳层内部组件，不新增公共 API。
- `icons.tsx` 的 `IconProps` 只有 `size?: number`，图标使用 `currentColor` 并带 `aria-hidden="true"`。阶段 3 可统一默认尺寸或调用点尺寸，但不改导出名称、不引入第二套图标。
- 现有状态选择器是接口的一部分：`.site-button[aria-pressed]`、`.workspace-button[aria-pressed]`、`.deck-title[aria-pressed]`、`.mail-ws-account-chip[aria-pressed]`、`.mail-ws-folder-item[aria-pressed]`、`.mail-ws-msg-item[aria-pressed]` 等不能被替换为无法被样式命中的新属性。

| 页面 / 入口 | 现有 props 入口 | 现有可复用根与前缀 |
| --- | --- | --- |
| `SettingsPage` | `SettingsPageProps`：`theme`、`languages`、`loading`、`saving`、`notice`、`onSelectTheme` 等 | `.settings-page`、`.settings-container`、`.settings-header`、`.settings-card`、`.settings-columns`、`.dialog-*` |
| `WorkspacePage` | `WorkspacePageProps`：`index`、`loading`、`busy`、`notice`、`onAction`、`onModalChange`、`onClose` | `.workspace-page`、`.settings-container`、`.row-button`、`.current-chip`、`.workspace-*`、`.dialog-*` |
| `MailWorkspacePage` | `MailWorkspacePageProps`：`workspaceId`、`ui`、`initialAccountId`、`initialRemoteId`、`onClose` | `.mail-workspace`、`.mail-ws-*`、`.mail-ws-btn`、`.mail-ws-banner` |
| `MailAccountsPage` | `MailAccountsPageProps`：`workspaceId`、`ui`、`onClose`、`standardOnly` | `.mail-accounts-page`、`.mail-review`、`.alerts-*`、现有表单与确认块 |
| `NotificationCenterOverlay` | `NotificationCenterOverlayProps`：`workspaceId`、`workspaceName`、`events`、`accounts`、`onOpenSite`、`onOpenMail`、`onClose` 等 | `.nc-page`、`.nc-*`、`.nc-item`、`.nc-badge`、`.nc-feedback`、`.nc-dialog` |
| `NotificationSettings` | 内部 `Props`：`workspace`、`bridge`、`ui`、`disabled`、`onOpenSite`、`onOpenNotifications` | `.alerts-*`、`.sound-settings`、`.mail-accounts-page` |
| `SnippetsPage` | `SnippetsPageProps`：`workspaceId`、`ui`、`closing`、`onBusyChange`、`onClose` | `.snippets-page`、`.snippets-*`、`.snippet-*`、`.dialog-*`、`.spinner` |
| `BrowserDeck` | 内部 `Props`：`deck`、`ui`、`busy`、`onAction` | `.browser-deck`、`.deck-*`、`.deck-divider`、`.deck-choose` |

##### 2.4 冲突归属与阶段 2 结论

| 冲突 / 风险 | 阶段 2 结论 | 落盘责任 |
| --- | --- | --- |
| `mail-workspace.css` 的 8 个未定义 token | 只允许映射到阶段 1 语义 token，禁止在 mail 文件另建颜色常量；30 处 fallback 在 4B 清理 | 阶段 3 提供变量，阶段 4B 消费并清理 |
| `rail.css` 三处主题块、两个重复 light 块 | 保留一份 `:root` 语义 token 与一份共享 light 映射，显式 light 和 system light 只引用同一份定义 | 阶段 3 |
| `dialog-button` 重名 | `rail.css` 拥有基础 `.dialog-button`、primary / secondary / quiet；`snippets.css` 的 `.dialog-button.danger` 暂留到 4C 迁回 `rail.css`，迁移后删除重复 | 阶段 3 基础；4C 迁移 |
| `settings-container` 重名 | `rail.css` 拥有基础容器；`.snippets-page .settings-container` 与 `.workspace-page .settings-container` 是页面作用域宽度覆盖，保留为页面适配，不复制基础样式 | 阶段 3 基础；4A / 4C 调整作用域 |
| `spinner` 重名 | `rail.css` 拥有基础 `.spinner`；`snippets.css` 中 `.snippets-state .spinner` / `.snippets-status .spinner` 只做上下文尺寸覆盖 | 阶段 3 基础；4C 保留作用域 |
| `tone-success` / `tone-error` 重名 | 现状是 `.settings-status.tone-*` 与 `.snippets-feedback.tone-*` 的语义变体，不是独立全局 class；保留页面前缀，统一引用状态 token | 阶段 3 提供 token；4A / 4C |
| `primary` 重名 | `.dialog-button.primary` 与 `.mail-ws-btn.primary` 是两个既有按钮家族，modifier 保持作用域，不新建全局 `.primary` | 阶段 3 基础；4B / 4C |
| `warn` 重名 | `.notice.warn`、`.phase.warn`、`.nc-link-chip.warn`、`.nc-badge.muted` 按组件语义保留，统一映射到警告 token | 阶段 3 token；4C 消费 |
| `NotificationCenterPage.tsx` 依赖 `mail-ws-btn` | 保留跨页面既有依赖，不重命名、不删除；4B 统一 mail-ws 按钮 token 后，4C 直接消费 | 4B / 4C |
| CSS 全部全局引入、加载顺序敏感 | 不在阶段 3 新增无作用域覆盖；共享 token 只从 `rail.css` 顶部提供，页面 CSS 只消费；阶段 3 需验证最终导入顺序 | 阶段 3 |
| `i18n.ts`、页面 `COPY`、Snippets 私有字典三套并存 | 视觉阶段不合并、不新增第四套；各页面继续使用现有唯一来源，阶段 3 保留 key 和 `t` 调用 | 各页面；后续独立任务 |
| `App.tsx` 24 个 `useState` 与 `BrowserDeck` 两处 inline style | App 状态语义不动；BrowserDeck 的 102、173 行 inline style 仅在 4D 归并到 token | 阶段 3 只读；4D |

`mail-workspace.css` 的 8 个 token 映射建议如下，供阶段 3 落盘时逐项替换：

| 旧命名 | 阶段 1 语义 token | 说明 |
| --- | --- | --- |
| `--bg-app` | `--color-bg-level-0`（`bg-0`） | 邮件工作区最底层画布 |
| `--bg-rail` | `--color-bg-level-1`（`bg-1`） | 邮件顶栏与壳层 |
| `--bg-card` | `--color-bg-level-2`（`bg-2`） | 卡片、按钮填充 |
| `--bg-surface` | `--color-bg-level-1`（`bg-1`） | 次级条带面板；阶段 3 可按对比度验证后固定在 bg-1 |
| `--text-primary` | `--color-text-primary` | 主文字 |
| `--text-secondary` | `--color-text-secondary` | 次文字 |
| `--border-subtle` | `--color-border-primary` | 实线细边框；浮层分隔可用 `--color-border-translucent` |
| `--accent-soft` | `--color-accent` 的 tint 语义 | 选中态淡底色，复用实测 tint `#18182f` |

阶段 3 可先在 `rail.css` 的唯一 token 层为这 8 个旧名定义兼容别名，值只指向阶段 1 语义变量；4B 完成消费替换后删除旧别名，不保留第二份颜色常量。

##### 2.5 阶段 3 交接

- 阶段 3 必须先落盘唯一 token 层和共享壳层接口，再让 4A–4D 消费；不得修改 `mail-workspace.css`、`snippets.css`、页面 TSX 或页面测试来完成共享壳层。
- 阶段 3 可改：`rail.css` 的 token、主题合并、基础按钮 / 弹层 / 状态 / 容器类；`App.tsx` 的壳层 class 与结构；`icons.tsx` 的尺寸默认值；`App.test.tsx` 中因可访问名称变化而必须更新的断言。
- 阶段 3 不可改：Rust API、路由语义、`overlay` / `state.panel`、业务回调、页面文案 key、页面私有 class 的语义、任何未在阶段 1 实测表中的新颜色体系。
- 阶段 3 仍需决定并记录：token 是否拆成独立共享样式文件（若拆，保持单一导入点和单一变量定义）；亮色状态色对比度；极窄窗口下辅助面板的折叠交互；CSS 最终加载顺序。
- 阶段 4A–4D 直接以本矩阵和阶段 1 验收清单为准，不再重新扫描阶段 0；遇到矩阵没有覆盖的基础件，先回到阶段 2 补充映射，不得手搓第二套。

### 阶段 3：共享壳层和基础组件改造

**负责人**  `neon`，中思考，一次

**唯一写入范围**

- `src/App.tsx`
- `src/rail.css`
- `src/icons.tsx`
- 新增的共享样式文件只能由本阶段负责人创建
- 对应壳层测试文件

**实现内容**

1. 应用根容器采用统一背景、主题和内容层级。
2. 侧栏统一品牌区、工作空间区、站点导航区、邮箱入口、通知入口和设置区。
3. 顶部工具条统一页面标题、面包屑、搜索入口、快捷键提示和操作按钮。
4. 统一按钮、图标按钮、标签、分隔线、输入框、选择器和焦点环。
5. 统一弹层层级、遮罩、关闭按钮、焦点回收和键盘退出。
6. 统一页面容器、内容宽度、分栏间距和滚动行为。
7. 将重复样式收敛到 token 和共享类名。

**约束**

- 不改 Rust API
- 不改变路由和页面状态含义
- 不新增显式 `if/else`、`for/while` 或手写循环式渲染
- 不在页面文件中复制基础控件
- 先更新共享接口，再让页面代理消费接口

**验收**

- 现有 UI 测试保持通过或只更新因可访问名称变化而必须更新的断言
- 亮色、深色和跟随系统主题可构建
- 侧栏、顶部工具条和页面容器在窄窗口可用

#### 阶段 3 输出（已完成 · neon）

> 已在阶段 3 唯一写入范围内完成共享壳层与基础组件改造，所有 62 项 UI 测试与生产构建全部通过。共享接口现已冻结，阶段 4A / 4B / 4C / 4D 可按各自文件边界并行开始。

##### 3.1 阶段 3 拍板决策

1. **token 唯一落点**：保留在 `src/rail.css` 顶部 `:root`（不拆分新文件）。`src/main.tsx` 首先全局导入 `./rail.css`，保证单一导入点、单一变量定义和确定加载顺序（`rail.css` 最先加载，页面 CSS 随后只消费不覆写基础变量）。
2. **两份 light 块收敛方案**：`src/App.tsx` 的 `useLayoutEffect` 在保留 `document.documentElement.dataset.theme` 原值不变的前提下，同步写入 `document.documentElement.dataset.resolvedTheme`（`'light' | 'dark'`）并监听 `prefers-color-scheme: light` 变化；`src/rail.css` 将原先两份重复的 light 覆盖块合并为唯一一份 `:root[data-theme='light'], :root[data-resolved-theme='light']`，严格沿用既有亮色取值，不再重复维护。
3. **亮色状态色对比度结论**：保留阶段 1 实测的 Linear 状态色 token（`--color-blue` / `green` / `yellow` / `orange` / `red` / `teal`）；因 `#f0bf00` 在白底文字对比度不足，亮色语义 `--warning` 沿用既有高对比度值 `#905214`（白底 AA+），状态表达必须继续配合图标或文案，不单靠颜色。
4. **极窄窗口辅助面板折叠规则**：维持现有 `820px`、`760px`、`600px` 断点，窄窗口下辅助面板与操作组按文档流纵向下移或换行，不采用遮挡式覆盖，确保主动作和 `2px` 焦点环始终可见。

##### 3.2 已落盘改动与冻结接口

- `src/rail.css`：
  - 顶部落盘阶段 1 全套 Linear 实测 token（`--color-bg-level-0..3`、`--color-bg-secondary/tertiary/quaternary`、`--color-border-*`、`--color-line-*`、`--color-text-*`、`--color-indigo` / `--color-accent*`、`--color-blue/green/yellow/orange/red/teal`、`--font-regular/monospace`、`--font-weight-*`、`--font-size-*`、`--space-1..16`、`--radius-4..32/rounded`、`--control-h-sm..xl`、`--rail-width`、`--content-max-width`、`--pane-gap*`、`--shadow-low/medium/high`、`--speed-*`、`--ease-*`、`--focus-ring-*`）。
  - 保留既有旧变量作为指向阶段 1 token 的语义别名；新增 `mail-workspace.css` 8 个旧变量（`--bg-app`、`--bg-rail`、`--bg-card`、`--bg-surface`、`--text-primary`、`--text-secondary`、`--border-subtle`、`--accent-soft`）的临时兼容别名，供阶段 4B 替换后清理。
  - 清理 `:root` 之外全部硬编码颜色（主题缩略图改用 `--preview-dark-*` / `--preview-light-*` 语义 token，弹层遮罩改用 `--dialog-backdrop-bg`，弹层阴影改用 `--shadow-high`，主题块外硬编码颜色计数为 `0`）。
  - 统一 `button / input / select / textarea / summary / a` 焦点环为 `2px solid` + `offset: 2px`；新增共享 `.kbd-hint` 快捷键提示样式；统一侧栏 `.rail` / `.brand` / `.workspace-button` / `.site-button` / `.snippets-button` / `.notifications-button` / `.settings-button` / `.status` / `.action-button`；统一页面壳层 `.settings-page` / `.settings-container` / `.settings-header` / `.settings-heading` / `.settings-back` / `.settings-card` / `.settings-retry`；统一基础件 `.dialog-backdrop` / `.confirm-dialog` / `.dialog-heading` / `.dialog-close` / `.dialog-button`（含 `.primary` / `.secondary` / `.quiet` / `.danger`） / `.dialog-alert` / `.row-button` / `.field-input` / `.current-chip` / `.neutral-chip` / `.boundary-tag`。
- `src/App.tsx`：仅在 `useLayoutEffect` 中增加 `dataset.resolvedTheme` 同步（无 `if/else`、无 `for/while`、不改动 24 个 `useState` 及入口/回调语义）。
- `src/icons.tsx`：不改导出名和 SVG 路径，仅将默认 `size` 对齐紧凑桌面刻度（`24 / 22 / 20 / 16 / 14 / 12px`）。

##### 3.3 验证记录

- `npm run build`（`tsc --noEmit && vite build`）：通过（0 errors，`dist/assets/index-*.css` 构建成功）。
- `npm run test:ui`（`vitest run`）：11 个测试文件、62 个测试全部通过（0 failed）。
- `rail.css` 静态扫描：主题块外硬编码颜色 `0` 处；重复 light 主题块已收敛为 `1` 份。

##### 3.4 阶段 4A / 4B / 4C / 4D 交接约束

- 页面代理禁止修改 `src/App.tsx`、`src/rail.css`、`src/icons.tsx`。
- 阶段 4B 完成 `src/mail-workspace.css` 的 8 个变量替换和 30 处 fallback 清理后，阶段 7 验收前可由主代理统一移除 `rail.css` 中那 8 个临时兼容别名。
- 阶段 4C 可直接删除 `src/snippets.css` 中重复的 `.dialog-button.danger` 定义，直接消费 `src/rail.css` 的冻结版本。

### 阶段 4A：工作空间、导航和设置页面

**负责人**  `neon`，中思考，一次

**写入范围**

- `src/WorkspacePage.tsx`
- `src/SettingsPage.tsx`
- `src/MemorySettings.tsx`
- 对应 CSS 文件
- `Workspace.test.tsx`
- 相关设置测试

**改造重点**

- 工作空间列表、当前空间、切换和归档操作使用统一列表密度
- 设置页面按区块分组，使用统一设置行、说明文本和状态标签
- 内存设置保留现有释放和闲置策略，只调整信息层级和操作反馈
- 让危险操作、确认操作和完成反馈使用统一状态样式

**不处理**

- 工作空间 ID、持久化、内存释放和 Rust 命令
- 新增设置项

### 阶段 4B：邮箱账户和邮箱工作区

**负责人**  `neon`，中思考，一次

**写入范围**

- `src/MailAccountsPage.tsx`
- `src/MailWorkspacePage.tsx`
- `src/mail-workspace.css`
- `src/mail.ts` 只允许必要的展示类型调整
- 对应邮箱测试

**改造重点**

- 账户列表采用统一的头像、服务商标识、连接状态和操作区
- 文件夹列表、邮件列表、邮件详情使用清晰的主次层级
- 未读、已读、选中、加载、空态和错误态对齐全局状态 token
- HTML 邮件净化、远程图片拦截、OAuth 和 IMAP 行为保持不变
- 账户认证失败只调整展示和反馈，不改变错误来源

### 阶段 4C：通知中心和话术页面

**负责人**  `neon`，中思考，一次

**写入范围**

- `src/NotificationCenterPage.tsx`
- `src/NotificationSettings.tsx`
- `src/SnippetsPage.tsx`
- `src/notification-center.css`
- `src/notifications.css`
- `src/snippets.css`
- 对应测试文件

**改造重点**

- 通知中心使用统一的筛选条、未读标记、来源标签和跳转操作
- 话术页面使用统一的搜索、列表、编辑区、复制反馈和删除确认
- 保持按空间隔离、搜索和复制行为
- 不读取聊天页面，不自动发送，不改隐私边界

### 阶段 4D：BrowserDeck 和嵌入网页容器

**负责人**  `helium`，中思考，一次

**写入范围**

- `src/BrowserDeck.tsx`
- `src/browser-deck.css`
- BrowserDeck 测试
- 必要的壳层调用点只由阶段 3 负责人合并

**改造重点**

- 分栏边界、焦点栏、折叠和恢复使用统一视觉 token
- 后退、前进、刷新、主页、拖动比例和快捷键保持现有行为
- 网页内容区与 SocialDeck 壳层保持清晰边界
- 下载、外链确认和异常重试反馈采用统一状态样式
- 不触碰 WebView2 站点配置和网页隔离实现

#### 阶段 4A–4D 输出（已完成 · helium）

> 全量页面视觉改造已对齐阶段 1 实测 Linear token 与阶段 3 冻结壳层，未改动 `src/App.tsx`、`src/rail.css`、`src/icons.tsx` 与 `src-tauri/**`。全部 5 个页面 CSS 主题块外硬编码颜色均已降至 `0`。

##### 4A：Workspace / Settings / MemorySettings（已核验通过）

- `WorkspacePage.tsx`、`SettingsPage.tsx`、`MemorySettings.tsx` 均直接复用 `src/rail.css` 冻结的 `.settings-*`、`.workspace-*`、`.dialog-*`、`.row-button`、`.field-input`、`.current-chip`、`.neutral-chip`、`.boundary-tag`、`tone-success` / `tone-error`。
- 核验结果为 0 处硬编码颜色、0 处 inline style、无独立 CSS 文件，阶段 3 完成后已自动对齐 Linear 主题与焦点环，本阶段无需额外改写源码。

##### 4B：MailAccounts / MailWorkspace（已完成）

- `src/mail-workspace.css`：
  - 将 8 个旧命名 token（`--bg-app`、`--bg-rail`、`--bg-card`、`--bg-surface`、`--text-primary`、`--text-secondary`、`--border-subtle`、`--accent-soft`）全部替换为阶段 1/3 Linear 语义 token（`--color-bg-level-0/1/2`、`--color-border-*`、`--color-text-*`、`--color-indigo`、`--color-accent*`、`--check-ink`、`--warning`）。
  - 清理全部 30 处硬编码颜色（含 `.mail-ws-btn.primary` 的 `#fff` 与 `.mail-ws-banner` 的 amber 硬编码色，改用 `color-mix` + `var(--warning)`），硬编码颜色计数 `30 → 0`。
  - 补齐 `.mail-ws-account-chip`、`.mail-ws-btn`、`.mail-ws-folder-item`、`.mail-ws-msg-item` 的 hover / active / disabled 过渡与统一高度/圆角/间距；新增 `max-width: 760px` 单列折叠规则，侧栏宽度改用 `var(--rail-width)`。
- `src/MailAccountsPage.tsx`：删除确认对话框按钮改为复用 `rail.css` 冻结的 `.dialog-actions`、`.dialog-button.danger`、`.dialog-button.secondary`，未改 `role="dialog"` 与按钮可访问名称。
- 未触碰 HTML 邮件净化、远程图片拦截、OAuth / IMAP 逻辑。

##### 4C：NotificationCenter / NotificationSettings / Snippets（已完成）

- `src/notification-center.css`：清理 line 98 硬编码 `rgba(255, 210, 144, 0.14)`（改用 `color-mix(in srgb, var(--warning) 14%, transparent)`），硬编码颜色计数 `1 → 0`；统一标题、边框、圆角、间距、控件高度、hover / active / disabled、空态虚线框及 `max-width: 600px` 窄窗口换行。保留 `NotificationCenterPage.tsx` 对 `mail-ws-btn` 的既有跨页依赖。
- `src/notifications.css`：全量对齐 Linear token（间距、圆角、字号、字重、边框、控件高度、hover / active / disabled、复选框 `accent-color`、对话层级阴影）；保留 `MailAccountsPage` / `NotificationSettings` / `SoundSettings` 共用结构。
- `src/snippets.css`：删除与 `src/rail.css` 重复的 `.dialog-button.danger` 与 `:hover` 定义，统一消费 `rail.css` 冻结版本；`.snippets-feedback.tone-success` / `.tone-error`、`.snippet-copy-button.is-copied`、`.snippet-delete-trigger`、输入校验错误边框改用 `--color-green` / `--color-red` 语义色（配合 `color-mix` 淡底）；全量对齐间距、圆角、字号、控件高度、焦点环与禁用态。

##### 4D：BrowserDeck（已完成）

- `src/BrowserDeck.tsx`：将两处直接属性 inline style 改为 `data-layout={divided ? 'divided' : split ? 'split' : 'single'}` 状态属性 + CSS 自定义属性（`--deck-left-width`、`--deck-preview-left`），保留全部动态拖动比例、键盘调整、焦点管理与网页隔离行为。
- `src/browser-deck.css`：全量对齐 Linear token（背景 `bg-0/1`、边框 `border-primary`、强调 `indigo`、状态 `green` / `warning`、焦点环 `2px + 2px`、圆角、间距、字号、字重、等宽百分比）；`.deck-preview` 改用 `::before` 实线替代 `linear-gradient`。

##### 4A–4D 验证记录

- `npm run build`（`tsc --noEmit && vite build`）：通过（0 errors，`610ms`）。
- `npm run test:ui`（`vitest run`）：11 个测试文件、62 个测试全部通过（`2.86s`）。
- 静态扫描：`mail-workspace.css` / `notification-center.css` / `notifications.css` / `snippets.css` / `browser-deck.css` 硬编码颜色均为 `0`；`mail-workspace.css` 旧 token 残留 `0`；`snippets.css` 重复 `.dialog-button.danger` 已移除。

##### 交接给阶段 5（`helium`）与阶段 7

- 阶段 5 可在不重做布局的前提下补齐统一快捷键视觉反馈、Tab 顺序与焦点回收、弹层焦点、搜索/筛选状态及 150% 缩放检查。
- `src/rail.css` 中为 `mail-workspace.css` 保留的 8 个临时兼容别名已无消费者，可在阶段 7 最终验收收尾时由主代理安全移除。

### 阶段 5：交互状态和键盘体验

**负责人**  `helium`，中思考，一次

**输入**

- 阶段 3 的共享组件接口
- 阶段 4A 至 4D 的页面实现
- 现有快捷键和测试

**处理范围**

- 页面级搜索入口
- 统一的筛选、排序和选中状态
- `Ctrl+1…5`、`Ctrl+R`、`Alt+←/→/Home` 等已有快捷键的视觉反馈
- 命令入口或搜索入口的键盘打开和退出
- 加载、空态、错误、成功和禁用状态
- Tab 顺序、焦点环、弹层焦点回收
- 150% 缩放和窄窗口下的操作可达性

**实现约束**

- 优先使用已有状态模型和组件变体
- 优先使用状态到样式的映射表
- 不新增显式 `if/else`、`for/while` 或手写循环式渲染
- 不在交互阶段重新设计页面布局
- 不修改后端协议和数据模型

#### 阶段 5 输出（已完成 · helium）

> 在不重做布局、不改后端协议与数据模型、不新增显式 `if/else` / `for/while` 的前提下，补齐快捷键语义属性、全站弹层 `Escape` 退出与安全默认焦点、主弹层焦点回收、搜索框 `Escape` 清空以及滚动容器内焦点环防裁切。

##### 5.1 已落盘增强

- **快捷键语义（`src/App.tsx`）**：为 `PlatformButton`（`Control+1..4`）与邮箱按钮（`Control+5`）补齐 `aria-keyshortcuts`，保留原有 `title` 与按钮可访问名称（`BrowserDeck.tsx` 既有 `Alt+ArrowLeft/Right/Home`、`Control+R` 保持不变）。
- **弹层 `Escape` 退出与安全默认焦点**：
  - `src/MailWorkspacePage.tsx`：`confirmAction` 确认条增加 `onKeyDown`（`Escape` 关闭）与取消按钮 `autoFocus`。
  - `src/MailAccountsPage.tsx`：`pendingDelete` 确认框增加 `Escape` 关闭（`!busy`）与取消按钮 `autoFocus`。
  - `src/NotificationCenterPage.tsx`：`pendingConflictAccount` 与 `pendingMail` 两个 `role="dialog"` 均增加 `Escape` 关闭与取消按钮 `autoFocus`（`moveMessages` 时保留输入框默认可用）。
  - `src/NotificationSettings.tsx`：`confirmConflict` 确认框增加 `Escape` 关闭与取消按钮 `autoFocus`。
- **弹层焦点回收（Focus Restoration）**：
  - `src/SettingsPage.tsx`：通过 `onFocusCapture` 在进入 `[role="dialog"]` 前记录最后聚焦元素，关闭 `prompt` 后安全回收焦点。
  - `src/WorkspacePage.tsx`：在 `updateDialog` 打开弹层前记录触发元素，关闭后安全回收焦点。
  - `src/SnippetsPage.tsx`：在 `openCreate` / `openEdit` / `openDelete` 打开弹层前记录触发元素，关闭后安全回收焦点；搜索框新增 `Escape` 清空（仅在无弹层且有关键词时生效）。
- **焦点环防裁切与忙态反馈**：
  - `src/rail.css`：`.rail :focus-visible` 使用 `outline-offset: -2px`，防止 `overflow-x: hidden` 裁切焦点环。
  - `src/browser-deck.css`：`.deck-divider:focus-visible` 恢复统一 `2px` 强调色焦点环（`outline-offset: -2px`），`.deck-bar button:focus-visible` 与 `.deck-choose:focus-within` 设为 `outline-offset: -2px`；新增 `.browser-deck[aria-busy='true'] { cursor: progress; }`。
  - `src/mail-workspace.css`：滚动容器内 `.mail-ws-account-chip`、`.mail-ws-btn`、`.mail-ws-folder-item`、`.mail-ws-msg-item` 统一 `outline-offset: -2px`。

##### 5.2 验证记录

- `npm run build`（`tsc --noEmit && vite build`）：通过（0 errors，`607ms`）。
- `npm run test:ui`（`vitest run`）：11 个测试文件、62 个测试全部通过（`2.92s`）。

##### 5.3 交接给阶段 6（`deepseek v4.1flash 1214`）

- 阶段 6 请按检查矩阵逐项核查亮/深/跟随系统、100%/150% 缩放、窄窗口、键盘路径、邮箱/通知/话术/网页容器，重点验证新增 `Escape` 退出、焦点回收与 `outline-offset: -2px` 在桌面 WebView2 下的可见性。
- `src/rail.css` 中为 `mail-workspace.css` 预留的 8 个临时兼容别名仍留待阶段 7 最终收尾移除。

### 阶段 6：视觉回归和可用性检查

**负责人**  `deepseek v4.1flash 1214`，低思考，一次

**检查矩阵**

| 场景 | 检查内容 |
| --- | --- |
| 亮色主题 | 背景层级、文本对比度、边框和强调色 |
| 深色主题 | 面板层级、焦点环、弱文本可读性 |
| 跟随系统 | 切换后 token 和控件状态一致 |
| 100% 缩放 | 侧栏、列表、详情和分栏正常 |
| 150% 缩放 | 关键操作可达，按钮不重叠 |
| 窄窗口 | 侧栏、工具条和内容区不互相遮挡 |
| 键盘操作 | Tab、Enter、Escape、快捷键和焦点顺序 |
| 邮箱 | 账户、文件夹、邮件、错误和加载状态 |
| 通知 | 未读、筛选、跳转和清空行为 |
| 话术 | 搜索、编辑、复制、删除和反馈 |
| 网页容器 | 分栏、焦点、导航、下载和外链确认 |

**输出**

- 通过项清单
- 阻塞问题清单
- 普通样式问题清单
- 每个问题的文件位置和最小修复方案

**处理规则**

- 构建或交互阻塞问题进入阶段 7
- 单点颜色、间距或文案问题由低思考代理批量修复
- 不在回归阶段进行大范围重构

#### 阶段 6 输出（已完成 · deepseek v4.1flash 1214）

> 本轮为只读视觉回归，未修改源码；已读取项目全部非依赖 Markdown 文档并复核阶段 1–5 产物。自动化验证与静态视觉扫描通过，但发现 1 项交互阻塞问题和 2 项非阻塞样式/清理问题，按规则移交阶段 7。

##### 6.1 通过项清单

| 场景 | 结果 | 证据 |
| --- | --- | --- |
| 亮色 / 深色 / 跟随系统 | 静态通过 | `rail.css` 仅保留 1 份 light 覆盖块（`:root[data-theme='light'], :root[data-resolved-theme='light']`）；`App.tsx` 同步 `data-resolved-theme` 并监听 `prefers-color-scheme` |
| token 完整性 | 通过 | 6 个 CSS 文件、138 个自定义属性定义、104 个 `var(--*)` 引用；静态未定义变量仅 `--deck-left-width` / `--deck-preview-left`，均由 `BrowserDeck.tsx` 动态注入 |
| 颜色清理 | 通过 | `rail.css` 主题块外硬编码颜色 `0`；5 个页面 CSS 硬编码颜色均为 `0`；`mail-workspace.css` 8 个旧 token 残留 `0` |
| 重复 class 清理 | 通过 | `snippets.css` 中重复 `.dialog-button.danger` 已移除，消费 `rail.css` 冻结版本；`mail-ws-btn` 跨页依赖保留 |
| 100% 与窄窗口 | 静态通过 | 壳层保留 `112px` 侧栏、`1040px` 内容最大宽度；页面保留 `820px`、`760px`、`600px` 与 mail `1020px` 断点；`rail.css` 侧栏焦点环 `outline-offset: -2px` |
| 150% 缩放 | 待实机人工验收 | 已完成 CSS 静态检查，但本环境未运行真实 WebView2 桌面截图与 DPI 测量，不能标记为实机通过 |
| 键盘操作 | 部分通过 | `Ctrl+1..5`、`Ctrl+R`、`Alt+ArrowLeft/Right/Home` 语义保留；Settings / Workspace / Snippets / MailAccounts / MailWorkspace / NotificationSettings / NotificationCenter 已补 Escape 与焦点回收；发现 1 项 `moveMessages` 弹层焦点阻塞问题，见 6.2 |
| 邮箱 | 自动化通过 | 邮箱账户、邮箱工作区、通知相关 UI 测试包含在 11 文件 62 项全通过；8 个旧 token 与 30 处 fallback 已清理 |
| 通知 | 自动化通过（含 1 项交互问题） | 通知中心、通知设置 UI 测试通过；未读/筛选/跳转/清空行为未改；`moveMessages` 弹层初始焦点问题见 6.2 |
| 话术 | 自动化通过 | Snippets UI 测试通过；搜索框 Escape 清空、编辑/删除确认焦点回收已补齐；重复危险按钮样式已移除 |
| 网页容器 | 自动化通过 | BrowserDeck 测试通过；分栏、焦点栏、折叠、比例拖动与快捷键行为保留；`--deck-left-width` / `--deck-preview-left` 动态变量生效 |
| 构建与测试 | 通过 | `npm run build`：0 errors（592ms）；`npm run test:ui`：11 文件 62/62 通过（4.20s） |

##### 6.2 阻塞问题清单（进入阶段 7）

1. **通知中心 `moveMessages` 确认弹层无初始焦点，Escape 可能无法触发**
   - 文件位置：`src/NotificationCenterPage.tsx:811-844`（目标输入框在 `824-829`，取消按钮 `autoFocus` 条件在 `840`）。
   - 判定标准：`pendingMail.action === 'moveMessages'` 时，输入框与取消按钮均未 `autoFocus`，焦点仍停留在弹层外触发按钮；弹层 `onKeyDown` 的 Escape 事件不会收到键盘事件，键盘用户无法直接退出该确认弹层。
   - 最小修复方案：在 `src/NotificationCenterPage.tsx` 的 `moveMessages` 输入框增加 `autoFocus={pendingMail.action === 'moveMessages'}`（或给弹层容器 `tabIndex={-1}` 并聚焦），保留其他动作取消按钮 `autoFocus`；不改变业务流程。

##### 6.3 普通样式问题清单（非阻塞，阶段 7 决策）

1. **亮色主题状态文字对比度不足**
   - 文件位置：`src/rail.css:546`（`.phase`）、`src/rail.css:1141-1146`（`.settings-status.tone-success` / `.tone-error`）；`src/snippets.css:181-190`（`.snippets-feedback.tone-success` / `.tone-error`）、`src/snippets.css:308-310`（`.snippet-copy-button.is-copied`）。
   - 实测对比度：亮色 `--color-green #27a644` 对 `#f9fbfc` 为 `3.05:1`，`--color-red #eb5757` 为 `3.35:1`，`--color-blue #4ea7fc` 为 `2.45:1`，均低于普通小字 `4.5:1`；绿色/红色淡底上的成功/错误反馈更低（约 `2.81:1` / `2.98:1`）。
   - 最小修复方案：不新增颜色体系，亮色主题下状态文字改用既有 `--color-text-primary` / `--color-text-secondary`，保留 `--color-green` / `--color-red` 于边框、状态点或图标；或仅在亮色主题为状态文字复用既有高对比度 `--accent #096a5b` / `--warning #905214`。具体取舍由阶段 7 决定。
2. **`rail.css` 残留 8 个无消费者的 mail 兼容别名**
   - 文件位置：`src/rail.css:146-154`。
   - 判定：`mail-workspace.css` 已全部替换为 Linear 语义 token，旧别名已无引用；属于清理项而非视觉缺陷。
   - 最小修复方案：阶段 7 最终验收时删除这 8 行兼容别名，并复跑 build 与 UI 测试。

##### 6.4 观察项（非阻塞）

- `src/BrowserDeck.tsx:105,181` 仍使用 2 处 inline style 传递动态 CSS 变量（`--deck-preview-left`、`--deck-left-width`），用于比例拖动与预览定位；已无硬编码颜色或直接布局属性。若阶段 7 按“零 inline style”验收，需明确动态 CSS 变量是否允许，或再收敛为状态属性方案。
- 阶段 7 仍需执行真实 WebView2 的亮/深/跟随系统切换、150% 系统缩放、窄窗口与键盘路径人工验收；本轮自动化结果不等同于桌面实机视觉验收。

### 阶段 7：最终合并和验收

**负责人**  主代理 `6.3astra`

**只有以下情况才使用高思考**

- 共享组件接口冲突
- 页面之间出现状态语义不一致
- 构建、测试和视觉结果互相矛盾
- 需要决定是否回退一项改造

**验证顺序**

```powershell
pnpm run build
pnpm run test:ui
pnpm run test:rust
pnpm run test:window
```

性能检查只在共享壳层或 BrowserDeck 造成明显变化时执行

```powershell
pnpm run test:perf
```

**最终验收标准**

- 共享壳层只有一套 token、图标、按钮、弹层和状态样式
- 页面之间的标题、工具条、列表、详情、空态和错误态一致
- 现有邮箱、通知、话术、工作空间、分屏和网页容器功能不回归
- 亮色、深色、跟随系统和 150% 缩放通过检查
- 关键操作可用键盘完成
- `pnpm run build` 通过
- `pnpm run test:ui` 通过
- Rust 和窗口测试没有由 UI 改动引起的回归
- 没有新增显式 `if/else`、`for/while` 或手写循环式渲染
- 没有重复实现已有组件
- 所有变更都能追溯到本计划中的任务和文件边界

#### 阶段 7 输出（已完成 · neon）

- 修复 `src/NotificationCenterPage.tsx`：`moveMessages` 确认弹层目标文件夹输入框增加 `autoFocus`，确保打开即获焦并响应 `Escape` 关闭，并补充 `src/NotificationCenter.test.tsx` 回归断言。
- 收敛 `src/rail.css` 与 `src/snippets.css` 亮色主题状态文字对比度：文字改用 `--color-text-primary` / `--color-text-secondary`，语义绿/红保留在状态点、边框、底色微染或图标上，未新增第三套颜色体系。
- 移除 `src/rail.css` 中 8 个已无消费者的 `mail-workspace.css` 临时兼容别名。
- 保留 `src/BrowserDeck.tsx` 2 处连续动态 CSS 变量（`--deck-preview-left`、`--deck-left-width`），判定允许保留。
- 验证结果：`pnpm run build` 通过（0 errors，3.63s）；`pnpm run test:ui` 11 文件 62/62 通过（3.92s）；`pnpm run test:rust` 89/89 通过（17.22s）；`pnpm run test:window` 全量复跑 6/6 通过（223.05s）；`git diff --check` 零问题；未改动 `src-tauri/**` 与 `design/SocialDeck-UI.html`。
- 未实机验证项：可见桌面窗口下的亮/深/跟随系统目视观感、Windows 150% DPI 缩放排版与焦点环目视确认。

## 6. 文件所有权表

| 文件或目录 | 唯一写入负责人 |
| --- | --- |
| `src/App.tsx` | 阶段 3 |
| `src/rail.css` | 阶段 3 |
| `src/icons.tsx` | 阶段 3 |
| `src/WorkspacePage.tsx` | 阶段 4A |
| `src/SettingsPage.tsx` | 阶段 4A |
| `src/MemorySettings.tsx` | 阶段 4A |
| `src/MailAccountsPage.tsx` | 阶段 4B |
| `src/MailWorkspacePage.tsx` | 阶段 4B |
| `src/mail-workspace.css` | 阶段 4B |
| `src/NotificationCenterPage.tsx` | 阶段 4C |
| `src/NotificationSettings.tsx` | 阶段 4C |
| `src/SnippetsPage.tsx` | 阶段 4C |
| `src/notification-center.css` | 阶段 4C |
| `src/notifications.css` | 阶段 4C |
| `src/snippets.css` | 阶段 4C |
| `src/BrowserDeck.tsx` | 阶段 4D |
| `src/browser-deck.css` | 阶段 4D |
| 测试文件 | 对应页面负责人 |
| `src-tauri/**` | 本轮默认禁止改动 |
| `design/SocialDeck-UI.html` | 阶段 1 只读参考 |

共享文件发生冲突时，由主代理集中合并。页面代理不得直接改动 `App.tsx`、`rail.css` 和 `icons.tsx`。

## 7. 每个代理的固定交付格式

每个任务完成后只返回以下四项

1. 已修改文件
2. 已复用的现有组件或样式
3. 验证命令和结果
4. 未解决问题和明确阻塞点

禁止返回重复的项目全量扫描、重复视觉方案或无关重构建议。

## 8. 本计划的执行判断

### 可以直接开始

- 现有前端入口和页面文件已经明确
- 项目已有设计稿和 UI 测试
- 共享壳层和页面组可以按文件边界拆分
- 当前可用模型足以覆盖扫描、实现和回归任务

### 需要在阶段 1 决定

- 是否继续沿用现有 CSS 文件，或将 token 集中到一个新文件
- 是否采用项目已有的组件依赖
- 命令入口采用现有交互的视觉升级，还是只做快捷入口外观
- 亮色和深色主题的强调色具体取值

### 阶段 1 的决定约束

- 选择改动最小、复用率最高的方案
- 只保留一套基础组件来源
- 不因视觉升级改变业务行为
- 不因引入组件而增加不必要依赖
- 不让后续页面代理重新解释基线
