## Why

现有 Web Preview 的 Human iframe、Agent Playwright 会话与 Human Capture 临时浏览器分别拥有页面，导致登录、未提交输入、滚动和错误现场不能连续传递。控制释放后的 iframe 重建进一步丢失 Human 状态。用户选择将三条路径合一，并已授权在独立 worktree 中先建立 delta 再推进实现。

## What Changes

- **BREAKING**：每个 Attempt Service 的一次 Web Preview 运行只持有一个浏览器上下文及一个权威当前页面，替换 iframe 直连、Capture 临时浏览器和控制释放后强制刷新路径。
- Human 应用内实时画面与输入、既有 Playwright MCP Agent 工具以及正式 Capture 共用同一页面；Capture 不导航，从当前视口新鲜采集原件。
- 浏览器由 Preview 运行持有；Agent Turn 只持有控制权，停止或断开后保留仍有效的页面。Human 接管精确定位占用 Turn并等待在途操作收尾。
- 画面连接、页面、浏览器、Agent 操作和 Service 失败在同一 Preview 下如实呈现来源；恢复必须重新观察，未知操作不重放。
- Preview start/stop 保留现有语义，不新增 Agent 暂停生命周期；不同 Attempt Service 继续隔离。

## Capabilities

### New Capabilities

无新增 Core capability 或业务实体；共享浏览器行为归入 preview-runtime。

### Modified Capabilities

- preview-runtime：受管共享页面、输入权、页面 Capture、展示与故障恢复。

## Impact

- Browser worker、Host BrowserWorkers/Preview Controller/Agent session、Human Preview 界面及 Capture 入口。
- Web Bundle staging 与相关 Catalog/测试；原生 SDK、原生 Agent 指示器与受管进程退出规则继续由其 owner 和 active Change 拥有。
- 初始目标复用现有持久 Capture 字段，不引入持久浏览器状态；若实现需要改变持久格式或 payload 语义，必须先同步本 Change 与所属版本迁移要求。
- 当前施工使用外部工具与 Git/OpenSpec，保持 manual-governed。测试、commit、工程授权均不等于 SDable Definition 确认、Ready、Accept 或发布。

## Verification

先通过实际 Chromium 技术验证证明公开接口能可靠共享当前 Page（含相同 URL 多标签页），以及 Human 输入与图像闭环，再替换产品入口。随后完成 OpenSpec、Scenario coverage、受影响 Catalog 检查、真实 Host 与真实 Agent 验收。缺少证据时保留 Proposed；不得以浏览器 fixture 代替原生交互或真实 Agent。
