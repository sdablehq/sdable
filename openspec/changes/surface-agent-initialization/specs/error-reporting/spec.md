## MODIFIED Requirements

### Requirement: Failure propagation is independent of failure handling

A failure SHALL be classified once at its owning boundary and propagated as structured data. Execution receipt recording, recovery and Human/Agent presentation SHALL consume that identity without assigning another code. A failure from another domain SHALL retain its source domain even when the action belongs to Change. Existing untyped dependencies SHALL be adapted explicitly at the nearest owned boundary, never by inspecting their message.

#### Scenario: Startup receipt and command share one failure

- **WHEN** Approve and Run, Resume, Accept or Agent Turn fails, including a stale revision or Preview service startup failure
- **THEN** the failed execution receipt and native response SHALL contain the same source code and source diagnostic data; later handling observations MAY be appended without replacing that source data
- **AND** Board and Agent projections SHALL retain that identity

#### Scenario: Handling fails while propagating a failure

- **WHEN** recovery or execution receipt recording fails after a primary failure
- **THEN** the primary code and detail SHALL remain intact and the secondary failure SHALL be attached as a handling error
- **AND** reporting SHALL NOT cause an automatic retry or claim successful recovery

#### Scenario: Successful work cannot hide receipt failure

- **WHEN** required execution receipt completion fails after successful work
- **THEN** the caller SHALL receive a structured handling failure and SHALL NOT receive an unqualified success
- **AND** the Drop safeguard SHALL NOT fabricate a different missing-receipt error over the observed failure

#### Scenario: Structured diagnostics survive presentation

- **WHEN** an error contains arbitrary JSON context or is wrapped by a standard causal error
- **THEN** transport SHALL retain its source code and context, including keys that overlap diagnostic metadata
- **AND** repeated formatting SHALL NOT reclassify a coded failure or depend on parsing its technical message

#### Scenario: Provider 仅以原生文本表达已验证的占用拒绝

- **WHEN** 已验证的 Provider 响应仅提供原生占用文本，且其所属适配器具有对应来源和操作边界的有限识别规则
- **THEN** 适配器 SHALL 在源边界补充占用含义并保留原错误对象、数值错误码和已有发生身份
- **AND** 外层传输与展示 SHALL 只消费结构化分类，不再次匹配文案；同样文本来自其他 Provider、非适用方法或非响应失败时 SHALL 不据此判为占用

#### Scenario: Agent 探测超时保留来源和处理失败

- **WHEN** Agent 运行期模型发现查询到期，Host 结算本轮发现及其已观测的结果接收、停止或显式清理结果
- **THEN** 所属探测边界 SHALL 分类查询超时并保留可用 Agent、阶段、实际期限与耗时诊断；未知事实 SHALL 保持未知
- **AND** command response、目录失败状态与 Composer 诊断 SHALL 传播同一来源 code、errorId 和诊断，不通过字符串重新分类
- **AND** 只有真实结果接收或回收失败 SHALL 使用对应失败语义；本轮发现结算前已观测的处理失败 SHALL 附加为 handling error，SHALL NOT 替换主超时错误或推断资源已停止
