## REMOVED Requirements

### Requirement: Codex 用户历史中的内嵌图片标记原位映射为 ACP 图片

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 完整 Requirement 与全部 Scenario 转交 provider-codex。迁移对应 Scenario 的 coverage 和现有用例。

## MODIFIED Requirements

### Requirement: 会话恢复保留原身份并明确可重试失败

模型调整、历史读取与恢复 SHALL 作用于原 Provider Session。恢复失败保留原身份、可读材料与实际原因。

#### Scenario: 模型切换恢复失败保留原 Provider 身份

- **WHEN** 当前 Provider 的模型切换请求需要恢复原对话，但恢复能力缺失、原写入者未确认释放或恢复失败
- **THEN** 系统 SHALL 支持的 Provider 无恢复能力、原 writer 未释放或恢复失败时不发送本次 Prompt，也不创建替代会话或争抢原 writer。

#### Scenario: 历史读取失败后展示原因并显式重试

- **WHEN** 原对话历史读取超时、连接中断，或 Provider 明确拒绝读取原会话
- **THEN** 系统 SHALL 超时或断连不足以认定历史永久丢失，可重试时仍指原会话；普通刷新不重连、不注入旧正文重放。

#### Scenario: 闲置回收后恢复原会话

- **WHEN** 会话运行资源已经完整回收，Human 随后发送新的普通消息或显式读取原会话历史
- **THEN** 系统 SHALL 完整回收后按原工作区与绑定恢复。只读恢复使用原权限快照，发送依新 Turn 的输入与准入只派发一次；失败不换身份或恢复暂停队列。
