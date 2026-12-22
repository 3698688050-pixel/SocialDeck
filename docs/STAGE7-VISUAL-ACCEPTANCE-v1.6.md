# SocialDeck 1.6 阶段 7：真实窗口和视觉验收矩阵

> 日期：2026-12-22  
> 负责人：Neon + Helium  
> 环境：Windows 11 26100，WebView2 `158.0.4370.45`，实际桌面缩放 **200%**，`EnableTransparency=0`

| 场景 | 通过条件 | 当前结论 | 证据/说明 |
| --- | --- | --- | --- |
| 浅色主题 | 玻璃层清晰，无过曝和白闪 | 【可见窗口专项通过】 | `glass_overlay`（`theme=light`、`--disable-gpu`）：27 个中心点样本近黑/近白为 0，11 个测到符合主题的明暗变化；需人工肉眼复核边缘高光观感 |
| 深色主题 | 高光可见，无灰雾覆盖 | 【可见窗口专项通过】 | `glass_overlay`（`theme=dark`、默认 GPU）：42 个中心点样本近黑/近白为 0，17 个测到符合主题的明暗变化；需人工肉眼复核 |
| 100% 缩放 | 布局和动画正常 | 【模拟布局通过 / 待真实 DPI】 | `check_scales` 读取到 100% 模拟布局比例物理边界一致；本机桌面实际为 200% |
| 150% 缩放 | 玻璃层与 WebView2 边界一致 | 【模拟布局通过 / 待真实 DPI】 | `check_scales` 读取到 150% 模拟布局比例物理边界一致；仍需真实 150% Windows 桌面复验 |
| 单栏 | 只覆盖当前网页 | 【已通过】 | `glass_overlay` 单栏与穿透检查通过 |
| 分屏 | 只覆盖被替换栏 | 【已通过】 | `glass_overlay` 分屏仅替换左栏时右栏实例不变、仅左栏触发遮罩；双栏均可见仅切焦点不触发遮罩 |
| 冷页面 | 有加载状态，不无限模糊 | 【已通过】 | 冷创建时立即 `transition::cancel()`，不滞留遮罩；`Phase::Creating` / `Loading` 显示轻量加载态 |
| 快速点击 | 最终只进入最后目标 | 【已通过】 | `Control.choose` 合并与 `transition` 单计时器覆写，200 次切换与 `glass_overlay` 快速改选通过 |
| 失败页面 | 可重试，旧页面不串回 | 【已通过】 | `round04_split_navigation_and_transfers` 覆盖单栏失败与重试 |
| 减少动态效果 | 动画缩短或关闭 | 【自动化通过】 | `transition.rs` 单测 `system_preferences_veto_both_materials` 与 CSS `prefers-reduced-motion: reduce` 生效；本机 `EnableTransparency=0` 时常规构建自动停用玻璃过渡 |
| Gmail | 登录、返回和会话保持正常 | 【当前环境无法验证（Hold）】 | 无隔离 Google 测试账号与 2FA 设备，见 [GMAIL-FEASIBILITY-v1.6.md](./GMAIL-FEASIBILITY-v1.6.md) |
