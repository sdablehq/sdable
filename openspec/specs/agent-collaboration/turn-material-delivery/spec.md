# agent-collaboration/turn-material-delivery Specification

## Purpose

规定 Agent Turn 消费业务材料、Human 决定和返工交接的范围。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: 有效 Human 决策随执行恢复可读

Host SHALL 从业务 owner 已提交的 ResolveAttention 回执读取与当前 Change、冻结 Definition 对齐的 resolution；多次 Stop/Run 后仍可读取该版本决定。保留历史决定，不将其自动沿用到修订后的版本。

#### Scenario: 多次停止后恢复

- **WHEN** Human 已解决一个决策缺口，此后执行又经历 Stop 和 Run
- **THEN** 原决策 SHALL 仍在同一冻结 Definition 的明确上下文中可读

### Requirement: Sdable Agent 上下文由单一消费投影组装

Host SHALL 从绑定 Session 的实际状态组装当前目标、准确 Description、相应 Requirement/Scenario、适用 Principles、业务权限边界及有界材料目录。返工首轮交付已有成果和意见；完整材料按精确身份读取，不整份重复注入。

#### Scenario: Running 初始上下文

- **WHEN** Host 接纳 Running Session 的 Turn
- **THEN** 默认输入 SHALL 仅使用当前阶段指令和精简投影，省略 Draft Definition 写作提示及空模板
- **AND** 完全相同的材料正文 SHALL 去重并保留全部来源，记录版本和工作区版本 SHALL 可区分

#### Scenario: 新 Turn 或恢复后重新组装

- **WHEN** Session 接纳后续 Turn 或 Provider 恢复后的 Turn
- **THEN** Host SHALL 从当前范围内事实重新组装上下文，不复用过期领域快照

#### Scenario: Changes 总体 Session 没有已关联材料

- **WHEN** Human 在 Changes 总体 Chat 建立无 Subject、未选择关联 Change 且材料索引为空的 Session
- **THEN** Host SHALL 向 Agent 明确说明当前 Session 未关联 Change，空材料索引是正常状态
- **AND** Agent SHALL NOT 从空索引推断上下文故障、项目不存在规格材料，或项目不存在可能相关的 Change
- **AND** Host SHALL NOT 在默认输入中提示 Agent 查询空材料索引；空索引 SHALL NOT 自动关联任何 Change 或扩大受控材料读取范围
- **AND** Agent MAY 按 Human 的具体任务检查工作区

#### Scenario: 当前 Session 存在已索引材料

- **WHEN** Host 接纳的 Turn 在当前 Session 范围内具有非空材料索引
- **THEN** 系统 SHALL 需要材料时提供精确读取入口，按范围、版本、分页取得原件，避免将完整大材料重复注入。

### Requirement: 返工启动交接目标、成果与现场

返工首轮 SHALL 直接交付整体与逐项意见、原 Ready 轮次的复核结论及未解决原因、当前确认的方案与需求、已有执行及结果未知记录、实际工作区及 Git/Preview 观察。来源与当前状态各自标识，缺少可选材料不阻止开始；正式 Ready、Review、Evidence、Git、Preview 结果各由原 owner 持有。

#### Scenario: 启动直接获得完整交接

- **WHEN** Human 对当前 Ready 成果提交返工，已有意见、正式复核、执行结果和观察材料
- **THEN** 新施工 Agent 的首轮输入 SHALL 直接包含五类交接信息，无需先检索历史才能知道本次意见、原轮次结论和现场位置
- **AND** 本次意见 SHALL 保留原文；复核缺口与限制 SHALL 保留；完整材料 SHALL 可从同一上下文的精确入口读取

#### Scenario: 同一材料多轮返工只选择对应原轮次

- **WHEN** 同一 Change 存在多轮返工或多份材料依据相同的历史 Candidate/Review
- **THEN** 交接 SHALL 依据已提交意见、原 Ready 回执及其执行和复核关联确定本次原轮次
- **AND** SHALL NOT 仅凭材料摘要、时间最近、肯定结论或 Session 标题选取另一轮结果，也不得混入其他 Change 的材料

#### Scenario: 复用完成结果并说明必要重做

- **WHEN** 上一轮已有完成记录和可读取成果，相关材料仍适用，而本次意见只涉及其中一处问题
- **THEN** 启动输入 SHALL 指明已有成果及本次具体缺口，指引 Agent 从必要的局部核实和修正开始
- **AND** 指引 SHALL 明确不因建立新 Session 而重新初始化项目、重做无关实现或重复采集同一观察；需要重做时 SHALL 说明当前变化、失败、有效性不明或本次验证需要

#### Scenario: 材料变化或操作结果未知

- **WHEN** 工作区已不同于原 Ready 材料，或历史操作结果无法确定
- **THEN** 交接 SHALL 分别呈现历史结果、当前观察和未确认事项，不能把历史通过当作当前通过
- **AND** 指引 SHALL 要求先核对未知操作的实际结果，再决定是否重试，并按本次改动执行必要验证

#### Scenario: 意见为空或历史材料缺失

- **WHEN** Human 未填写返工意见，或历史记录没有摘要、完整复核来源或当前 Preview 观察
- **THEN** 交接 SHALL 明确说明缺失，提供其余已有事实和可用原文，不伪造返工原因或把缺失等同未完成
- **AND** 缺少可选意见或历史材料 SHALL NOT 单独新增启动阻断；Agent 无法从现有目标和事实确定下一步时 SHALL 使用既有澄清入口

#### Scenario: 原件按精确版本读取

- **WHEN** Agent 需要检查交接中的长文、证据或截图，或相关材料超过目录单页容量
- **THEN** Host SHALL 使用现有精确引用、版本、分页及原件附件通道，明确省略数量和后续读取位置
- **AND** 五类信息的首轮呈现 SHALL 保持；本次意见和主要缺口 SHALL NOT 被静默截断；旧观察 SHALL NOT 被重新标记为本次观察
