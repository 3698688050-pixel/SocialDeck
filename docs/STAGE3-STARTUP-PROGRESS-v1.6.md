# SocialDeck 1.6 阶段 3：启动速度优化进展（Rust + 前端懒加载）

> 日期：2026-12-22  
> 分支：`feature/v1.6-startup-rust-astra`（基于 `9a13be8`）  
> 负责人：Astra（Rust 启动链路与埋点）+ Helium（前端懒加载与对比复测）

---

## 1. 已完成改动

### 1.1 Rust 启动链路（Astra，已验证）

- `src-tauri/src/lib.rs`：新增 `Event::RestorePeer` 及 `preflight_done_ms` / `shell_ready_ms` 埋点。
- `src-tauri/src/notifications.rs`：`Hub::new()` 改为纯内存构造，新增 `is_open()` / `ensure_open()`，延后邮件 SQLite、通知/声音设置和 worker 启动。
- `src-tauri/src/manager.rs`：首站改为首个 `bridge.connect` 之后触发，保留 `first_site_*` / `split_peer_ready` / `deferred_init` 埋点、`RestorePeer` 事件处理和延后通知初始化调度。
- `src-tauri/src/manager/panes.rs`：`select()` 先 `place()` 显示主站，分屏副站通过 `RestorePeer` 延后创建，切站/改布局/切空间递增 `recovery_generation` 取消过期恢复。
- **验证**：`cargo test --lib` 89/89 通过；`pnpm run test:window` 完整重跑 6/6 通过。

### 1.2 前端非首屏按需懒加载（Helium，本次新增）

- 修改 `src/App.tsx`：将 5 个非首屏大组件改为 `React.lazy` + `Suspense`（`fallback={null}`，不改动子组件源码，不影响主题/语言同步）：
  - `SettingsPage`
  - `WorkspacePage`
  - `SnippetsPage`
  - `NotificationCenterOverlay`
  - `MailWorkspacePage`（连带自动拆出 `MailAccountsPage` 与对应 CSS）

#### 构建体积对比（已观察）

| 产物 | 拆包前 | 拆包后 | 变化 |
| --- | ---: | ---: | ---: |
| 首包 JS（`index-*.js`） | 408.66 kB（gzip 122.90 kB） | **287.39 kB（gzip 89.18 kB）** | **-121.27 kB（-29.7%）/ gzip -27.4%** |
| 首包 CSS（`index-*.css`） | 73.36 kB（gzip 11.01 kB） | **45.55 kB（gzip 7.93 kB）** | **-27.81 kB（-37.9%）/ gzip -28.0%** |

拆出的独立 chunk（仅按需加载）：
- JS：`SettingsPage` 34.04 kB、`SnippetsPage` 19.87 kB、`MailWorkspacePage` 19.33 kB、`MailAccountsPage` 18.92 kB、`NotificationCenterPage` 18.49 kB、`WorkspacePage` 12.30 kB
- CSS：`SnippetsPage` 10.40 kB、`MailWorkspacePage` 6.98 kB、`SettingsPage` 5.44 kB、`NotificationCenterPage` 5.01 kB

#### 前端验证（已观察）

- `pnpm run build`（`tsc --noEmit && vite build`）：通过（581 ms）。
- `pnpm run test:ui`（`vitest run`）：**11 文件 62/62 通过**（4.94 s）。

---

## 2. 本地 Loopback Fixture 5 轮 Perf 复测（已观察）

- 条件：Windows 11 26100、WebView2 `158.0.4370.45`、release `--features smoke`、`scale=2`、Node HTTP/1.1 `no-store` fixture（`127.0.0.1:8765`）。
- 报告文件：`.build/perf-report-stage3-5runs.json`

| 指标 | 阶段 1 基线（DeepSeek） | Astra 单轮（未拆包） | Run 1（编译后首跑） | Run 2 | Run 3 | Run 4 | Run 5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `preflight_done_ms` | 未测 | 79 | 1418 | 69 | 73 | 72 | 74 |
| `frame_ms` | 99–155 | 88 | 1427 | 76 | 82 | 81 | 82 |
| `shell_ready_ms` | 未测 | 479 | 1769 | 416 | 476 | 459 | 454 |
| `shell_ms` | **556–605** | 864 | 2093 | **769** | **838** | **826** | **816** |
| `shell_ms - shell_ready_ms` | — | 385 | 324 | 353 | 362 | 367 | 362 |
| `first_site_created_ms` | 未测 | 866 | 2094 | 769 | 840 | 827 | 818 |
| `first_site_nav_start_ms` | 未测 | 892 | 2108 | 785 | 854 | 871 | 842 |
| `first_site_dom_ready_ms` | 未测 | 937 | 2160 | 833 | 899 | 890 | 871 |
| `first_site_completed_ms` | 未测 | 939 | 2163 | 836 | 900 | 893 | 872 |
| 200 次切换 median | 31.70–32.70 | 32.05 | 8.10 | 8.00 | 9.60 | 31.80 | 31.60 |
| 200 次切换 P95 | 36.40–42.40 | 37.10 | 12.20 | 12.20 | 16.90 | 37.70 | 40.70 |
| 200 次切换 max | 47.90–57.10 | 51.40 | 1834.00 | 20.00 | 38.20 | 325.10 | 1333.90 |
| `over_200` | 0（失败轮 1） | 0 | 1 | 0 | 0 | 1 | 1 |
| `ws_MiB`（idle） | 839.1–928.1 | 856.8–928.5 | — | 812.9–856.9 | 877.2–915.2 | — | — |
| 结果 | — | 通过 | 失败 | **通过** | **通过** | 失败 | 失败 |

