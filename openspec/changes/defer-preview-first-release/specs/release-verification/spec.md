## ADDED Requirements

### Requirement: 首版发布范围排除 Preview

首版正式交付 SHALL 发布停用 Preview 的 App，Web 和 Tauri Preview Bundle 与公开 Preview Catalog SHALL 延后到明确批准的后续发布。

#### Scenario: 首版验收验证无 Preview 闭环

- **WHEN** 验证首版实际安装包
- **THEN** 验收 SHALL 检查有效构建配置和无 Preview 的 Human 与真实 Agent 路径，覆盖启动、恢复、替代证据及显式 Human Accept
- **AND** 首版发布记录 SHALL 区分构建验证、真实原生和 Agent 验收以及实际公开交付
