## MODIFIED Requirements

### Requirement: Human blocker 以独立事项提交并持久化

`sdable_report_blocker` SHALL require a nonempty bounded list of Human-only blockers. Each item SHALL contain a short title, a concrete explanation of the observed constraint, and the action or input required from Human. The tool description SHALL direct the Agent to omit overall Ready status, unchanged Definition/OpenSpec, workspace or Evidence progress, and remaining Agent-owned work. Host SHALL reject absent, empty, whitespace-only, or out-of-budget items before creating an execution receipt. Host SHALL persist each ordered item as an independent interaction with stable identity and actual caller sourceSessionId, then return immediately. ChangeRuntime SHALL aggregate those same records. A report SHALL NOT terminate an ImplementChange objective or change qualification, and SHALL NOT require a second text report for a DefinitionRevision proposal.

#### Scenario: Multiple independent Human actions are required

- **WHEN** the Agent submits two valid Human-only blockers in one controlled call
- **THEN** both ordered items SHALL be durable independent interactions from the actual caller, without overwriting or terminating an objective
- **AND** the tool result and current Runtime attention SHALL return the same structured items without synthesizing an overall prose summary

#### Scenario: Invalid blocker submission

- **WHEN** the Agent omits the list or submits an empty, whitespace-only, or oversized item
- **THEN** the call SHALL fail before creating any interaction or changing any objective state

#### Scenario: Human resolves a structured blocker report

- **WHEN** Human processes one identified interaction
- **THEN** the durable result SHALL retain the exact interaction, original payload and Human result; only that item SHALL be processed
- **AND** attention SHALL reflect remaining unprocessed items; ignore SHALL remain unanswered and Ready/Accept SHALL not clear it; later Agent work remains Agent-owned

#### Scenario: 未证明范围不是 Human 独占事项

- **WHEN** worker缺少Preview、截图或原生观察，但仍可自主执行可行验证
- **THEN** SHALL 先完成可行验证并在R理由/限制中保留欠缺观察，不把普通验证剩余工作提交为Human blocker
- **AND** 只有明确需要Human独占决策、权限或信息时，才按既有结构提交该具体事项

## ADDED Requirements

### Requirement: ImplementChange 结果保留实际产生 Turn

Host SHALL 在真实 ImplementChange Ready 结果生产边界派生并原子保存本次结果的可空 resultSourceTurnId。普通交互 SHALL 直接保存真实 sourceSessionId，来源 Turn 仅作可选审计，SHALL NOT 由结果 Turn 派生持久来源或构成处理准入。Ready请求 SHALL 在接纳时保存实际requesterTurnId及原requesterSessionId，并将其用于完成结果来源。创建、复用及续跑receipt均不得把创建者误当本次报告者，也不得由Agent填写或按时间推测。

此结果来源 SHALL 不改变ActionExecution.sessionId的创建来源、不使用Turn.action_execution_id建立共同生命周期或执行准入，不授予Session责任、权限或委派ownership。Turn终态仍由Conversation Store拥有，Ready 由所属领域拥有，持久交互由 Session 交互 owner 拥有；正常终态后处理不得自动清除blocker。Host投影 SHALL 单向消费来源与runtime，不由UI回写或建立平行attention。

#### Scenario: 真实报告与结果原子保存

- **WHEN** 当前受权worker在实际Turn正式报告Human blocker
- **THEN** 所属事务 SHALL 同时保存各条持久交互、原结构化事项、真实来源 Session 与可选报告 Turn，成功后投影同一交互聚合，不修改 Action 状态
- **AND** 来源或结果写入失败不留半份状态；仍有效重试保持身份且不重放Provider

#### Scenario: 复用 receipt 不改写结果归属

- **WHEN** B Session复用A Session创建的ImplementChange receipt产生新结果
- **THEN** 新 Ready 结果 SHALL 指向 B 的真实 Turn；B 提出的交互 SHALL 直接指向 B Session，并可关联该 Turn，而 receipt 创建来源保持 A
- **AND** A的旧Turn不展示B的当前blocker；同Session的新旧Turn也按真实来源区分

#### Scenario: Ready 结果关联真实请求 Turn

- **WHEN** 已持久Ready请求完成精确Candidate/Ready结果
- **THEN** 结果来源 SHALL 使用该请求保存的实际requesterTurnId，不能用reviewer或execution初始Session代替
- **AND** 历史查询和重试不改绑原来源；Ready、执行完成和请求成功 SHALL 同事务保存，提交后退出或重启不改写来源或成功终态

#### Scenario: 终态后处理与业务待处理相互独立

- **WHEN** 报告者Turn正常完成、被中断或结算后处理稍后重试
- **THEN** Conversation终态 SHALL 按原规则保存，已有持久交互不被自动清除或改为已回答
- **AND** 迟到回执不能覆盖新一轮结果；既有Definition结算、停止与修订围栏保持

#### Scenario: 历史未知与重启回读

- **WHEN** 重启读取具有真实来源的新结果，或旧结果没有该来源
- **THEN** 前者 SHALL 回读已存真实来源及可选 Turn，后者保持未知并保留运行 Tab 合法交互处理入口
- **AND** 不从旧action_execution_id、创建者Session、正文或时间制造来源
