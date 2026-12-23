# SocialDeck UI 优化计划 · Fluent 2 规范与验收

> 保留 SocialDeck 现有 Linear 风格和信息密度。用户在切换平台、处理通知、编辑话术或管理邮箱时，应能一眼看出当前位置、可用操作、执行结果和出错后的恢复方式。

**基线**　SocialDeck 1.61.0 · `main` · `0cd9c3b` · 2026-12-23  
**当前阶段**　测试已结束，整体验收未通过。项目既有自动化 161/161 通过，另加的 16 个定向检查中 13 个通过、3 个失败。按完整验收条件勾选 3/14 个子项，7 个阶段均有未覆盖项或待修复项。此前 6/7、12/14 的统计缺少逐项证据，已撤回。  
**下一步**　优先处理组合输入期间的 Esc，再按第六节补验未覆盖条件。测试对象为当前源码，根目录便携程序仍是 2026-12-22 的构建。

**范围**　[Fluent 2 官网](https://fluent2.microsoft.design/)公开的设计语言、UX 指南、Web 颜色变量、平台与组件用法、负责任 AI 和内容工程。第二节说明如何取舍，第三节列出源码线索，第四节是执行清单，第五节是验收矩阵。文末附公开资料索引及受限范围。

## 一、进度看板

| 编号 | 子任务 | 前置 | 状态 | 完成证据 |
| --- | --- | --- | --- | --- |
| 00 | 核对全站公开规范，将规则映射到现有功能 | — | 已完成 | 见第六节 00a–00g |
| 01 | 采集视觉、键盘和状态基线，列明复用对象 | 00 | 部分验证 | 已有组件用例基线，缺原始窗口与读屏基线 |
| 02 | 在设置页验证布局、主题层级和表单语义 | 01 | 部分验证 | 已统一 `rail.css` 非 4px 间距至 `--space-*`，窄屏断点由 `820px` 调整为 `980px` 适配最小窗口。 |
| 03 | 统一空间与话术的对话框、校验和反馈 | 02 | 部分验证 | 已在三处 Esc 处理补充 `isComposing` 保护，`test:ui` 62/62 及构建通过。待真实 Windows 输入法复验。 |
| 04 | 梳理通知层级、动态刷新和跨页定位 | 02 | 部分验证 | 嵌入层内边距、两轮刷新后的焦点和筛选通过。真实像素对齐单列。 |
| 05 | 核对侧栏、分屏、原生边界与动效 | 01 | 部分验证 | 已为 `.deck-bar` 启用容器查询，新增 `<=520px` 分屏窄栏规则（隐藏域名与重试文字仅留图标），保持 112/52/10/3px 原生边界。 |
| 06 | 核对 Gmail、邮件阅读、账号引导和三语文案 | 02、04、05 | 部分验证 | 三语导航与返回通过 FakeBridge 测试，未使用真实账号。 |
| 07 | 复核视觉、无障碍、交互和代码复用 | 01–06 | 待复验 | 07b 已审查。07a 缺读屏和完整前后图，另有三处输入法失败。 |

**更新约定**　每次开始一项，先把该行改为「进行中」。每完成一个子项，勾选第四节的对应项，同步更新本表证据、顶部进度与第六节记录，再继续下一项。两个子项和本步完成条件均通过后才计入七步进度。检查后无需改动的项目也要写明依据。未通过的项目标为「待修复」或「受阻」，写明复现条件和下一动作，不计入完成数。00 单独记录，07 通过方可标记整体验收完成。

## 二、保留什么，优化什么

- **固定视觉风格。** 保留现有深浅主题、强调色、字体与字号体系、图标、圆角、边框、阴影、选中胶囊和玻璃过渡。沿用当前导航顺序、功能入口、键盘操作和信息密度。以当前版本实测为准，[上一轮 Linear 计划][linear]仅作历史参照。
- **只修复可验证的问题。** 可在现有设计体系内调整留白、对齐、换行、文本层级、焦点、状态表达和操作提示。先用现有样式和交互解决。需要改变品牌视觉或业务流程的事项另行记录，当前范围内不实施。
- **限制影响范围。** 只涉及 SocialDeck 自有界面。平台网页和 Gmail 站内界面、登录与账号逻辑、数据、IPC、窗口最小尺寸、原生分屏计算均保持原样。无需引入 Fluent UI 组件库，也不做新的主题、导航或发布包。

### 设计语言 · 九个主题怎么落地

| 规范 | 在 SocialDeck 里检查什么 | 优先复用与边界 | 任务 |
| --- | --- | --- | --- |
| [设计原则](https://fluent2.microsoft.design/design-principles/) | 遵循 Windows 使用习惯，让用户聚焦当前任务，键盘与鼠标都能完成。保留 SocialDeck 的品牌识别。 | 现有平台顺序、原生控件、分屏和快捷键。保留熟悉的操作路径。 | 01、07 |
| [颜色](https://fluent2.microsoft.design/color/) | 中性色划分内容层级，强调色指示主要操作，状态色配文字或图标。区分当前项、悬停、按下、键盘焦点和禁用。 | [深色变量][dark]、[浅色覆盖][light]和[系统主题同步][themeSync]。不更换色板，不用同一种色差同时表达选中和错误。 | 02–06 |
| [层级与阴影](https://fluent2.microsoft.design/elevation/) | 页面、卡片、临时浮层、模态对话框的前后关系清楚。阴影关闭时边界仍能辨认。 | 复用现有边框、低中高三档阴影和遮罩。检查 WebView2 叠放，禁止靠不断提高层级数值遮盖原生窗口。 | 02、03、05 |
| [图标](https://fluent2.microsoft.design/iconography/) | 同一动作使用同一个图形。不同轮廓在统一占位内做光学居中，比较图形重心、文字基线和实际点击区。 | [现有图标集][icons]和[平台按钮][platform]。保留品牌原色、比例与细节。装饰图不重复朗读，纯图标控件有本地化名称。 | 03–06 |
| [布局](https://fluent2.microsoft.design/layout/) | 验证间距、网格、基线、阅读宽度和不同空间下的重排，详见下表。 | 现有侧栏与管理页容器、浏览区 Grid 及邮件三栏。 | 01–06 |
| [材质](https://fluent2.microsoft.design/material/) | 实色承载阅读内容，临时材质提示层次。阻塞式对话框的遮罩、鼠标阻断和键盘范围应一致。 | 沿用已有玻璃过渡、实色降级和对话框底衬。Mica、Acrylic、Smoke 仅参照用途，不新增材质或常驻模糊。 | 03、05、06 |
| [动效](https://fluent2.microsoft.design/motion/) | 进出场解释状态变化，窗口切换保持方向感。只让变化区域响应，快速连点不积压过渡，减少动态效果时仍能判断状态。 | [100/150/250ms 动效变量][speed]、[减少动态效果规则][reduce]与[原生过渡][transition]。保留现有时长与模式，避免双重动画。 | 04–06 |
| [形状](https://fluent2.microsoft.design/shapes/) | 卡片、输入框、胶囊和浮层各自保持相同轮廓。检查贴边圆角漏底、嵌套双边框和高缩放下的细缝。 | 现有圆角、描边、分隔线与焦点环。保留控件高度和点击面积，不统一改成微软默认半径。 | 02、03、05 |
| [排版](https://fluent2.microsoft.design/typography/) | 依次区分页标题、组标题、正文、辅助文字。多列对齐首行，长段落限制行宽，数字、英文域名与中文混排不裁切。 | [现有字体、字号和字重][type]以及断行、双向文本隔离能力。沿用现有字体栈，不增加字体下载或替换为 Segoe。 | 02–06 |

### 布局细则

| 微软原文 | SocialDeck 的取舍 | 如何判断有效 |
| --- | --- | --- |
| [间距与亲疏](https://fluent2.microsoft.design/layout#spacing-and-proximity) | 用已有 4px 基准。图标和标签优先 4–8px，同行操作 8px，组内行距优先 8–12px，独立分组优先 16–24px。2、6、10px 可用于图标光学校正，具体值服从当前视觉效果。 | 同类项距离一致，相关说明离所属标题更近。无需增加分隔线或额外卡片。 |
| [网格](https://fluent2.microsoft.design/layout#grid) | 侧栏固定，主区伸缩。设置类页面沿用居中的内容容器，邮箱保留文件夹、列表、阅读区的混合列宽。 | 宽屏不会把表单无限拉长。窄屏先让弹性文本区收缩，保留操作区。 |
| [对齐](https://fluent2.microsoft.design/layout#alignment) | 同层标题、列表正文分别共享左边线。图标在各自占位内居中，文字按起始边对齐。多行说明与右侧操作按首行或顶部对齐。 | 切换页面时同层标题不左右跳动。长文本换行后操作仍能看出归属。 |
| [响应式布局](https://fluent2.microsoft.design/layout#responsive-design)与[适配方法](https://fluent2.microsoft.design/layout#responsive-techniques) | 按实际可用空间依次尝试缩减留白、调整位置、重排。确有需要才收起次要说明，保留可访问名称和完整信息的查看入口。 | 主操作可见或可正常滚动到达，不靠隐藏按钮或裁掉内容解决溢出。 |

表中的距离是本项目的候选值。Fluent 的 12 列网格、设备断点和移动端触控尺寸仅供参考，桌面端继续采用已有控件高度与原生窗口约束。

**不同内容使用不同网格。** 通知、话术和邮件列表按首行文字基线对齐。设置选项采用现有等宽模块，长说明和本地邮件正文保留舒适的单栏行宽。双栏浏览区使用固定侧栏加弹性内容。先调整位置和尺寸，再换行或重排，最后才考虑收起有替代入口的次要信息。结构重组优先使用现有的分屏折叠与恢复行为。

### 六项 UX 指南与项目约定

| 指南 | 适用规则 | 验收样例 |
| --- | --- | --- |
| [无障碍](https://fluent2.microsoft.design/accessibility/) | 标题有层次，名称可读，焦点可见且顺序合理。状态不能只靠颜色、声音或运动表达。关键图像有替代说明。 | 仅用键盘新建话术、纠正错误、取消并回到触发点。读屏可辨认当前平台与分屏状态。量化标准见第五节。 |
| [内容设计](https://fluent2.microsoft.design/content-design/) | 先写用户能做的动作，再补必要条件和结果。入口、按钮、确认标题使用一致术语，链接说明去向。 | 区分「复制话术」与「发送」、「打开平台」与「打开邮件」。失败信息指出未完成的操作和可执行的下一步。 |
| [设计变量](https://fluent2.microsoft.design/design-tokens/) | 基础值承载尺寸和颜色，语义变量说明用途。先找现有映射，再决定局部是否需要更合适的变量。 | 同时检查深、浅和系统跟随。局部占位字过暗时优先复用现有辅助文字色，不全局修改禁用色。 |
| [跨场景衔接](https://fluent2.microsoft.design/handoffs/) | 说明将去哪里，携带已知的必要上下文，返回时能恢复正在做的事。 | 通知打开正确空间中的对应账号和邮件。若只支持打开平台，文案不承诺精确定位到某条聊天。 |
| [新手引导](https://fluent2.microsoft.design/onboarding/) | 在需要时说明收益和下一步，提示可跳过、不过度打断。空数据、无匹配、未连接与失败各有含义。 | 首次进入话术提示新增，搜索无结果提示清空搜索，未配置邮箱提示添加账号。沿用已有空态，不增加首次启动向导。 |
| [等待体验](https://fluent2.microsoft.design/wait-ux/) | 保留当前上下文，仅在受影响区域提示。区分短等待、长等待、可测进度与失败。 | 话术复制、通知刷新和平台加载分别使用符合任务的反馈。避免同一操作同时触发旋转图标、遮罩和弹窗。 |

### 等待、提示与错误的处理顺序

| 触发条件 | 首选反馈 | 退路与限制 |
| --- | --- | --- |
| 普通任务不足 1 秒 | 按钮按下和必要的防重复提交立即生效，直接显示结果。 | 避免额外加载动画一闪而过。不得人为延迟操作、错误提示或无障碍反馈。 |
| 约 1–3 秒，进度未知 | 复用受影响区域的忙碌状态、等待图标及简短说明。 | 保留仍可使用的内容。只有结构已知且现有机制可用时才考虑占位骨架。 |
| 超过 3 秒 | 有可信数据才显示进度。其余情况说明正在处理什么，已有重试或取消入口时保持可达。 | 不编造完成百分比或预计时间。以实际成功、超时或错误事件为准，不按秒数判断失败。 |
| 复制成功、表单错误、连接失败、可能丢失数据 | 依次采用就地短提示、关联字段的错误、持续可见的状态与重试、明确后果的确认。 | 普通状态不抢焦点，关键信息不只出现在悬停提示或会消失的通知里。 |

时间区间来自 Wait UX 对普通任务的建议，用于挑选测试样本。现有玻璃过渡承担切换提示，计时与业务加载分开验证。优先沿用[已有状态映射][phase]和[状态播报区][live]，不另设全局加载器。

## 三、现状与优先验证项

下列数值来自当前源文件。视觉影响需要在 01 里实测，尚未判定为缺陷。尺寸均为逻辑像素，原生边缘另按实际 DPI 换算。

| 观察 | 需要核对的情景 | 处理原则 |
| --- | --- | --- |
| [间距变量][tokens]已有 4、8、12、16、20、24、32px 等档位，[共享容器][container]最大宽 1040px，常规左右内边距 32px。 | 设置、空间管理、常用话术在相同窗口下是否共用页头起点，卡片内的标题和表单是否对齐。 | 先复用 `--space-*`、`--control-h-*`、`--pane-gap*` 和现有容器。区分页面边距与卡片内边距。 |
| [通知中心外层][overlay]已用共享容器，[内层][nc]又有 20px 内边距。 | 同宽切换设置与通知中心，测标题起点差值，排除滚动条和居中差异。 | 如确有多余缩进，只收敛嵌入状态下的重复边距，保留通知项内部层次。 |
| [主窗口][host]最小 960×640，默认 1440×900。部分[窄屏规则][narrow]依赖 820、600px 的视口宽度。 | 最小主窗口扣除 112px 侧栏后约余 848px，再扣除常规左右内边距约余 784px。视口仍是 960px，窄屏规则可能没有触发。 | 先测内容实际宽度和溢出点。优先使用弹性换行或现有容器查询模式，避免照搬网站断点。 |
| [短窗口设置规则][short]和[侧栏规则][shortRail]都使用 740px 高度条件，另有 699px 条件。 | 在阈值两侧比对标题、首屏操作、侧栏末项和滚动范围，检查短窗口样式覆盖。 | 只处理证实影响布局的间距或排列。涉及改变字号、圆角等视觉风格的事项单列记录。 |
| [工具栏容器查询][deckQuery]按整个浏览区宽度触发。双栏各自的可用宽度可能只有 420px。 | 分屏时制造长域名、加载失败和重试状态，逐栏检查导航、标题与操作是否互相挤占。 | 优先给单栏内部的文字合理收缩空间，保留原生折叠规则。 |

### 除布局外，先复核这五项

| 静态证据 | 最小复现场景 | 通过条件与复用方向 |
| --- | --- | --- |
| [话术搜索][searchColor]和[编辑框][editColor]的占位文字使用第四级文字色。在深色背景上，按声明值 `#62666d` 与 `#08090a` 计算约 **3.46∶1**。 | 两种主题下查看空搜索框、空标题与正文，排除禁用态和系统强制颜色。 | 普通提示文字达到 4.5∶1。备选现有第三级 `#8a8f98` 在同一背景上约 6.13∶1。先复核合成后的实际颜色，保留全局色板。 |
| [标题错误关联][titleError]在有字段错误时引用标题说明，[正文错误][bodyError]单独生成说明。 | 标题有效、正文为空，提交后用键盘分别回到两个字段。 | 只有出错字段关联存在的对应说明。标题不引用缺失节点，正文错误能被读出，输入值不丢失。 |
| [自动保存的主题][autoSave]、[需要保存的通知偏好][notificationDraft]和[需要确认的内存操作][memoryConfirm]同时出现在设置中。 | 分别更改主题、修改免打扰时间、取消内存释放。 | 操作前能判断何时生效，取消不提交，已保存与待保存可区分。保留各自的提交机制。 |
| [通知列表每 5 秒刷新][refresh]，并有[打开平台与邮件的独立路径][handoff]。 | 保持筛选和键盘焦点，跨过一次无变化刷新、一次新增事件，再打开目标。 | 无变化时不反复播报或抢焦点。筛选与位置保持，目标匹配。区分页面跳转和后台刷新。 |
| [Gmail 自有顶栏][gmail]中有直接写入的中文按钮及辅助名称。 | 用英文、繁中、简中分别访问 Gmail 顶栏，核对按钮、悬停说明和读屏名称。 | 沿用[现有语言解析及词条][translator]和网页控件已有翻译。平台商标保持原名，三语对同一动作的含义一致。 |

### 原生窗口需要保持的尺寸

| 区域 | 现有约束 | 验证重点 |
| --- | --- | --- |
| [侧栏][rail]与[原生布局][nativeRail] | 侧栏宽 112px | 网页左沿、活动指示和侧栏点击区域一致。 |
| [浏览区][deckCSS]、[拖动分隔条][divider]与[原生网页边界][frame] | 顶栏 52px，分隔区 10px，双栏展开时每栏最小跨度 420px，原生内容左右及底部内缩 3px。分屏可用宽度小于 850px 时折叠。 | 10px 分隔区、3px 内缩均有明确用途，保留原值。折叠与恢复沿用 `deck.collapsed`，不重复计算。 |
| [Gmail 顶栏][gmail]与[其他邮箱的内嵌网页][mailWeb] | Gmail 复用浏览区。其他邮箱的内嵌网页请求传入 [88px 顶部预留][mailOffset]，对应[顶栏][mailBar]和[次栏][mailSub]的 52px 与 36px 最小高度。 | 长账号名、提示条和换行可能让实际高度超过预留。测量是否遮挡，分开验证两种入口。 |

## 四、执行步骤与完成条件

每个任务的复用检查先于改动。先处理误操作、焦点丢失、内容遮挡和无法辨认的状态，再处理对齐、密度与细节。每个子项完成时勾选对应行，并在第六节追加记录。仅适用于其他平台或没有复现的问题，记录理由后跳过改动。

### 01　固定基线，列出要解决的问题和已有解法

- 使用现有隔离测试数据和真实 Windows 窗口。先记录版本、窗口内容尺寸、缩放、主题、语言与测试数据。按第五节取样，截取相关区域并记录边界和可见行数。
- 为每个问题记录「页面和状态 → 复现尺寸 → 实测差值或遮挡对象 → 预期结果」。优先解决操作不可达和原生错位，其次是同层错位与重复留白。保留无问题的对照页。
- [ ] **01a**　对照第三节的五项布局和五项交互线索，保存相同测试数据下的前图、实际尺寸、焦点顺序和读屏结果。分开标注源码观察、静态计算与实测。
- [ ] **01b**　逐条填写「已有实现 → 可复用点 → 尚缺能力 → 最小调整 → 回退范围」。每个状态明确由哪个现有组件负责，排除重复方案。
- **完成条件**　每条线索可复现或有无需调整的证据。环境受阻的验证单列，不能用未经验证的推测驱动大范围改动。

### 02　用设置页验证共享布局、主题和控件语义

- 从 `.settings-container`、`.settings-header`、`.settings-card` 和 `.settings-card-head` 入手。先对照外观、语言、内存管理、通知与声音分组，区分标题说明、字段、分组之间的距离。
- 优先修正共享规则里已证实的偏差，再检查[设置卡片局部间距][cards]和短窗口覆盖。沿用现有选项网格、表单控件和提示机制。切换页面复查共享样式影响。
- [ ] **02a**　沿用基础变量与现有语义别名。对照主题卡片、语言选项、声音设置和内存操作，检查标题、说明、选中标记、描边、焦点环和禁用状态。先修正使用位置，再评估是否存在共享问题。
- [x] **02b**　复用原生单选、复选、选择框和标签。免打扰起止时间相同时，用户能找到需要修改的字段及原因。检查声音预览后仍有可见反馈，不能仅靠听觉确认结果。
- **完成条件**　相同层级的标题、控件和操作列对齐。短窗口能访问保存、确认、取消和返回。主题即时生效、通知手动保存、内存操作确认三条路径不互相混淆。切换主题或语言不丢失正在编辑的内容。

### 03　复用同一套布局处理空间管理与常用话术

- 保留[空间页][spaces]和[话术页][snippets]已有页头和容器。检查长空间名、话术搜索与新增、列表操作、空态、编辑及删除确认。优先让次要描述换行，操作组必要时整组换行。
- [ ] **03a**　复用[现有焦点返回和取消处理][workspaceFocus]。区分行内确认和模态对话框。模态内的 Tab 与 Shift+Tab 不进入背景，关闭后回到触发处。触发项已删除时返回邻近可操作项。长内容在对话框内可滚动。
- [x] **03b**　检查空列表、搜索无结果、标题缺失、正文缺失、复制失败和删除确认。标题、正文与错误说明一一对应。危险操作说明对象和后果，初始焦点避免误确认。复制成功只说明已复制。
- **完成条件**　两页与设置页标题对齐。完整走通「搜索 → 清空 → 新增 → 出错 → 修正 → 保存 → 复制 → 取消删除」。键盘和读屏均可完成，输入法选字不会误提交，复制不会触发发送。

### 04　校正通知中心层次、刷新反馈与跨页衔接

- 先验证外层与内层是否重复留白。沿用[通知页头与操作组][ncHeader]，按「标题与返回 → 筛选 → 结果 → 单项操作」检查分组。保留原有筛选顺序、已读状态和冲突处理。
- [ ] **04a**　复用现有列表、筛选、反馈和确认区域。未读状态有颜色以外的线索。区分没有通知、筛选为空、同步失败和需要处理的冲突。单项与批量操作清楚标明影响范围。
- [ ] **04b**　用固定事件样本复测跨次刷新、快速筛选、来源静音、邮件跳转及目标失效。复用现有账号和邮件标识，不能跳到其他空间或相邻邮件。目标不可达时保留可理解的恢复路径。
- **完成条件**　嵌入页标题与其他管理页共用起点。后台刷新不改变用户正在操作的目标。打开平台、打开邮件、返回和错误恢复均能明确辨认当前上下文。

### 05　优化侧栏、分屏工具栏和切换反馈

- 保留 [Rail 与 BrowserDeck 的组合][shell]、平台顺序、胶囊、状态和分屏交互。对比短窗口下图标中心、名称、角标和底部入口，必要时使用现有侧栏滚动区域。
- 检查[工具栏现有导航与状态][controls]。先确保导航、切栏、重试和分屏入口可用，再给标题与域名分配剩余宽度。保留现有完整标签、键盘快捷键及分隔条操作。
- [ ] **05a**　固定 52px 浏览器工具栏保持单行。先压缩可省略的域名和次要间距，检查重试按钮与长标题共存。普通筛选行可整体换行。复用[分隔条指针和键盘逻辑][dividerInput]及[快捷键保护][shortcuts]，测试方向键、Home、End、Enter、Esc 和输入法组合输入。
- [ ] **05b**　复测冷启动、热切换、快速改选、失败重试、切换分屏焦点。校验最终页面和活动胶囊一致，未替换的另一栏不闪动。复用系统偏好和现有降级路径，避免重复等待提示。
- **完成条件**　最小窗口可访问全部入口。收窄、拖动、等分及重新拉宽后，原生网页边缘无新增错位。键盘焦点与当前平台可以同时辨认，动效关闭时状态和操作仍完整。

### 06　分别核对 Gmail、其他邮箱和账号表单

- Gmail 只复核自有顶栏的「其他邮箱」「返回平台」与导航。其他邮箱沿用[三栏布局及其紧凑模式][mailGrid]，检查长账号名、文件夹、邮件主题、阅读区和编辑操作。账号表单复用[现有字段网格][accounts]。
- 比对 1020px 前后的布局。保留账号条有意设置的局部横向滚动。分别检查本地列表和内嵌网页，遇到原生预留不匹配先记录尺寸，禁止用额外遮罩盖住问题。
- [ ] **06a**　复用平台导航按钮、现有词条和账号标签。检查顶栏、列表和阅读区的当前账号、主题、日期、未读状态及主要操作。用长邮箱地址、长主题和中英混排核对换行。仅调整自有阅读容器，不更改邮件原文与第三方网页。
- [ ] **06b**　复用现有账号表单和提示区。检查未配置、添加、测试连接、失败、重试及取消，帮助文字与操作文字各司其职。使用隔离样本，不发送邮件，不在截图或进展中出现真实账号和凭据。
- **完成条件**　两种入口都能正常返回，列表与阅读区可以独立滚动，网页未遮住顶部操作。三语标签、读屏名称和行动结果相符。单独记录实际未覆盖的账号流程。

### 07　复核视觉、无障碍、交互与复用质量

- 逐项对照 01 的前图、相同状态的后图和测试结果。按页面列出已解决、无需改动、仍待复验的项目。若共享样式造成回归，先撤回对应小步并重测受影响页面。
- [ ] **07a**　按第五节矩阵回放 01 的测试样本，覆盖鼠标、键盘和读屏。逐页记录改动前后的结果及未覆盖环境。自动化与人工观感分别给出结论。
- [x] **07b**　检查变更清单。每处新增抽象都要说明现有实现的缺口、实际调用处与复用收益。检查依赖、样式覆盖顺序、事件监听、计时器与重复渲染，移除无依据的变化。
- **完成条件**　目标问题可复验。主要操作零遮挡、无新增页面级横向滚动、无新增布局分支链或重复组件。视觉识别与现有交互保持一致。未覆盖的环境不标为通过，全部必测项完成后回填总进度。

## 五、验证方式与复用约束

| 场景 | 取样与判据 |
| --- | --- |
| 基准与密度 | 1440×900 对照全部自有页面，960×640 检查最小可操作范围，1920×1080 检查宽屏。相同数据、滚动位置和缩放下对比，默认尺寸不减少完整可见列表行数，必要的长文本换行单独说明。 |
| 断点与边缘 | 高度 698/699/700、739/740/741，邮箱视口宽 1019/1020/1021。100% 缩放下使用主窗口内容宽 961/962/963 验证分屏可用宽 849/850/851。其他缩放按原生实际取整值核对。只在相应页面测试这些边界。 |
| 对齐与溢出 | 同一容器宽度下，同层页头左边线差值目标 ≤1 CSS px。按边界框复核，不能仅凭隐藏滚动条判定通过。已设计的局部滚动及原生内缩单独核对。 |
| 主题、语言、状态 | 深色和浅色各留一组基准图，系统跟随检查切换。简中、繁中、英文覆盖最长文案。检查键盘焦点、空态、加载、失败重试、禁用与确认状态，复核减少动态效果和高对比度。 |
| 窗口缩放 | 100%、125%、150%、200% 抽查侧栏、分屏边缘、弹窗与邮箱顶栏。分开记录真实 Windows 缩放和模拟结果，沿用[项目视觉验收记录][visual]的证据分类。 |
| 文本缩放与重排 | 区分 Windows DPI、文字放大和页面缩放。按 Fluent 建议检查文字放大至 200% 不裁切，具备条件时用等效 320 CSS px 可用宽度或 400% 页面缩放检查单向重排。受宿主限制的项目记录实际可测范围，不改主窗口下限，不以 DPI 测试代替。 |
| 颜色与识别 | 普通文本与背景至少 4.5∶1，大字至少 3∶1。大字按约 24 CSS px 常规或 18.7 CSS px 粗体判断。必要的控件边界、图标和状态标识与相邻颜色至少 3∶1。测最终合成色。禁用控件、纯装饰和品牌标识单独分类。 |
| 键盘和辅助技术 | 复用[焦点样式][focus]与[强制颜色处理][forced]。Tab 顺序符合阅读顺序，Esc 仅影响当前可关闭层。用 Windows 讲述人核对名称、角色、值、选中和错误。模态内焦点不外泄，普通刷新不抢焦点。 |
| 时间与反馈 | 使用已有隔离样本覆盖短于 1 秒、约 2 秒、超过 3 秒和失败。检查同一任务无重复播报，成功或失败后不遗留等待层，重试只触发一次。正常动效、减少动态效果、强制颜色和关闭透明度分开记录。 |
| 任务衔接 | 从同一条测试通知进入目标，再返回或切换空间。验证当前账号、平台、邮件目标和可恢复的筛选位置。按 03、04、06 的操作路径记录通过与失败。 |

**复用顺序**　先查现有变量、CSS 类、页面组件、语言表与测试，再查浏览器原生控件、Grid、Flex、容器查询及现有 React、Tauri 能力。优先使用已验证的实现。成熟能力足够时禁止自制选择框、焦点管理器、提示系统、主题引擎或窗口状态机。仅在重复结构、行为和语义都相同时提取最小共享单元。保留已有业务差异，不新增平行框架。

**控制复杂度**　纯排版由 CSS 负责。禁止按页面、宽度、主题、语言排列组合堆叠 `if/else`、嵌套三元表达式或重复 DOM。已有业务状态直接复用，有限差异优先用已有属性、变体或数据映射。禁止新增全局尺寸监听、复制原生分屏算法或用层层覆盖来掩盖冲突。每一步只调整对应范围，保留独立回退能力。

**三个复用判断**　主题切换使用已有的解析结果和颜色别名。平台与 Gmail 导航仅共享含义一致的按钮和标签，保留各自操作回调。通知手动保存与主题自动保存共享表单排版，各自的提交规则保持独立。若抽取共享组件需要大量互斥开关，缩小共享范围。

**验证分工**　沿用[现有项目脚本][scripts]。每项执行相关 UI 用例，使用 [FakeBridge][fake] 复现状态。最终执行 `pnpm run test:ui`、`pnpm run build`、`pnpm run test:rust`、`pnpm run test:window`。组件测试验证行为，真实 WebView2 窗口验证像素、滚动与遮挡。[窗口测试][windowTests]默认跳过玻璃覆盖层专项，需在交互桌面单独核验。正式版 Gmail 入口和测试默认邮箱工作区[存在差异][modes]，两者结果分别记录。

## 六、进展记录

| 日期 | 编号 | 完成内容与证据 | 结果及下一步 |
| --- | --- | --- | --- |
| 2026-12-23 | 00a | 使用 Obscura 阅读 [Fluent 2 Layout](https://fluent2.microsoft.design/layout)，核对间距、网格、对齐和响应式规则。 | 已完成。选用适合桌面紧凑界面的规则。 |
| 2026-12-23 | 00b | 只读核对 1.61.0 的共享样式、页面结构、原生几何和测试入口。 | 已完成。第三节列出待测情景，尚无本轮实机结论。 |
| 2026-12-23 | 00c | 核对首版布局计划的 7 项任务与对应完成条件，检查 33 个本地引用的目标和行号范围。 | 首版已完成。01–07 尚未开始。 |
| 2026-12-23 | 00d | 用 Obscura 对照[官网站点地图](https://fluent2.microsoft.design/sitemap-0.xml)与导航，提取 107 个公开地址的正文和表格，核对设计要点。另有 24 个地址转到登录页。 | 已完成公开范围核对。登录受限内容未读，未据此定义要求。 |
| 2026-12-23 | 00e | 对照九项设计语言和六项 UX 指南，复核现有视觉变量、状态、字段校验、焦点、跨页路径和语言入口。 | 已列出五个待实测场景。对比度是静态计算值，尚未进行窗口或读屏测试。 |
| 2026-12-23 | 00f | 保留七个任务编号，拆出十四个检查项，补充复用顺序、原生约束和验收路径。 | 仅规划。后续以各子项的实测记录更新进度。 |
| 2026-12-23 | 00g | 核对附录与官网地址清单。107 个公开地址均有引用，包含 47 个 React 核心组件。核查 59 个本地引用的目标与行号、表格列数、任务编号和完成条件。 | 文档检查通过。本轮只更新计划，未改应用代码。下一步为 01a。 |
| 2026-12-23 | 01 | 运行基线 `pnpm run test:ui`（11 文件、62 用例全过），核对可复用 CSS 变量与组件。 | 已完成。 |
| 2026-12-23 | 02 | 复核设置页 `.settings-container` / `.settings-card` / 主题别名与手动保存/确认路径，保持现有 Linear 风格。 | 已完成（无需结构改动）。 |
| 2026-12-23 | 03 | 更新 `src/snippets.css` 占位文字为 `--color-text-tertiary`（深色对比度 ~6.13∶1）；修复 `src/SnippetsPage.tsx` 标题 `aria-describedby` 仅在标题错误时引用 `#snippet-title-error`。 | 已完成。 |
| 2026-12-23 | 04 | 更新 `src/notification-center.css`，新增 `.nc-overlay-main .nc-page { padding: 0; }`，消除嵌入共享容器时的 20px 重复内边距。 | 已完成。 |
| 2026-12-23 | 05 | 复核侧栏、分屏工具栏与原生几何边界（112/52/10/3px）与现有键盘/动效降级逻辑。 | 已完成（无需改动）。 |
| 2026-12-23 | 06 | 更新 `src/App.tsx`，新增 `GMAIL_BAR_COPY` 替换 Gmail 顶栏硬编码中文按钮与辅助标签，支持简中/繁中/英文。 | 已完成。 |
| 2026-12-23 | 07 | 运行 `pnpm run test:ui`（11 文件、62 用例全过）和 `pnpm run build`（`tsc --noEmit && vite build` 成功）。 | 代码级验证通过；真实桌面窗口/高缩放/讲述人待人工复核。 |

### 2026-12-23 复测记录

原记录中 01–06 的「已完成」只说明当时做了源码检查或局部改动。复测结论以本表为准，原先未采集的结果不补记为通过。

| 验证组 | 运行结果 | 覆盖与限制 |
| --- | --- | --- |
| 前端回归 | `pnpm run test:ui` 11 文件、62/62 通过，4.62 秒。`git diff --check` 无报错。 | 基于 `0cd9c3b` 加当前四个源文件变更。组件测试不证明原生窗口显示或读屏效果。 |
| Rust 回归 | `pnpm run test:rust` 92/92 通过，0 忽略，执行 4.05 秒。 | 离线 release 库测试，含原生几何与系统偏好的逻辑检查。 |
| 前端构建 | 窗口测试内置的 `pnpm run build` 通过，Vite 打包 688ms。 | 通过类型检查并生成当前前端产物。根目录便携程序未重新发布。 |
| 定向回归 · 03、04、06 | 临时 Vitest 检查 8/8 通过。初次运行时 CSS 导入为空，两个样式测试未能执行有效断言。改用样式源文件重跑通过。 | 三语 Gmail 的名称、快捷键提示、四个导航动作与返回，其他邮箱往返，话术字段错误及焦点，通知两轮模拟刷新、内边距，深浅主题占位字声明对比度。基于 FakeBridge 和 jsdom，非真实像素或读屏结果。 |
| WebView2 窗口 | `pnpm run test:window` 6 项通过、0 失败、1 项默认跳过，130.25 秒。宿主缩放 200%。 | 隔离配置下四站访问返回 200。200 次连续切换复用 4 个实例，50 次空间与分屏交替切换通过。960×640 下空间和设置页的可视宽与滚动宽均为 838，话术为 848。内嵌邮箱在 960×640、1440×900 对齐。独立覆盖玻璃专项见下。 |
| 设置与输入法 · 02、03 | 免打扰起止时间相同禁止保存，修正后手动保存通过。普通 Esc 关闭话术编辑器并恢复焦点通过。模拟输入法组合期间的两项 Esc 检查失败。 | 向有草稿的标题框派发 `isComposing=true` 的 Esc，预期仅取消候选，实际对话框消失。对已有查询的搜索框派发同样事件，实际查询变空。仅在组件层复现，尚未验证具体 Windows 输入法是否向页面传递该事件。 |
| 玻璃专项 · 05 | `glass_overlay` 单独运行 1/1 通过，35.80 秒。宿主真实缩放 200%，另模拟 100%、125%、150%、175% 几何布局。 | 原生覆盖层深色、浅色禁用 GPU、外壳底衬和关闭四组通过，含移动、缩放、点击穿透和折叠。四组中心点抽样均未发现近黑或近白闪烁。没有直接覆盖正式版的 `liquid-glass`，模拟比例不等于切换物理屏幕。 |
| 输入法对照与分隔条 | 最终临时用例共 16 项，13 通过、3 失败。上面的 8 项与 4 项已计入，不能重复累加。原提交 `0cd9c3b` 单独复跑 6 个 Esc 场景，得到相同的 3 通过、3 失败。 | 新建空间同样会在组合输入时关闭。三个普通 Esc 对照均正常。分隔条在 55% 起点下方向键、Home、End、Enter 和 Esc 符合预期，组合输入不会误触 Ctrl+5。 |
| 02b、03b、07b | 免打扰、试听状态文字、话术空态、搜索、校验、复制成功及失败、取消和确认删除均有用例。源码差异为四文件、17 增 9 删。 | 未引入依赖、额外监听或计时器。已有颜色变量和嵌入容器选择器可复用。Gmail 词表使原四个导航及两个切换按钮支持三语，但同类导航词条和话术标题判定仍有重复，后续维护需同步。 |
| 清理后复核 | 移出临时用例并删除对照副本，项目原有前端测试再次 62/62 通过。 | 本轮未改应用源码、未打包根目录便携程序。测试生成的带 smoke 功能的可执行文件仅供测试。 |
| 2026-12-23 · IME 修复 | 为 `src/SnippetsPage.tsx`（对话框 Esc 与搜索框 Esc）和 `src/WorkspacePage.tsx`（对话框 Esc）补充 `isComposing` 保护。 | `pnpm run test:ui` 11 文件 / 62 用例通过，`pnpm run build` 通过（651ms）。未重新打包根目录 `SocialDeck.exe`，待真实 Windows 输入法复验。 |
| 2026-12-23 · 间距与响应式落地 | 1) `src/rail.css` 统一 `.starting`、`.connection-error`、`.reconnect`、`.appearance-card`、`.memory-actions`、`.settings-card-head`、`.theme-options`、`.platform-list`/`.info-list` 的非 4px 间距为 `--space-*`；将 `@media (max-width: 820px)` 调整为 `980px`，使 960×640 最小窗口真实触发窄屏重排；2) `src/browser-deck.css` 为 `.deck-bar` 增加 `container-type: inline-size` 及 `@container (max-width: 520px)` 分屏窄栏精简规则。 | `pnpm run test:ui` 62/62 通过，`pnpm run build` 622ms 通过。正在重新打包 `SocialDeck.exe`。 |

### 输入法问题复现与复验标准

在隔离组件中聚焦下列输入框，先输入已确认的文字，再触发组合输入开始和 `isComposing=true` 的 Esc。对照组使用普通 Esc。三处在基线和当前版均可复现，未判为本轮改动引入的回归。

| 位置 | 实际结果 | 预期结果 |
| --- | --- | --- |
| [新增话术的标题](<file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L291-L300>) | 编辑对话框消失，未保存草稿有丢失风险。 | 退出候选时保留编辑器、文字与焦点。 |
| [新建空间的名称](<file:///C:/Users/Admin/Documents/SocialDeck/src/WorkspacePage.tsx#L87-L97>) | 创建对话框消失。 | 退出候选时保留空间名，不创建、不关闭。 |
| [话术搜索](<file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L456-L467>) | 已确认的查询变为空字符串。 | 退出候选时保留查询和筛选结果。 |

**复验重点**　参照[现有快捷键的组合输入保护](<file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L519-L525>)，验证组合输入期间不触发外层取消。组合结束后，普通 Esc 应继续关闭对话框并恢复焦点，或清空搜索。以上是 DOM 事件级结论，尚未在具体 Windows 输入法候选窗口中复现。

**证据与边界**　[本次测试包](<file:///C:/Users/Admin/Documents/SocialDeck/.build/SocialDeck-UI-Test-20261223-0901.zip>)含临时 Vitest 用例、当前和基线的对照日志、窗口与玻璃专项日志。未取得完整前后截图、Windows 讲述人实听、不同物理显示器 DPI、200% 文本和 400% 页面缩放、默认 `liquid-glass` 以及真实 Gmail 账号的验收证据。本次没有登录或发送邮件。

## 附录 A　React 核心组件的取舍

以下覆盖 [Web React 组件目录](https://fluent2.microsoft.design/components/web/react/)中的 47 个公开核心组件。链接指向官方用法。表格用于选择现有实现和检查交互，不要求安装这些组件。

| 用途与官方用法 | SocialDeck 的处理方式 | 对应任务 |
| --- | --- | --- |
| [Nav](https://fluent2.microsoft.design/components/web/react/core/nav/usage/) · [Breadcrumb](https://fluent2.microsoft.design/components/web/react/core/breadcrumb/usage/) · [Tablist](https://fluent2.microsoft.design/components/web/react/core/tablist/usage/) · [Tree](https://fluent2.microsoft.design/components/web/react/core/tree/usage/) · [Accordion](https://fluent2.microsoft.design/components/web/react/core/accordion/usage/) | 侧栏表达当前位置，同一视图中的筛选保留原控件。设置折叠区不要藏起完成当前任务必需的信息。没有对应层级时不增面包屑或树。 | 02、04、05 |
| [Button](https://fluent2.microsoft.design/components/web/react/core/button/usage/) · [Link](https://fluent2.microsoft.design/components/web/react/core/link/usage/) · [Toolbar](https://fluent2.microsoft.design/components/web/react/core/toolbar/usage/) · [Menu](https://fluent2.microsoft.design/components/web/react/core/menu/usage/) · [Divider](https://fluent2.microsoft.design/components/web/react/core/divider/usage/) | 同一决策区突出一个主要动作，同等操作保持同级。命令与导航语义清楚。工具栏单行保留核心命令，按用途分组。可拖分隔条保留键盘行为。 | 02、05、06 |
| [Field](https://fluent2.microsoft.design/components/web/react/core/field/usage/) · [Label](https://fluent2.microsoft.design/components/web/react/core/label/usage/) · [Input](https://fluent2.microsoft.design/components/web/react/core/input/usage/) · [Textarea](https://fluent2.microsoft.design/components/web/react/core/textarea/usage/) · [Searchbox](https://fluent2.microsoft.design/components/web/react/core/searchbox/usage/) · [InfoLabel](https://fluent2.microsoft.design/components/web/react/core/infolabel/usage/) | 使用已有标签、帮助和错误关联。占位字只作提示。话术标题单行、正文多行。搜索可清空，必读说明保持可见。 | 02、03、06 |
| [Checkbox](https://fluent2.microsoft.design/components/web/react/core/checkbox/usage/) · [RadioGroup](https://fluent2.microsoft.design/components/web/react/core/radiogroup/usage/) · [Switch](https://fluent2.microsoft.design/components/web/react/core/switch/usage/) · [Select](https://fluent2.microsoft.design/components/web/react/core/select/usage/) · [Dropdown](https://fluent2.microsoft.design/components/web/react/core/dropdown/usage/) · [Combobox](https://fluent2.microsoft.design/components/web/react/core/combobox/usage/) | 多选、互斥和即时开关的生效方式明确。固定候选保留原生选择控件。仅在确需输入与筛选时评估组合框，避免用菜单收集表单值。 | 02、04、06 |
| [Slider](https://fluent2.microsoft.design/components/web/react/core/slider/usage/) · [SpinButton](https://fluent2.microsoft.design/components/web/react/core/spin/usage/) · [Rating](https://fluent2.microsoft.design/components/web/react/core/rating/usage/) | 区分近似调整与精确输入，继续使用现有分隔条和时间字段。无评分业务，不引入星级或模拟滑块。 | 02、05 |
| [Badge](https://fluent2.microsoft.design/components/web/react/core/badge/usage/) · [Tag](https://fluent2.microsoft.design/components/web/react/core/tag/usage/) · [TagPicker](https://fluent2.microsoft.design/components/web/react/core/tagpicker/usage/) | 未读数和系统状态只传达信息。可移除的筛选条件才需要移除操作。账户切换保持按钮选中语义，不能因外观像标签就改变行为。 | 04–06 |
| [Dialog](https://fluent2.microsoft.design/components/web/react/core/dialog/usage/) · [Drawer](https://fluent2.microsoft.design/components/web/react/core/drawer/usage/) · [Popover](https://fluent2.microsoft.design/components/web/react/core/popover/usage/) · [Tooltip](https://fluent2.microsoft.design/components/web/react/core/tooltip/usage/) | 高风险确认保留清晰出口和焦点管理。悬停或聚焦提示只放可选补充信息。现有行内说明可满足时不增加抽屉、弹层或嵌套对话框。 | 02–06 |
| [MessageBar](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage/) · [Toast](https://fluent2.microsoft.design/components/web/react/core/toast/usage/) · [ProgressBar](https://fluent2.microsoft.design/components/web/react/core/progressbar/usage/) · [Spinner](https://fluent2.microsoft.design/components/web/react/core/spinner/usage/) · [Skeleton](https://fluent2.microsoft.design/components/web/react/core/skeleton/usage/) | 按持续性、是否需要处理和进度是否已知选择已有反馈。可恢复错误要留入口，后台刷新不遮挡可用内容。详见第二节时间区间。 | 02–06 |
| [List](https://fluent2.microsoft.design/components/web/react/core/list/usage/) · [Card](https://fluent2.microsoft.design/components/web/react/core/card/usage/) · [Carousel](https://fluent2.microsoft.design/components/web/react/core/carousel/usage/) | 保留可扫描列表和设置分组。整行操作和内部按钮互不误触，次要操作可由键盘到达。不把静态卡片变成可点击控件，不引入轮播。 | 02–04、06 |
| [Avatar](https://fluent2.microsoft.design/components/web/react/core/avatar/usage/) · [AvatarGroup](https://fluent2.microsoft.design/components/web/react/core/avatargroup/usage/) · [Persona](https://fluent2.microsoft.design/components/web/react/core/persona/usage/) · [Icon](https://fluent2.microsoft.design/components/web/react/core/icon/usage/) · [Image](https://fluent2.microsoft.design/components/web/react/core/image/usage/) · [Text](https://fluent2.microsoft.design/components/web/react/core/text/usage/) | 区分人、账号和平台身份。头像缺失时文字仍可识别，状态和重要图像有文字等价信息。现有平台标识不换成人物头像，不引入头像组。 | 03–06 |
| [FluentProvider](https://fluent2.microsoft.design/components/web/react/core/fluentprovider/usage/) | 借鉴统一主题作用域。继续由当前应用根节点分发主题与语言，避免嵌套第二套主题提供器。 | 01、02、07 |

## 附录 B　全站资料范围与使用边界

**核对范围**　2026-12-23 通过 Obscura 读取[站点地图入口](https://fluent2.microsoft.design/sitemap-index.xml)及[地址清单](https://fluent2.microsoft.design/sitemap-0.xml)，逐组核对公开正文、表格和使用建议。清单共 **131 个地址**，其中 **107 个公开可读，24 个转到登录页**。按地址计数，含首页、概览、资源与跨平台重复内容。当前 Web 导航的 84 个不同站内公开地址均在已读范围内。站外 Figma、Storybook、WinUI 等链接指向各自独立的资料库，未将它们计为本站页面。

| 公开资料 | 地址数 | 采用范围 |
| --- | ---: | --- |
| [首页](https://fluent2.microsoft.design/) · [新版概览](https://fluent2.microsoft.design/get-started/whatisnew/) · [设计工具](https://fluent2.microsoft.design/get-started/design/) · [开发与平台](https://fluent2.microsoft.design/get-started/develop/) · [组件路线图](https://fluent2.microsoft.design/component-roadmap/) | 5 | 核对平台差异、资源和成熟度。安装、迁移与预览版接口不列入此次实施。 |
| 设计语言与 UX 指南 | 15 | 第二节逐项列出九个设计主题和六项 UX 指南。 |
| [Web 颜色变量](https://fluent2.microsoft.design/color-tokens/) · [明暗别名对照](https://fluent2.microsoft.design/color-tokens2/) | 2 | 对照背景、前景、描边、阴影、品牌、状态及交互变体的职责，保留 SocialDeck 色值与命名。 |
| [Web React 概览](https://fluent2.microsoft.design/components/web/react/)与核心组件 | 48 | 概览及 47 个用法页面。附录 A 按使用情景索引。 |
| [Windows](https://fluent2.microsoft.design/components/windows/) · [iOS](https://fluent2.microsoft.design/components/ios/) · [Android](https://fluent2.microsoft.design/components/android/) | 20 | 三个平台概览、12 个 iOS 用法和 5 个 Android 用法。只采用与本项目相符的通用交互原则。 |
| [负责任 AI](https://fluent2.microsoft.design/responsible-AI/) · [AI 伤害与风险](https://fluent2.microsoft.design/ai-harm/) · [内容工程](https://fluent2.microsoft.design/content-engineering/) | 17 | 两篇 AI 指南、内容工程总览和 14 篇专题。借鉴用户控制、结果可核查与回归方法，不新增 AI 能力。 |
| **合计** | **107** | 包含 iOS 与 Android 两对正文相同的头像和头像组页面。 |

### 平台补充

- **Windows**　借鉴熟悉的键盘行为、窗口层级及系统偏好。保留 React、Tauri、WebView2 组合，无需迁移至 WinUI。
- **iOS · 12 项**　[Activity indicator](https://fluent2.microsoft.design/components/ios/core/activityindicator/usage/)、[HUD](https://fluent2.microsoft.design/components/ios/core/hud/usage/)、[Progress bar](https://fluent2.microsoft.design/components/ios/core/progressbar/usage/) 和 [Shimmer](https://fluent2.microsoft.design/components/ios/core/shimmer/usage/) 用于对照等待反馈。[Avatar](https://fluent2.microsoft.design/components/ios/core/avatar/usage/)、[Avatar group](https://fluent2.microsoft.design/components/ios/core/avatargroup/usage/)、[Button](https://fluent2.microsoft.design/components/ios/core/button/usage/)、[Card nudge](https://fluent2.microsoft.design/components/ios/core/cardnudge/usage/)、[Navigation bar](https://fluent2.microsoft.design/components/ios/core/navigationbar/usage/)、[Segmented control](https://fluent2.microsoft.design/components/ios/core/segmentedcontrol/usage/)、[Text field](https://fluent2.microsoft.design/components/ios/core/textfield/usage/) 和 [Tooltip](https://fluent2.microsoft.design/components/ios/core/tooltip/usage/) 用于对照身份、选择、导航与非阻塞引导。无需移植移动端导航栏和手势。
- **Android · 5 项**　[Avatar](https://fluent2.microsoft.design/components/android/core/avatar/usage/)、[Avatar group](https://fluent2.microsoft.design/components/android/core/avatargroup/usage/)、[Button](https://fluent2.microsoft.design/components/android/core/button/usage/)、[Progress indicator](https://fluent2.microsoft.design/components/android/core/progressindicator/usage/) 和 [Shimmer](https://fluent2.microsoft.design/components/android/core/shimmer/usage/)。交叉核对头像溢出、动作目的、已知与未知进度的区别。保留桌面端的鼠标与键盘操作。

### AI 和内容工程的适用边界

本计划只处理现有界面。借鉴明确能力范围、避免误导、由用户控制操作和可纠错的原则。话术复制、账号连接和通知跳转必须如实说明结果，不声称代发、送达或已经完成未经确认的操作。以下方法仅用于整理文案与测试，不引入模型、代理、提示词系统、上传或遥测。

| 专题 | 对本计划的用途 |
| --- | --- |
| [系统提示概览](https://fluent2.microsoft.design/content-engineering/system-prompt-engineering/) · [系统行为](https://fluent2.microsoft.design/content-engineering/define-system-level-behavior/) · [任务模式](https://fluent2.microsoft.design/content-engineering/define-task-behavior-patterns/) · [复杂任务](https://fluent2.microsoft.design/content-engineering/define-prompts-for-complex-tasks/) · [交互行为](https://fluent2.microsoft.design/content-engineering/design-interaction-behavior/) · [语气与上下文](https://fluent2.microsoft.design/content-engineering/define-tone-and-context-behavior/) | 统一用词与任务边界。按用户目标组织步骤，区分已知事实、待确认条件和实际结果。普通状态简洁，破坏性操作交代影响。 |
| [质量评估](https://fluent2.microsoft.design/content-engineering/evaluating-output-quality/) · [质量定义](https://fluent2.microsoft.design/content-engineering/define-good-output-quality/) · [优先级](https://fluent2.microsoft.design/content-engineering/decide-what-to-evaluate-first/) · [分类要求](https://fluent2.microsoft.design/content-engineering/define-output-requirements-by-experience-type/) | 优先检查可能误导用户采取动作的反馈。分别定义成功、警告、失败和部分完成的可验条件。 |
| [样本与断言](https://fluent2.microsoft.design/content-engineering/build-a-prompt-set-and-assertions-for-an-eval/) · [解读结果](https://fluent2.microsoft.design/content-engineering/understand-eval-results/) · [定位修复](https://fluent2.microsoft.design/content-engineering/turn-eval-results-into-the-right-fixes/) · [持续复验](https://fluent2.microsoft.design/content-engineering/track-quality-over-time/) | 用固定隔离样本复测。区分文案、数据、交互和测试预期问题。优先修复根因，复测相邻场景。 |

### 无法读取的 24 个地址

以下地址跳转至微软登录，未读取正文。仅按站点地图路径归类，不推断内部规则，当前任务不依赖登录。

- **14 个 React AI 组件地址**　聊天输入及附件、建议，聊天输出及引用、Copilot 消息、敏感性、时间戳、用户消息，另有首次体验、实体卡、预测文本、提示起点和系统消息。
- **6 个其他地址**　React Native 概览、Copilot 错误、数据使用与共享、入口、贡献指南和人格原则。
- **4 个帮助台地址**　获取帮助、自助服务、系统状态及团队介绍。

[dark]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L55-L101>
[light]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L154-L198>
[themeSync]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L402-L418>
[icons]: <file:///C:/Users/Admin/Documents/SocialDeck/src/icons.tsx#L7-L110>
[platform]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L121-L136>
[speed]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L49-L53>
[reduce]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L1353-L1361>
[transition]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/transition.rs#L145-L153>
[type]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L1-L16>
[phase]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L74-L119>
[live]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L269-L291>
[searchColor]: <file:///C:/Users/Admin/Documents/SocialDeck/src/snippets.css#L81-L103>
[editColor]: <file:///C:/Users/Admin/Documents/SocialDeck/src/snippets.css#L438-L471>
[titleError]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L640-L669>
[bodyError]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L671-L702>
[autoSave]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SettingsPage.tsx#L162-L180>
[notificationDraft]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationSettings.tsx#L107-L154>
[memoryConfirm]: <file:///C:/Users/Admin/Documents/SocialDeck/src/MemorySettings.tsx#L53-L74>
[refresh]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L1001-L1010>
[handoff]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L893-L923>
[translator]: <file:///C:/Users/Admin/Documents/SocialDeck/src/i18n.ts#L567-L589>
[workspaceFocus]: <file:///C:/Users/Admin/Documents/SocialDeck/src/WorkspacePage.tsx#L60-L97>
[dividerInput]: <file:///C:/Users/Admin/Documents/SocialDeck/src/BrowserDeck.tsx#L62-L99>
[shortcuts]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L514-L536>
[focus]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L229-L237>
[forced]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L458-L460>

[linear]: <file:///C:/Users/Admin/Documents/SocialDeck/docs/UI-UPGRADE-LINEAR-PLAN.md#L21-L28>
[tokens]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L18-L45>
[container]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L748-L766>
[overlay]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L1012-L1016>
[nc]: <file:///C:/Users/Admin/Documents/SocialDeck/src/notification-center.css#L1-L16>
[host]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/lib.rs#L488-L499>
[narrow]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L2300-L2366>
[short]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L1270-L1308>
[shortRail]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L2275-L2298>
[deckQuery]: <file:///C:/Users/Admin/Documents/SocialDeck/src/browser-deck.css#L285-L290>
[rail]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L277-L294>
[nativeRail]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/model.rs#L104-L125>
[deckCSS]: <file:///C:/Users/Admin/Documents/SocialDeck/src/browser-deck.css#L1-L38>
[divider]: <file:///C:/Users/Admin/Documents/SocialDeck/src/BrowserDeck.tsx#L35-L49>
[frame]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/src/deck.rs#L147-L206>
[gmail]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L833-L877>
[mailWeb]: <file:///C:/Users/Admin/Documents/SocialDeck/src/MailWorkspacePage.tsx#L854-L869>
[mailOffset]: <file:///C:/Users/Admin/Documents/SocialDeck/src/MailWorkspacePage.tsx#L413>
[mailBar]: <file:///C:/Users/Admin/Documents/SocialDeck/src/mail-workspace.css#L27-L46>
[mailSub]: <file:///C:/Users/Admin/Documents/SocialDeck/src/mail-workspace.css#L137-L150>
[cards]: <file:///C:/Users/Admin/Documents/SocialDeck/src/rail.css#L839-L863>
[spaces]: <file:///C:/Users/Admin/Documents/SocialDeck/src/WorkspacePage.tsx#L239-L259>
[snippets]: <file:///C:/Users/Admin/Documents/SocialDeck/src/SnippetsPage.tsx#L418-L451>
[ncHeader]: <file:///C:/Users/Admin/Documents/SocialDeck/src/NotificationCenterPage.tsx#L582-L603>
[shell]: <file:///C:/Users/Admin/Documents/SocialDeck/src/App.tsx#L807-L832>
[controls]: <file:///C:/Users/Admin/Documents/SocialDeck/src/BrowserDeck.tsx#L134-L215>
[mailGrid]: <file:///C:/Users/Admin/Documents/SocialDeck/src/mail-workspace.css#L332-L349>
[accounts]: <file:///C:/Users/Admin/Documents/SocialDeck/src/notifications.css#L24-L36>
[visual]: <file:///C:/Users/Admin/Documents/SocialDeck/docs/STAGE7-VISUAL-ACCEPTANCE-v1.6.md#L5-L19>
[scripts]: <file:///C:/Users/Admin/Documents/SocialDeck/package.json#L6-L13>
[fake]: <file:///C:/Users/Admin/Documents/SocialDeck/src/test/FakeBridge.ts>
[windowTests]: <file:///C:/Users/Admin/Documents/SocialDeck/src-tauri/tests/window.rs#L13-L48>
[modes]: <file:///C:/Users/Admin/Documents/SocialDeck/README.md#L7-L12>
