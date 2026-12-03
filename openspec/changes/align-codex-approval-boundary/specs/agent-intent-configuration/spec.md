## MODIFIED Requirements

### Requirement: Agent permission intent has one central meaning

Core SHALL 定义 requestApproval、approveForMe 和 fullAccess；Provider mapping SHALL 拥有并声明各自支持的原生表示。OpenCode 接入 SHALL 仅声明 requestApproval：它保留原生权限策略并处理实际 Human 请求，不以主 Agent 的名称证明自动审核或全权能力；未实现原生映射的 approveForMe 和 fullAccess SHALL 在启动或 prompt 前明确拒绝。requestApproval SHALL 使用原生 Human reviewer；approveForMe SHALL 要求原生自动审核且不得解释为无条件允许。fullAccess SHALL 通过所选 Provider 已验证的原生全权模式生效，Host SHALL NOT 因该意图而代答原生仍明确要求 Human 的请求。任何残余 Human 请求 SHALL 保留实际选项、范围和拒绝／取消结果。Evidence Review SHALL 继续拒绝所有新增残余权限请求；该拒绝 SHALL NOT 被解释为原生只读 sandbox 的证明。既有精确 SDable ToolGateway 准入 SHALL 保持权威，权限意图与操作回答 SHALL NOT 授予 Definition、Ready 或 Human Accept。

#### Scenario: Native automatic review leaves a permission request

- **WHEN** 原生 reviewer 仍发出有效 Human 权限请求
- **THEN** Host SHALL 呈现原生请求并保留 Human 实际决定与授权范围
- **AND** 自动审核意图 SHALL NOT 被实现为 Host 无条件允许，拒绝也 SHALL NOT 被重包装为新待批准请求

#### Scenario: Provider has no native automatic reviewer

- **WHEN** approveForMe 被提交给 Cursor ACP 或 OpenCode 等未支持原生自动审核的连接
- **THEN** Host SHALL 在启动或 prompt 前拒绝，不静默放行或降级

#### Scenario: Full access preserves a native Human decision

- **WHEN** 原生 fullAccess 已正确配置，但 Provider 仍发出需要 Human 的有效请求
- **THEN** Host SHALL 保留该原生决定入口，不将所有剩余请求自动转为第一个允许选项
- **AND** 原生全权 SHALL NOT 改变 SDable 角色、工具准入、Workspace 归属或治理生命周期

#### Scenario: OpenCode 只声明已实现的审批语义

- **WHEN** UI 查询 OpenCode 权限能力，或提交包括存量配置在内的权限意图
- **THEN** Host SHALL 仅投影 requestApproval，并在启动前拒绝 approveForMe 与 fullAccess
- **AND** 已提交的存量不支持意图 SHALL 被明确拒绝，Host SHALL NOT 将其改成 requestApproval 或重写历史；Composer 草稿 SHALL 继续按既有规则投影支持的选择；其余 Provider 支持范围 SHALL 不变

#### Scenario: Published evidence review tool is not residual

- **WHEN** the Evidence Review TurnSurface publishes `sdable_submit_evidence_review` and the Provider asks for permission to call it
- **THEN** Host SHALL satisfy the request without a Human prompt and the review result SHALL remain subject to the existing Turn, ReviewInput and result validation
- **AND** this satisfaction SHALL NOT grant any other tool, path, network or lifecycle authority

#### Scenario: Evidence review retains residual denial

- **WHEN** the Evidence Review Agent requests a tool or permission outside the current TurnSurface
- **THEN** Host SHALL deny or cancel it and preserve the original request outcome
- **AND** the denial SHALL NOT be presented as a successful sandbox read-only guarantee

#### Scenario: Role contract revision applies per Turn

- **WHEN** a Reviewer Session continues after the role contract revision changes
- **THEN** the new Turn SHALL use the current revision recorded in its input snapshot, and prior Turns SHALL retain their recorded revision
- **AND** the revision change SHALL NOT expand the published tool set beyond what the current TurnSurface declares
