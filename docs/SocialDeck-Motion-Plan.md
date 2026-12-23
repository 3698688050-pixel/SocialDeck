# SocialDeck 轻量动效计划书

**版本基线**　1.61.0 · `main` · `0cd9c3b` 加当前工作区改动 · 2026-12-23  
**阶段**　已实施并完成可执行验收（详见文末「验证记录」）：前端回归、生产构建、隔离桌面窗口回归、原生玻璃专项、隔离 WebView2 动效探针全部通过。实体输入法人工操作、旧版 WebView2 等未覆盖项已在文末单列。

## 先看一条完整操作

建议用「进入话术 → 新建 → 保存 → 复制」做首轮样板。每一步都让用户看清自己按了哪里、接下来在哪里操作、刚才的操作是否成功。

| 用户动作 | 用户会看到什么 | 保持原样的部分 |
| --- | --- | --- |
| 按下侧栏「话术」 | 只有图标轻轻收小，松手恢复，单程 100 ms | 按钮位置、文字、点击范围、选中底色和焦点环 |
| 点击「新建」 | 遮罩立即生效，表单从最终位置下方 4 px 向上就位，150 ms 结束 | 标题与正文从首帧可读，输入框立即可用 |
| 保存成功 | 表单沿用现有关闭行为，成功提示里的对勾用 100 ms 显现 | 列表直接更新，提示文字和读屏播报不等待动画 |
| 复制话术 | 剪贴板写入成功后，提示区对勾再次提供反馈 | 按钮沿用「已复制」及原有变色。失败只显示原错误提示，搜索不会重播成功动画 |

四个动作均由真实交互触发。用户可以在中途继续输入、关闭或切换，无需等前一个动作播完。**静止后与当前版本一致**，保留 Linear 风格、深浅主题、字体、图标、圆角、边框、阴影、信息密度和玻璃材质。

## 参考资料的取舍

[showcase-motion 使用说明][skill]强调从真实界面出发，保留用户控制，让动作与结果有清楚的联系。[编排与时长建议][timing]给出的按压范围为 90–140 ms、界面移动为 260–440 ms。资料包提供设计方法，未附可直接导入的动效组件。

- **采用**　按压取现有 100 ms。弹窗只移动一个 [4 px 间距单位][spacing]，先试现有 150 ms。成功提示保持原有可读时间，短促的变化只放在对勾上。
- **省略**　自动播放、镜头缩放、整页转场、逐行错峰、文字弹跳和演示配色。高频桌面操作无需等待镜头或列表依次播放。
- **沿用**　[当前 UI 计划][layout]约定的视觉边界和 [100 / 150 / 250 ms 变量及缓动][speed]。首轮只用前两档和 `--ease-out-quart`，保留 250 ms 档及玻璃专用时长。

## 六个可独立验收的子任务

| 编号 | 优先级与任务 | 前置 | 交付与通过条件 |
| --- | --- | --- | --- |
| [x] 01 | P0 · 建立对照基线 | 无 | 已记录工作区状态（保留原有 7 处修改与 2 份计划书）、环境（Node v26.13.1 / pnpm 12.29.0）；隔离 WebView2 截图、曲线基线与静态降级对照见文末验证记录 |
| [x] 02 | P0 · 共用弹窗入场 | 01 | 已在 `src/rail.css` 为 `.dialog-backdrop > .confirm-dialog` 添加 `@starting-style` 150 ms `translateY(4px -> 0)` 入场，受减少动态效果、强制颜色与 `data-glass='off'` 限定 |
| [x] 03 | P0 · 成功反馈 | 01 | 已在 `src/rail.css`（`.settings-status.tone-success svg`）与 `src/snippets.css`（`.snippets-feedback.tone-success svg`）添加 `@starting-style` 100 ms `opacity(0.4 -> 1)` 显现；未改动列表复制按钮与预览态 |
| [x] 04 | P1 · 侧栏按压 | 01 | 已在 `src/rail.css` 为 `:is(.snippets-button, .notifications-button, .settings-button):enabled:active > svg` 添加 100 ms `scale(0.94)` 按压反馈 |
| [x] 05 | P2 · 通知确认区试点 | 02 | 已在 `src/notification-center.css` 为 `.nc-dialog` 添加 `@starting-style` 100 ms `opacity(0.9 -> 1)` 显现；未改动列表、角标与 5 秒刷新逻辑 |
| [x] 06 | P0 · 桌面复验与取舍 | 02–04，纳入试点时加 05 | 已通过 `test:ui`（11 文件 / 62 用例）、`build`、`test:window`（6 passed / 1 ignored）、`glass_overlay`（1 passed）、隔离 WebView2 探针（18 组 / 759 断言）。未覆盖项见文末验证记录 |

