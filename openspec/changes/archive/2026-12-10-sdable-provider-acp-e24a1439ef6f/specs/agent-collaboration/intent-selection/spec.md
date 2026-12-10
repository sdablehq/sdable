## MODIFIED Requirements

### Requirement: Agent permission intent has one central meaning

Core SHALL 定义 requestApproval、approveForMe、fullAccess；每个 Provider 声明可用的原生表示。approveForMe 依赖原生自动 reviewer；不可用须在启动或发送前拒绝。工具的领域准入保持有效。

#### Scenario: Native automatic review leaves a permission request

- **WHEN** a native reviewer still requests approval
- **THEN** Host SHALL route the residual request using its original Turn and role policy, retaining the actual answer or refusal. An automatic reviewer does not authorize a residual request by itself.

#### Scenario: 已发布的审查工具与剩余许可分别处理

- **WHEN** Provider 为正式 Review Turn 的工具调用发出权限请求
- **THEN** 只有当前 Turn 已发布、并由该 Provider 的可信调用身份精确关联的审查工具适用现有工具准入；需要回送一次性许可时使用原请求的 allow_once 选项，缺少可表达的选项则保留诊断、停止该次处理。外部工具、未确认身份或其他 Turn 的请求不能借此取得许可
- **AND** 本正式 Review 角色对其余请求拒绝或取消，不转给 Human。其他 Turn 只有其原角色策略明确要求人工决定时才按原请求交 Human。原生自动审核和 fullAccess 本身均不构成 Host 代答依据；完成工具准入不发布 Review 结论，不代替业务校验或 Human Accept

#### Scenario: Provider has no native automatic reviewer

- **WHEN** approveForMe is submitted to a connection without verified native automatic review
- **THEN** Host SHALL reject before spawning or prompting rather than silently allow or downgrade
