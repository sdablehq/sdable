## ADDED Requirements

### Requirement: 一次启动使用同一 Service 选择输入

Approve & Run 与 Human 明确再次运行 SHALL 在一次启动准入边界捕获已保存的 Change Service 选择及其修订和解析后的依赖图，组件检查、资格验证、持久启动计划与实际服务启动 SHALL 消费同一输入。启动后的 Agent SHALL 消费实际已提交的新运行基础。后续选择修改 SHALL 留给下一次运行，SHALL NOT 被启动步骤的旧 Store 快照覆盖。此快照采纳 SHALL 不代替 Definition 确认、Requirement 验证、Ready 或 Human Accept。

#### Scenario: 首次或再次运行采纳一次输入
- **WHEN** Human 请求 Approve & Run 或再次运行
- **THEN** 组件检查、资格验证、ActionExecution 依赖步骤和实际启动 SHALL 使用本次准入的同一服务图及基础
- **AND** 服务资格不满足 SHALL 明确失败，不通过静默丢弃显式选择产生空运行

#### Scenario: 启动过程中修改下一次选择
- **WHEN** 本次启动已采纳 A，Human 在其执行期间保存 B
- **THEN** 本次检查和执行 SHALL 继续使用 A；B SHALL 保持为下一次选择且不会被本次 Store 提交覆盖

#### Scenario: 当前观察与历史证据保持归属
- **WHEN** 下一次选择已变化，或明确再次运行已经建立新基础
- **THEN** 当前 worker、reviewer 与状态 SHALL 消费实际本轮基础；历史 Capture、Evidence 和 Review SHALL 保持其原有来源及当轮环境
- **AND** 取消 Service SHALL 不删除 Requirement、授予证明通过或自动否定历史材料