**建议顺序**　先做 01、02、03，确认弹窗和结果反馈的手感，再做 04 串起完整样板。05 可单独推迟。每项独立提交，避免在同一份共享样式里混入其他布局调整。

### 01　先固定比较条件

- 以当前工作区源码为准，保留已有的布局和组合输入调整。后续实施时从同一份源码分别生成改动前后的对照，记录构建、主题、窗口尺寸、系统缩放和 WebView2 版本。
- 用测试空间和虚构话术走一次成功、失败、取消和快速重开。记录复制文案变长、提示区出现时原有的换行或位移，后续只判定新增差异。截图不包含真实聊天、邮件或账号。

### 02　共用弹窗先做一个样板

- 先验证话术新建框，再覆盖[话术编辑与删除][snippetDialog]、[空间管理][workspaceDialog]和[语言确认][languageDialog]。它们已有共同的[遮罩与面板样式][dialogStyle]。只在该组合下给面板一次入场，遮罩、页面和表单子控件保持静止。
- 只改变面板的纵向位移，首帧正文不透明。关闭继续立即卸载。校验报错、保存失败、切换输入法时保持当前位置。避免给页面祖先加变换，防止固定定位遮罩偏移。
- **验收**　打开即输入，动画中按 Esc，再立即重开。组合输入期间 Esc 留给输入法，普通 Esc 在允许取消时关闭，原触发控件仍在时焦点回到原处。滚动长表单时底部操作可达，不能出现点击穿透。

### 03　只在已确认的结果上动一下

- 复用[话术成功提示][snippetNotice]、[设置状态栏][settingsNotice]和[空间状态栏][workspaceNotice]中已有的 [CheckIcon][check]。仅在成功图标出现时将其不透明度从 40% 过渡到 100%。文字、按钮和整行提示保持原样。
- [复制逻辑][copy]在剪贴板写入完成后才报告成功。[列表中的复制按钮][copyButton]会随筛选移除和重建，保留它已有的变色，不给行内对勾加入场，避免清空搜索时误报复制成功。
- [主题和界面语言][preview]会先预览、再保存。沿用已有保存结果，选项勾选时不播放成功动效。相同成功节点连续更新时允许沿用静态对勾，不强制重建节点来重播。
- **验收**　覆盖复制失败后重试、隐藏再恢复已复制行、保存失败回滚、空间切换。原有 `status`、`alert` 和 `aria-live` 继续即时工作，每次结果只播报一次。

### 04　给侧栏工具入口补按压感

- 复用[三个工具按钮][tools]的原生按压状态及[现有图标与禁用样式][toolStyle]。仅对可用按钮内的图标做 100% → 94% → 100% 的按下与释放。按住时停在按下态，松开或取消时从当前位置恢复。
- 不改变平台品牌图标、邮箱、选中胶囊或按钮本身。键盘沿用原生激活与焦点规则，无需为模拟按压增加事件监听。
- **验收**　快速连按、按下后拖出释放、键盘激活和禁用时，图标无残留缩放，导航只执行原有动作。若小图标在常用缩放下明显发糊，保留已有颜色反馈，撤掉缩放。

### 05　通知确认区单独试验

