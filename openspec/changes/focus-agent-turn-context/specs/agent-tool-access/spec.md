## MODIFIED Requirements

### Requirement: Sdable Agent 上下文由单一消费投影组装

系统 SHALL 从 Session 固定范围内最新权威事实构造唯一 AgentContextAssembly。默认注入 SHALL 保留当前目标、准确 Description、Requirement 摘要、适用 Principles 原文、业务权限边界与材料发现入口。返工首轮输入 SHALL 按本能力的返工交接规则直接提供本次目标与已有成果，不能仅提供通用继续指令或材料数量。完整 Change、Attempt、Evidence、Candidate、Definition 正文 SHALL NOT 整体重复注入。Provider 自带上下文 SHALL 不受本变更修改。

#### Scenario: Running 初始上下文
- **WHEN** Host 接纳 Running Session 的 Turn
- **THEN** 默认输入 SHALL 使用当前职责和阶段所需指令及精简投影，省略 Draft Definition 写作提示及空模板
- **AND** 精确读取目录中的相同正文 SHALL 去重并保留全部来源，记录版本和工作区版本 SHALL 可区分

#### Scenario: Running 讨论与执行的目标一致

- **WHEN** Running Change 中的 Turn 使用讨论或方案准备职责
- **THEN** 上下文 SHALL 统一按当前意图确定任务目标、阶段指令与执行材料，保留适用 Principles 原文
- **AND** 讨论与方案准备 SHALL 不注入执行目标、执行上下文或已提交返工的施工交接；实际执行继续使用已接纳的目标与返工依据

#### Scenario: 新 Turn 或恢复后重新组装
- **WHEN** Session 接纳后续 Turn 或 Provider 恢复后的 Turn
- **THEN** Host SHALL 从当前范围内事实重新组装上下文，不复用过期领域快照

#### Scenario: Changes 总体 Session 没有已关联材料
- **WHEN** Human 在 Changes 总体 Chat 建立无 Subject、未选择关联 Change 且没有上下文材料的 Session
- **THEN** Host SHALL 向 Agent 明确说明当前 Session 未关联 Change，无上下文材料是正常状态
- **AND** Agent SHALL NOT 从空索引推断上下文故障、项目不存在规格材料，或项目不存在可能相关的 Change
- **AND** Host SHALL NOT 在默认输入中提示 Agent 查询无上下文材料；空索引 SHALL NOT 自动关联任何 Change 或扩大受控材料读取范围
- **AND** Agent MAY 按 Human 的具体任务检查工作区

#### Scenario: 写入前按需检查当前同级会话

- **WHEN** 绑定 Subject 的 Agent 准备修改共享工作区
- **THEN** Agent SHALL 能从既有 MCP 读取当前同一范围内的有界同级会话摘要
- **AND** 摘要读取 SHALL 独立于精确材料正文的可读性，并且不授予写入权限

#### Scenario: 当前 Session 存在已索引材料
- **WHEN** Host 接纳的 Turn 在当前 Session 范围内具有非无上下文材料
- **THEN** 默认输入 SHALL 提示 Agent 按任务需要通过现有 MCP 发现相关条目。普通输入的材料发现提示 SHALL 不承诺版本、不要求先读取或散列正文；精确目录与正文读取继续绑定既有引用、版本和分页规则。完整返工交接仍按其独立要求提供

#### Scenario: Human 回答使用任务所需投影
- **WHEN** 新 Turn、恢复输入或有效工具结果需要提供已处理交互
- **THEN** Agent SHALL 得到稳定 interactionId、交互类型、理解答案所需的原问题或请求内容，以及原始结果；无关项目副本、存储修订、创建序号和接续审计记录 SHALL 不作为整份领域对象重复注入
- **AND** 同一输入已经直接承载的本次接续问答 SHALL 不再以第二份完整正文重复出现；其他仍适用的已处理回答 SHALL 保持可读，不因精简而丢失

#### Scenario: 工具结果不持续附带已观察投递的旧回答
- **WHEN** 该 Session 的回答已在真实边界被观察投递，随后普通工具继续返回结果
- **THEN** 工具结果 SHALL 不再无条件附加这批旧回答；新保存且尚未观察投递的回答 SHALL 仍经下一有效边界提供
- **AND** 后续 Turn 或恢复输入 SHALL 仍可读取已保存答案；投递失败、记录失败或结果未知 SHALL 保留原事实与可重试读取，不推断 Agent 已消费，不新增 Agent ack

#### Scenario: 并发与失败不丢失交互结果
- **WHEN** 回答保存、Turn 结算和多个工具返回并发，或投递后的观察记录保存失败
- **THEN** Host SHALL 仅依据原持久身份与真实传输结果记录投递，未知状态 SHALL 保持未知；已组装的并发载荷或安全恢复可能包含同一逻辑答案，但 SHALL NOT 重做回答处理或重复派发接续
- **AND** 问题正文和完整结果 SHALL 从同一来源校验；回答附带处理失败 SHALL 保留原工具已完成的业务结果及原错误身份

#### Scenario: 普通绑定 Change 的 Turn 按需读取 Guide

- **WHEN** 当前 Turn 已有范围内材料入口且不需要完整返工交接
- **THEN** Host SHALL 不为材料发现预读 Guide 正文与影响
- **AND** Agent SHALL 能通过现有范围内入口读取相关 Guide

#### Scenario: 返工交接仅在需要时重建

- **WHEN** 已成功派发相同返工依据的输入，后续 Turn 沿用该 Provider 会话与当前任务依据
- **THEN** Host SHALL 可省略重复交接并保留当前目标、Principles 和精确材料入口
- **AND** 返工依据变化、重新建立 Provider 会话或无法证明先前派发时 SHALL 重新提供完整交接
