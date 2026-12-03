# 展示 Codex 上下文准备状态

状态：Proposed。已完成提前提示链路、独立 Connector 构建与受管安装。真实 ACP 新建、同进程续问、显式 `session/load` 恢复均观察到提前 hint 和原生 formal Part；冷恢复同一 Provider Session 后无 hint/历史补播且正常完成。无遮挡原生 Tauri 窗口已观测两次实时提示和正式 Part 接管，现场截图已检查。最终 frontend Catalog 通过；Host Catalog 保留 1 项既有失败，整套 Catalog 不能宣称通过。未推广 Current、未执行 Human Accept、未更新已安装 App 或发布。

用户接受的恢复边界：恢复后的新 Turn 若没有实际 raw marker，可以缺少实时提示；不补播旧 hint，且连接和 Turn 正常。正式 compaction Part 若到达仍按原生事实展示。

## Why

Codex 自动压缩先发出已完成 raw item 中的 compaction.auto_fallback_prompt，之后才出现正式 ACP compaction Part。准备 hint 必须按当前请求与真实 Turn 身份临时投影；formal Part 到达时由其原生身份接管。

## What Changes

- 协商扩展后，Connector 转发真实 Thread/Turn/raw item ID/kinds，不传正文或 notes；Provider 仅识别精确的 compaction.auto_fallback_prompt，忽略 token_budget.reminder。
- Host 把 contextPreparation 放入易失快照与现有增量 DTO，清除时显式 null，不进入 Core message、Part 或持久历史。
- Codex hint 和 formal compaction 开始共用“正在整理上下文 / Organizing context”。正式 Part 同次投影清 hint，并保留原生 ID、状态、正文及诊断。
- 普通工具保留 hint；formal compaction、Turn 终态、取消、失败、断连、结算、新 Turn、Session 替换清 hint。活动页面重挂可读 Host 快照，history/restart 不补造。
- Connector 补丁以独立受管身份构建并复用安装验证；缓存目录、Registry 优先级与后续升级治理不变。

## Capabilities

### Modified Capabilities

- agent-connection：独立包名、版本与入口摘要；沿用安装身份验证。官方 Connector 仍可正常 ACP 对话，未协商时不显示提前 hint。0.1.0 后发行升级治理留给独立 Change。
- agent-activity-presentation：保留既有六个 formal compaction Scenario，新增 raw hint、Part 接管、生命周期与恢复不补播 Scenario；与 Agent-owned history Change 组合。

### Added Capabilities

无。复用 Provider 活动、Host 快照与增量更新，不增加持久 Part 或生命周期实体。

## Impact

涉及 Connector 构建/安装、ACP 协商、Codex Provider、Host 快照/历史 DTO 和前端投影。证据分层为真实 Agent、Host、DOM、实际可见原生 UI；被遮挡窗口或 DOM 不等于用户可见验收。未完成项及失败见 [coverage.md](coverage.md)。