- [邮件批量确认][mailConfirm]和[冲突处理确认][conflict]共用[行内确认区][ncStyle]。试用 100 ms 的轻微显现，初始不透明度 90%，终点 100%。位置不动，不增加遮罩，不改变确认或取消行为。
- [通知中心每 5 秒刷新][refresh]。不在列表、角标、筛选结果或刷新回调上挂动画。使用隔离样本打开移动确认框，输入目标文件夹，跨过两次刷新，再按 Esc 取消。
- **验收**　刷新期间无闪动、无焦点抢占、输入值不丢失。若文本对比度下降或用户难以辨认这项改善，直接省略本项。

## 实现约束与降级

| 决策 | 后续实施约定 |
| --- | --- |
| 复用顺序 | 先复用项目已有组件、状态、样式变量，再用 WebView2 原生 CSS 过渡。对新挂载元素优先试用 `@starting-style`，默认样式始终是完整终态。旧环境忽略增强后直接可用 |
| 依赖与代码组织 | 首轮目标为新增依赖 0、业务状态 0、额外定时器 0。相同行为合并到现有样式规则，用组件已有类名和原生状态限定范围。无需按页面、语言或主题堆条件分支，无需动画管理器、手写逐帧循环或额外 Hook |
| 动画边界 | 只过渡指定的位移、缩放或不透明度。避免 `transition: all`、尺寸动画、实时模糊、常驻合成层和全局 `svg` 或 `role=dialog` 选择器。接口、焦点、关闭和导航都不依赖动画结束事件 |
| 可访问性 | 沿用[减少动态效果规则][reduce]，所有新增效果仅在系统允许动态效果且未启用强制颜色时生效。建议同时尊重[外壳已有的关闭模式][glassAttr]，`data-glass=off` 时不启用本批增强。关闭任何一项后，选中、成功及错误仍可辨认 |
| 现有原生边界 | 保留[侧栏胶囊][capsule]、[浏览区底衬][deck]、[本地邮箱显现][mail]及[原生玻璃切换][native]。不修改 Rust、IPC、分屏尺寸、站点网页或 Gmail，不给 WebView2 叠加第二层转场 |

**验证时要区分两个环境。** [正式构建默认使用液态玻璃，smoke 构建默认使用原生覆盖层][modes]。现有原生液态玻璃有独立的模式选择逻辑。新增 CSS 的降级结果和原生层表现分别记录，不能用其中一项推断另一项通过。

## 06　验收与回退

| 检查 | 执行方式 | 通过标准 |
| --- | --- | --- |
| 行为回归 | 复用 [FakeBridge][fake] 的失败模拟及现有[话术][testSnippet]、[空间][testWorkspace]、[语言][testLanguage]、[应用][testApp]和[通知][testNotification]用例。后续执行 `pnpm run test:ui`、`pnpm run build` | 成功与失败路径正确，无额外业务调用，焦点与播报顺序保持原样。组件测试仅验证行为 |
| 视觉对照 | 真实 WebView2 中使用[最小窗口 960 × 640 和默认窗口 1440 × 900][window]。覆盖深浅主题、简中、繁中、英文，抽查 100%、150%、200% 缩放。对比动作前、中段、结束后三帧 | 动作中无裁切、叠字或文字闪烁。结束后与基线对齐，无新增换行、滚动条、布局跳动或持续动画 |
| 中断与降级 | 快速开关弹窗 10 次，按压后取消，切换面板，验证真实中文输入法与键盘。分别检查减少动态效果、强制颜色、玻璃关闭及不支持入场增强的情况 | 最后一次有效操作决定终态，无排队、透明残留、失焦或不可点击控件。静态路径功能完整 |
| 桌面与性能 | 沿用[项目脚本][scripts]执行 `pnpm run test:window`，再用正常桌面构建核对液态玻璃、分屏、邮箱返回与连续切换。比较同一操作前后的帧记录 | 未新增整页持续重绘、重复转场或等待。需要玻璃专项时另跑[默认跳过的窗口用例][glassTest]，实际未跑的项目标为未验证 |

