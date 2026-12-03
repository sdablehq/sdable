## ADDED Requirements

### Requirement: 独立 Preview 启停保持本轮 Service 选择

独立 Preview start、stop、status SHALL 使用当前 Attempt 已采纳的 Service 选择；Change 下一次选择变化 SHALL 不改变独立启停的目标、Agent 观察或 hasStartTargets。尚无 Basis 时的既有行为不变。此约束不修改既有停止后配置修订刷新规则；其限制对象为所选 Service 集合。

#### Scenario: Preview 启停沿用本轮选择
- **WHEN** 本轮选择 A，Human 保存下次 B 后仅停止并启动 Preview
- **THEN** Preview SHALL 继续使用本轮 A 的选择，不采纳 B；新选择 SHALL 等待 Approve & Run 或明确再次运行

#### Scenario: 普通恢复保留本轮空快照
- **WHEN** 本轮 Basis 为空，之后保存非空选择或修改 Project 默认值，再重启 App、读取状态或请求独立 Preview start
- **THEN** 当前 Basis SHALL 保持为空，独立 Preview start SHALL 按既有无目标语义拒绝
- **AND** UI SHALL 说明已保存选择将在再次运行时生效，不暗示本轮已有可启动的服务