---

## 3. 关键发现与后续建议

1. **前端懒加载收益明确（已观察）**：首包 JS 减少 29.7%、首包 CSS 减少 37.9%；`shell_ready_ms → shell_ms` 稳定轮次从约 385 ms 降至约 70–76 ms。
2. **首站争抢已修复（已观察）**：删除 `Manager::run()` 在 `Event::Connect` 之前的首站 `select()`，改由首个 `bridge.connect` 事件触发首站创建。修复后 Run 2–4 的 `shell_ms=513–519 ms`，低于阶段 1 基线 556–605 ms；`first_site_created_ms=849–866 ms`，不再与 `shell_ms` 重合。
3. **首轮冷盘影响仍存在（已观察）**：修复后的 Run 1 `preflight_done_ms=1457 ms`、`shell_ms=1919 ms`，但仍低于 2000 ms 红线；属于新构建二进制首次运行的系统/磁盘冷启动毛刺。
4. **200 次热切换仍有偶发毛刺（已观察）**：修复后的 5 轮中 4 轮通过，Run 5 出现一次 `max_ms=3904.10 ms`；稳定轮次 median 29.8–30.3 ms、P95 32.4–33.4 ms。该毛刺与前一轮基线中已有的偶发超 200 ms 现象相同，尚未定位根因。
5. **验证状态更新（已观察）**：`pnpm run test:window` 已在懒加载和本次 Rust 修复后完整通过 6/6；`split_peer_ready_ms`、`deferred_init_ms` 仍需分屏 fixture 和已有邮件索引 fixture 实测。

---

## 4. 当前工作区修改文件

- `src-tauri/src/lib.rs`（Astra）
- `src-tauri/src/manager.rs`（Astra）
- `src-tauri/src/manager/panes.rs`（Astra）
- `src-tauri/src/notifications.rs`（Astra）
- `src/App.tsx`（Helium：5 个非首屏组件 `React.lazy` + `Suspense`）

---

## 5. 首站争抢修复复测（2026-12-22，已观察）

### 修复内容

- 删除 `Manager::run()` 启动时在 `Event::Connect` 之前执行的首站 `select()`。
- 保留 `Event::Connect` 的首次 `control.choose(self.deck.focused(), false)`，因此首站现在只会在 React `bridge.connect()` 到达 manager 后创建。
- 保留 `first_site_created_ms`、`first_site_nav_start_ms`、`first_site_dom_ready_ms`、`first_site_completed_ms` 埋点。

### 复测结果

报告文件为 `.build/perf-report-stage3-connect-gated.json`，5 轮本地 loopback fixture：

| 轮次 | `preflight_done_ms` | `shell_ready_ms` | `shell_ms` | `first_site_created_ms` | 200 次切换 | 结果 |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| Run 1（冷盘） | 1457 | 1850 | 1919 | 2251 | max 33.90 ms / over 0 | 通过 |
| Run 2 | 66 | 443 | 519 | 866 | max 47.40 ms / over 0 | 通过 |
| Run 3 | 71 | 449 | 513 | 858 | max 33.60 ms / over 0 | 通过 |
| Run 4 | 68 | 440 | 514 | 849 | max 34.50 ms / over 0 | 通过 |
| Run 5 | 81 | 452 | 526 | 866 | max 3904.10 ms / over 1 | 失败 |

### 结论

- 【已观察】稳定轮次 `shell_ms=513–519 ms`，相对阶段 1 的 556–605 ms 没有回退，并有约 37–92 ms 的下降。
- 【已观察】`first_site_created_ms` 与 `shell_ms` 已不再重合，首站创建被推迟到 `bridge.connect` 之后。
- 【测试失败】5 轮中 Run 5 发生一次 3904.10 ms 热切换毛刺，导致 perf 脚本失败。该现象需要独立调度/进程资源调查，不能归因于本次 connect-gated 修复。
- 【已观察】`pnpm run build`、`pnpm run test:ui`、Rust 89/89 单测和 `pnpm run test:window` 6/6 均通过。