**回退方式**　按任务撤销对应的局部样式，保留原始按钮、表单、提示和业务流程。某一处有问题就撤回该处增强，不关闭全局动效，不覆盖已有布局改动。完成记录按「任务编号、环境、证据、结论、待复验项」填写。

## 验证记录（2026-12-23）

**结论**　功能、动效曲线、降级与窗口回归均按计划通过可执行验收；未覆盖项单列在末尾。验证没有改动产品源码，只在 `.build/motion-20261223-0941/` 下新增隔离探针、日志、结果与截图（`.build` 已被忽略，不进入提交），并更新了本计划书。

### 环境与总览

- 基线：`0cd9c3b` 加本轮工作区修改；Node v26.13.1 / pnpm 12.29.0；WebView2 Runtime `158.0.4370.45`。未修改系统设置（本机 `EnableTransparency=0`、`MinAnimate=0`）。
- `pnpm run test:ui`：11 文件 / 62 用例通过（4.08 s）。
- `pnpm run build`：`tsc --noEmit && vite build` 通过（620 ms）；生产 CSS 含 4 处 `@starting-style`、弹窗 4 px 起始偏移与 0.94 按压缩放。
- `pnpm run test:window`：6 passed、0 failed、1 ignored（`glass_overlay` 默认跳过），127.34 s；日志 `window.log`。
- `cargo test --manifest-path src-tauri/Cargo.toml --release --locked --features smoke --target-dir src-tauri/target --test window -- glass_overlay --ignored --exact --nocapture`：1 passed、0 failed、6 filtered out，36.04 s；日志 `glass.log`。该用例实际配置：`native-overlay` 深色 GPU、`native-overlay` 浅色禁 GPU、`shell-backdrop` 深色、`off` 深色。`liquid-glass` 原生覆盖层不在这条用例的配置内，未据此声称通过。
- 隔离 WebView2 探针：`run-probe.mjs` 18 组场景全部通过，`verify-results.mjs` 759 项断言全部通过。探针用项目自带 esbuild 打包真实 `src/App` 组件和 CSS，配合 `FakeBridge`（仅本地虚构数据），在独立 WebView2 窗口与独立 profile 中运行；不启动用户正在使用的 SocialDeck，不连接真实账号或站点。

### 动效实测

