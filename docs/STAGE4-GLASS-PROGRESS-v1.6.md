# SocialDeck 1.6 阶段 4 玻璃过渡验证

2026-12-22 · `feature/v1.6-startup-rust-astra` · Windows 11，实际桌面缩放 200%

**状态：原型已实现，可见窗口专项通过，性能验收未通过。** 已按要求停止测试并关闭临时服务，未覆盖项目根目录的程序。

## 技术选择

采用方案 A。在 Windows 允许动画和透明效果时，使用宿主拥有的透明窗口，在当前网页内部显示 150 ms 渐隐，起始透明层不透明度为 54/255。用石墨灰或冷白渐变和 1 物理像素边缘高光保持文字清晰。窗口只绘制自身材质，不做实时模糊，不截取网页或缓存聊天、邮件画面。

- [原生过渡](../src-tauri/src/transition.rs)在 UI 线程复用一个无激活、点击穿透的分层窗口。使用单调时钟和单个窗口计时器，下一次切换直接替换当前目标。过期请求、回滚、最小化和退出会收起覆盖层。应用只在切换或布局更新时读取系统设置，设置改变时正在运行的原生过渡会停止。
- [面板布局](../src-tauri/src/manager/panes.rs)沿用已有 `Layout::frame`、`mail_frame`、焦点转移和过期请求检查。在原生页面显隐之前定位材质，布局提交无需等待动画。左右两栏同时可见时，仅转移焦点不会触发遮罩。副站恢复保留当时的面板，避免把已打开的邮箱或设置强行切回网页。
- [侧栏](../src/App.tsx)按现有选中状态移动单个装饰胶囊，[样式](../src/rail.css)复用主题色、150 ms 时长和缓动。焦点描边在材质范围外。普通邮箱在 shell 内容区渐隐，内嵌网页邮箱使用原生层。
- 复用现有 `windows-sys` 的 GDI 和 Registry 功能、原有快照通道和本地测试服务器。未添加第三方包、远程权限或新的 IPC 命令。

## 如何切换和回退

启动前可设置进程环境变量 `SOCIALDECK_GLASS_TRANSITION`。未指定时尝试 `native-overlay`。`shell-backdrop` 只在 shell 底衬、边缘和侧栏呈现效果，无法盖住已显示的 WebView2。`off` 保留静态选中态。原生窗口不可用时回退到底衬。关闭系统透明效果、关闭客户端动画或无法读取设置时停用玻璃过渡，CSS 同时遵守 `prefers-reduced-motion`。

这台电脑的 `EnableTransparency` 为 0。未改动系统设置。以下可见窗口测试只在 smoke 构建加本地回环页面时模拟启用。常规构建仍遵循 Windows 设置。

## 可见窗口验证

在项目根目录执行以下命令。测试打开四个短时隔离窗口，每个窗口使用新临时目录，退出后清理。

```powershell
pnpm run build
cargo test --manifest-path src-tauri/Cargo.toml --release --locked --offline --features smoke --target-dir src-tauri/target --test window glass_overlay -- --ignored --nocapture
```

[测试页](../src-tauri/tests/fixture/mod.rs)从首帧开始使用统一底色。[探针](../src-tauri/src/smoke/glass.rs)先核对回环地址，校准两个已加载页面，再在命中测试子窗口时采样一个中心点，仅统计亮度变化和接近黑白的次数。未保存截图。初版探针在隐藏页面上临时设置底色，禁用 GPU 时 28 次采样中有 1 个异常点，原因未定。改用固定底色并校准两页后，沿用相同的亮度判定范围 24–231，结果如下。

| 模式 | 最终复验采样数 | 符合主题的明暗变化 | 近黑或近白 |
| --- | ---: | ---: | ---: |
| 深色原生层，默认 GPU | 42 | 17 | 0 |
| 浅色原生层，传入 `--disable-gpu` | 27 | 11 | 0 |
| 仅 shell 底衬 | 45 | 0 | 0 |
| 关闭 | 46 | 0 | 0 |

