## MODIFIED Requirements

### Requirement: 内置消息按同一准入规则投递

内置、委派和普通消息 SHALL 通过同一 Turn 准入边界。已处理交互的接续须保留真实来源及稳定关联，不改变先前业务结果。

#### Scenario: 内置消息共用投递与展示封装

- **WHEN** 讨论、Definition 修改、执行、Evidence Review、交互处理后继续或内部委派生成下一条 Session 输入
- **THEN** 系统 SHALL 校验 kind、source、预设标题或已处理的精确引用，保留 composer/sdable/delegated 来源，接续不重复答案或授权。

#### Scenario: 交互继续消息在入队与准入之间保持来源

- **WHEN** 交互接续入队
- **THEN** Core SHALL 在同一事务绑定接续身份、输入和来源，准入时保持 sdable 来源。

#### Scenario: 普通交互接续不构成新的授权

- **WHEN** 普通交互接续
- **THEN** 接续 SHALL NOT 确认 Definition、Accept 或恢复其他已停止工作。

#### Scenario: 材料决定不触发会话投递

- **WHEN** 用户在来源会话空闲、运行或停止时处理 Definition 修订，或重放原决定
- **THEN** 系统 SHALL 仅据材料决定更新该提案；此操作 SHALL NOT 入队、注入 Steering、创建 Turn 或恢复已停止工作。

### Requirement: 接续输入共用队列且正文与上下文分离

来源 Session 的队列 SHALL 按接续身份至多接纳一次，分别核对正文、上下文和实际投递。

#### Scenario: 繁忙与空闲来源会话

- **WHEN** 来源 Session 空闲或运行中
- **THEN** 队列 SHALL 按原规则调度，输入和上下文持久化后才发布，崩溃后按原身份恢复。

#### Scenario: 完整交付且不重复上下文

- **WHEN** 队列派发一条绑定已处理交互的输入
- **THEN** 系统 SHALL 实际派发提供可读正文、完整原请求及精确答案，内部上下文独立；按实际交付避免重复注入，不要求 Agent 回填可推导身份或确认消费。

#### Scenario: 重试重启与历史输入

- **WHEN** 相同继续请求重试、派发失败或 Host 重启
- **THEN** 队列 SHALL 按原身份及输入指纹保留暂停、失败和未知状态，不自动重发、重做业务或补发没有接续记录的历史答案。