| 子任务 | 实测结果 |
| --- | --- |
| 02 共用弹窗入场 | 话术新建、话术删除、空间新建、语言确认四种 `.confirm-dialog` 均为 `transform` 过渡 150 ms、`cubic-bezier(0.165, 0.84, 0.44, 1)`，从 `translateY(4px)` 到 `translateY(0)`；`opacity` 全程 1。实测位移：0 ms 4.000 px → 25 ms 1.785 → 50 ms 0.810 → 75 ms 0.342 → 100 ms 0.118 → 125 ms 0.023 → 终态 0。中段截图取 `currentTime=75 ms`，终态 `getAnimations()` 为空。遮罩无动画（`animationName: none`，`opacity: 1`）。 |
| 02 交互与中断 | 打开即聚焦 `#snippet-title`；入场过程中 Esc 可关闭；关闭后焦点回到触发按钮 `.snippets-new`；连续 10 次快速开关 0 次失败，最终仅 1 个弹窗、无残留动画。CDP 合成输入法事件：组合期间 `keydown Escape` 的 `isComposing=true`，弹窗保持打开且输入文本保留；提交 `你好` 并收到 `compositionend` 后，普通 Esc（`isComposing=false`）正常关闭。 |
| 03 成功反馈 | 话术新增、复制失败后重试成功、主题保存成功、主题保存失败回滚后重试成功、空间创建成功：成功对勾均为 `opacity` 0.4 → 1，100 ms，同一条 quart 缓动。实测 0 ms 0.4 → 20 ms 0.771 → 40 ms 0.913 → 60 ms 0.972 → 80 ms 0.995 → 终态 1，终态无动画；空间成功采用自然播放等待 300 ms 后同样为 1 / 0 动画。复制失败与主题保存失败时成功图标数量均为 0；主题失败回滚到已保存主题；筛选隐藏已复制行后清除搜索，复制按钮恢复 `is-copied` 样式且无动画。 |
| 04 侧栏按压 | 话术、通知、设置三个按钮按下：`transform` 1 → 0.94，100 ms，同一条 quart 缓动（实测 0/25/50/75/100 ms：1 → 0.958 → 0.945 → 0.941 → 0.94），按住期间停在 0.94；松开 0.94 → 1（100 ms），终态 `none`。按下后移出按钮：回到 `none`，松开不触发面板；禁用按钮无缩放无动画；Enter 键盘激活正常且无残留缩放；快速连按 5 次后 `none`、无动画、无确认弹窗。 |
| 05 通知确认区 | `.nc-dialog` 为 `opacity` 0.9 → 1，100 ms，同一条 quart 缓动（0 ms 0.9 → 20 ms 0.962 → 40 ms 0.985 → 60 ms 0.995 → 80 ms 0.999 → 终态 1 / 0 动画）。打开后自动聚焦目标文件夹输入框；输入 `Projects` 后连续采样 11.2 s、56 个点：无弹窗消失、无动画重播、opacity 恒为 1、输入值恒为 `Projects`、焦点始终在输入框；期间通知调用由 1 次增至 3 次（跨过两次 5 s 刷新）。Esc 关闭后重新打开再次播放 0.9 → 1。 |
| 降级 | `prefers-reduced-motion: reduce`（CDP 模拟，`matchMedia` 为 true）：按压 `transform: none`、无动画；弹窗 `transition-property: none`、无动画、透明度 1；成功对勾直接 opacity 1 无动画；新增话术仍成功。`forced-colors: active`（模拟，matchMedia 为 true）：以上三处均无动画，`transition-duration: 0s`，静态可操作。`data-glass='off'`：三处均无动画，静态可操作。 |
| 布局、语言、缩放 | 960×640（DPR 1）下深色、浅色、英文、繁体中文四套均跑完完整弹窗场景并通过断言；1440×900 下弹窗与成功反馈通过。用 CDP `Emulation.setDeviceMetricsOverride` 模拟 DPR 1.5 与 2（视口仍为 960×640 CSS px），弹窗四种入口的曲线与终态一致。 |
| 像素对照 | 正常播放终态（深色弹窗）对比 `reduce` 与 `glass-off` 的静态截图：弹窗区域 312,000 像素完全一致（差异 0，最大通道差 0）。全图差异来自既有规则：`reduce` 下侧栏选中胶囊不再绘制渐变/高光（7,328 像素，最大通道差 20），`glass-off` 另有外壳玻璃装饰差异；`forced-colors` 使用系统高对比色板，不做逐像素等同比较。中段（75 ms，位移 0.342 px）与终态截图的像素差来自亚像素抗锯齿，属预期。 |

### 证据位置

- 测试日志与探针源码：`.build/motion-20261223-0941/`（`window.log`、`glass.log`、`probe/`、`probe-full.log`）。
- 18 组结果 JSON、截图与断言：`.build/motion-20261223-0941/results/`（`verify-results.mjs` 输出 759 checks / 0 failures；`pixel-compare.json`）。
- 探针截图：`dialog-end-dialog-dark.png`、`dialog-mid-dialog-dark.png`、`dialog-end-dialog-light.png`、`dialog-end-dialog-wide.png` 等。
- 复跑命令：`node .build/motion-20261223-0941/probe/build.mjs` → `node .build/motion-20261223-0941/probe/run-probe.mjs` → `node .build/motion-20261223-0941/probe/verify-results.mjs`。

### 未覆盖与边界