两组原生模式均通过窗口层级、中心点穿透、覆盖层未取得键盘焦点、动画中移动及缩放、快速改选、单栏、分屏和窄窗折叠检查。测试同时核对侧栏胶囊和选中按钮边界。100%、125%、150%、175% 使用模拟布局比例驱动真实 WebView2 和透明窗口并读回物理边界，均一致。系统实际 DPI 仅测试 200%。

## 性能

复用阶段 3 的 88 字节 HTTP/1.1 `no-store` 回环页和 [性能脚本](../tests/performance.ps1)。设置 `SOCIALDECK_LOCAL_PORT=8765`、`SOCIALDECK_GLASS_PROBE=1`、`SOCIALDECK_GLASS_TRANSITION=native-overlay`，在可见测试窗口各跑一轮。脚本计时到侧栏 `aria-pressed` 提交，不包含整个动画时长。

| 条件 | 切换次数 | 中位数 | P95 | 最大值 | 超过 200 ms | 空闲工作集 MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 默认 GPU | 200 | 27.30 ms | 30.50 ms | 35.30 ms | 0 | 853.9–885.3 |
| WebView2 `--disable-gpu` | 200 | 37.30 ms | 42.00 ms | 43.90 ms | 0 | 866.3–929.9 |

两轮均通过。报告分别为 `.build/perf-stage4-glass.json`、`.build/perf-stage4-glass-software.json`。这两轮在最后的邮箱样式及底衬键调整之前执行。阶段 3 的历史偶发长延迟仍需独立观察。不同窗口可见性及单轮数据不支持推断性能提升比例。

### 最终代码复测记录

| 条件 | P95 | 最大值 | 判定 |
| --- | ---: | ---: | --- |
| 默认 GPU，原生层 | 36.40 ms | 4201.80 ms | 1 次超 200 ms，失败 |
| `--disable-gpu`，原生层 | 43.80 ms | 51.40 ms | 通过 |
| 交替对照 1，关闭 | 40.20 ms | 45.20 ms | 通过 |
| 交替对照 2，原生层 | 33.40 ms | 4257.20 ms | 1 次超 200 ms，失败 |
| 交替对照 3，关闭 | 8.90 ms | 47.30 ms | 空闲采样后窗口检查失败 |
| 交替对照 4，原生层 | — | — | 窗口检查失败，未生成切换汇总 |

最后两轮均在 `src-tauri/src/smoke.rs:71` 的 `Layout::new(size, scale).unwrap()` 遇到无效布局并中断。两次长延迟的原因未确认，现有数据不足以排除原生层影响。原始结果保留于 `.build/perf-stage4-final*.json` 和 `.build/perf-stage4-pair-*.json`。按要求停止复测，保留失败判定。

## 回归记录

- 首轮常规窗口回归出现分屏从设置返回后活动栏为 Telegram，X 的后退按钮未启用。后台宿主现在忽略 WebView2 的 `GotFocus` 信号。新增窗口尺寸恢复、关闭设置后的活动栏断言，完整复跑通过 6/6。可见窗口专项按需单独执行并通过。外网 WhatsApp 和 Instagram 首次为 Partial，前台重试后均为 Ready。
- `pnpm run build` 通过，首包 JS 287.70 kB、CSS 47.01 kB。`pnpm run test:ui` 通过 62/62。Rust release 单测通过 91/91，格式检查和 smoke 全目标 Clippy `-D warnings` 通过。

## 验收范围

中心点抽样无法排除其他位置或两次采样之间的闪烁。命中检查未覆盖真实鼠标滚轮、中文输入法组合输入和持续键入。仍需实际 150% 桌面、跨屏 DPI 变化、远程桌面和冷网页肉眼验收。关闭 GPU 的测试只向 WebView2 传入禁用参数，不改变 Windows 桌面合成器，也没有测量每帧呈现时间。