- 未使用实体中文输入法人工敲键；组合输入用 CDP `Input.imeSetComposition` / `Input.insertText` 触发真实 WebView2 `compositionstart/update/end` 与 `keydown.isComposing`。实体输入法弹窗、候选窗与真实键盘仍需人工抽查。
- 减少动态效果、强制颜色为 CDP 模拟并确认 `matchMedia` 生效；未改 Windows 系统设置，未用实体系统开关复测。DPR 1.5 / 2 同为 CDP 设备指标模拟，不是物理显示器缩放，未实测高 DPI 字体栅格化。
- 仅实测 WebView2 Runtime 158.0.4370.45；不支持 `@starting-style` 的旧版 WebView2 未实测，只有默认终态样式的静态审查依据。
- 测试桌面上 rAF 被节流，未取得连续逐帧录屏/帧耗时分布；曲线数据由对同一真实 `CSSTransition` 设置 `currentTime` 后读取计算样式得到，另以未暂停的自然播放确认终态（弹窗 260 ms 后、空间成功 300 ms 后）。未做显存/CPU 或帧率基准，不能据此声称零开销。
- 探针使用真实 React 组件、CSS 与 `FakeBridge`；未在真实登录账号、Gmail 或外部站点上验证。真实 Tauri 窗口与原生玻璃层由 `test:window` / `glass_overlay` 另行覆盖，但 `liquid-glass` 原生覆盖层未列入本轮 `glass_overlay` 的配置。

[skill]: <file:///D:/Downloads/Compressed/showcase-motion/SKILL.md#L18-L34>
[timing]: <file:///D:/Downloads/Compressed/showcase-motion/references/choreography.md#L21-L27>
[layout]: <file:///C:/Users/Admin/Documents/SocialDeck/docs/SocialDeck-UI-Layout-Plan.md#L26-L43>
[spacing]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L18-L24>
[speed]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L49-L53>
[snippetDialog]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L604-L755>
[workspaceDialog]: <file:///C:/Users/Admin/Documents/SocialDeck/src/WorkspacePage.tsx#L464-L478>
[languageDialog]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SettingsPage.tsx#L452-L465>
[dialogStyle]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L1756-L1778>
[snippetNotice]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L505-L514>
[settingsNotice]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SettingsPage.tsx#L432-L442>
[workspaceNotice]: <file:///C:/Users/Admin/Documents/SocialDeck/src/WorkspacePage.tsx#L444-L454>
[check]: <file:///C:/Users/Admin/Documents/SocialDeck/src/icons.tsx#L245-L261>
[copy]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L387-L401>
[copyButton]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L550-L566>
[preview]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L615-L654>
[tools]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L241-L272>
[toolStyle]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L491-L565>
[mailConfirm]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L811-L846>
[conflict]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L638-L663>
[ncStyle]: <file:///C:/Users/Admin/Documents/SocialDeck/src/notification-center.css#L26-L39>
[refresh]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L1001-L1010>
[reduce]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L1353-L1361>
[glassAttr]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L812-L814>
[capsule]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L338-L380>
[deck]: <file:///C:/Users/Admin/Documents/SocialDeck/src/browser-deck.css#L151-L208>
[mail]: <file:///C:/Users/Admin/Documents/SocialDeck/src/mail-workspace.css#L12-L25>
[native]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L30-L62>
[modes]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L99-L109>
[fake]: <file:///C:/Users/Admin/Documents/SocialDeck/src/test/FakeBridge.ts#L370-L377>
[testSnippet]: <file:///C:/Users/Admin/Documents/SocialDeck/src/Snippets.test.tsx#L55>
[testWorkspace]: <file:///C:/Users/Admin/Documents/SocialDeck/src/Workspace.test.tsx#L59>
[testLanguage]: <file:///C:/Users/Admin/Documents/SocialDeck/src/Language.test.tsx#L118>
[testApp]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.test.tsx#L60-L96>
[testNotification]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenter.test.tsx#L143>
[window]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/lib.rs#L488-L495>
[scripts]: <file:///C:/Users/Admin/Documents/SocialDeck/package.json#L6-L18>
[glassTest]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/tests/window.rs#L13-L18>
