## MODIFIED Requirements

### Requirement: Running Change 的工作轮次只由 Coordinator 发起

任意 Running Change 在存在当前 Attempt、Workspace 可用、没有活动 WorkRound、没有 Change 范围 WorkRound pause、Change Stop、Done/Cancelled、Human-only blocker、no-progress 或权限人工门槛，且既有启动/写入/资源准入允许时，Coordinator SHALL 通过既有 ImplementChange 目标和 Session 启动路径发起一个 worker WorkRound。托管暂停、托管接管、托管任务归属或阻塞组状态 SHALL NOT 作为该决定的 gate；托管层 SHALL NOT 发起 WorkRound Turn。

Human 在 Change 范围 play/start SHALL 直接生效，不因托管暂停、接管、阻塞组或 WorkRound blocker 被拒绝或改写为暂停；未决定的 blocker 仍阻塞其依赖步骤。一次显式启动 SHALL 启动或继续 Coordinator 的自动推进循环；对于阻塞组中的托管任务，该启动 SHALL 按 change-orchestration 的“人工启动使用临时工作名额”Requirement 建立临时名额，直到循环结束。

Coordinator SHALL 是 WorkRound 自动推进的唯一决定者：它依据持久 WorkRound、ready/blocker 命令结果、Review、Ready 和 Turn 事实决定继续、新 worker 轮次、reviewer 续作或停止。worker SHALL 只发出 ready/blocker 命令；WorkRound 的创建、解释和终结 SHALL 由 Host/Coordinator 完成。旧 worker 或非当前 worker 的 ready/blocker 命令 SHALL 被拦截，不得创建或推进当前 WorkRound；其普通 Human 对话 SHALL 作为独立 Session 处理。

#### Scenario: 任意 Running Change 自动开启 WorkRound
- **WHEN** 一个 Running Change 有可用 Attempt/Workspace，没有活动 WorkRound、Human-only blocker 或 Change 范围 Stop/pause
- **THEN** Coordinator SHALL 通过既有 Session 启动路径发起一个 worker WorkRound
- **AND** 该行为 SHALL NOT 要求有效托管委托、托管 play 或托管工作组准入

#### Scenario: 托管层不再派发 WorkRound Turn
- **WHEN** 一个托管任务没有活动 WorkRound 且满足自动推进条件
- **THEN** Coordinator SHALL 发起 WorkRound，托管层 SHALL NOT 直接创建 worker/reviewer Turn
- **AND** 工作组/阻塞组、名额和 Accept 规则 SHALL 继续由托管层拥有

#### Scenario: 托管暂停或接管不阻止 WorkRound
- **WHEN** 托管暂停、任务在阻塞组或任务被接管，而 Human 在 Change 范围 play WorkRound
- **THEN** Coordinator SHALL 启动或继续 WorkRound
- **AND** 托管 SHALL 保持暂停或原归属，不发起自动 Accept
- **AND** SHALL NOT 把该 play 改写为托管暂停

#### Scenario: 用户启动阻塞任务获得临时名额
- **WHEN** Human 显式启动一个阻塞组托管 Change 的工作
- **THEN** 系统 SHALL 建立临时工作名额并启动自动推进循环
- **AND** 原阻塞组、原等待原因和托管身份 SHALL 保持不变，直到循环结束

#### Scenario: 旧 worker ready/blocker 命令被拦截
- **WHEN** 已完成轮次的旧 worker 或非当前 worker 发出 ready/blocker 命令
- **THEN** Host SHALL 拦截该命令，不创建或推进当前 WorkRound
- **AND** 其普通 Human 对话 SHALL 作为独立 Session 处理

#### Scenario: WorkRound 观察已确认的材料修订

- **WHEN** Running Change 的 Host 材料提交新修订
- **THEN** WorkRound SHALL 观察已提交的修订，在自身安全边界消费当前材料并按既有播放意图和阻塞决定后续执行
- **AND** 采纳 SHALL NOT 直接派发、向来源 Session 入队、停止活动 Turn，或等待 WorkRound 响应；WorkRound SHALL NOT 阻止或延迟材料修订
- **AND** 待确认有效提案 SHALL 通过统一 Human 决策投影阻止新的 WorkRound 自动推进，保留当前轮次且不改写用户 play/pause；工作区更新失败 SHALL 仅影响依赖该工作区的执行或交付

#### Scenario: 首次启动与自动派发共用 Coordinator

- **WHEN** 启动计划请求第一个 worker，或 Coordinator 需要开启后续轮次
- **THEN** 入口 SHALL 交给 Coordinator 调用同一个 ImplementChange 派发路径，由 SessionController 提供按原 Turn 身份的重试依据
- **AND** 检查原 Turn SHALL NOT 加载 Project Session 全量快照；实际 Turn 释放与 ImplementChange 回执完成各由原 owner 通知 Coordinator，后者 SHALL 在两项必要事实齐备后结算该轮次

### Requirement: 停止全部收束 Change 范围且独立会话保持各自归属

停止全部 SHALL 保持 Change 范围，收束该 Change 下所有 Session 的非终态 Turn、队列和自动推进，包括主 WorkRound 和独立 Session；pause SHALL NOT 停止独立 Session。独立 Session 的活动投影和停止范围 SHALL 通过 SessionController 获得；Coordinator 不从独立 Session 推导轮次状态，且 SHALL NOT 向独立 Session 派发 WorkRound 任务、将其作为 WorkRound 角色或让其活动计入 WorkRound 无进展判断。实际 Workspace 写入/资源准入仍由原 owner 检查；写入冲突 SHALL 返回真实受阻，不得被 Coordinator 静默忽略或抢占。

#### Scenario: 暂停不停止独立会话
- **WHEN** 主 WorkRound 暂停，而该 Change 下存在独立活跃 Session
- **THEN** 独立 Session SHALL NOT 因 pause 被取消或阻塞
- **AND** 停止全部 SHALL 仍可单独收束所有 Session

#### Scenario: 停止全部覆盖所有 Session
- **WHEN** Human 选择停止全部
- **THEN** Host SHALL 收束该 Change 下主 WorkRound 和独立 Session 的非终态 Turn、队列与自动推进
- **AND** 停止完成后 SHALL NOT 报告仍在自动推进或把独立 Session 遗漏为运行中

#### Scenario: 独立会话不进入 WorkRound 无进展
- **WHEN** 独立 Session 持续有活动 Turn，而 WorkRound 没有新的 ready/Review/Ready/材料变化
- **THEN** Coordinator SHALL NOT 把独立 Session 活动计入 WorkRound 进展
- **AND** 相同 WorkRound 无进展状态 SHALL 按原规则停止

#### Scenario: 独立会话写入冲突返回真实受阻
- **WHEN** 独立 Session 或当前 worker 仍持有 Workspace 写入/资源占用，Coordinator 尝试启动 WorkRound Turn
- **THEN** 既有准入 SHALL 返回具体受阻原因
- **AND** Coordinator SHALL NOT 静默忽略冲突、抢占或停止独立 Session

### Requirement: 自动工作轮次遇无进展或明确门槛时停止

自动化 SHALL 在 Ready、Change 范围 WorkRound pause、Change Stop、Done/Cancelled、权限人工门槛、显式 Review 失败或无进展时停止；当前轮次的未决定 Human blocker SHALL 暂缓后续自动派发，不改写播放意图；托管暂停或接管 SHALL NOT 单独停止自动推进。无进展 SHALL 由 WorkRound 提交、Review 结果、Ready、材料/Workspace 和重复失败原因判断；系统 SHALL NOT 设置普通轮次上限。失败/Unknown SHALL 先沿原 Turn 身份对账；可按轮次规则在同一 Session 续作一次，但 SHALL NOT 重放原 Turn。已交付或已终止的轮次 SHALL NOT 重放。

#### Scenario: 无进展停止
- **WHEN** WorkRound 的提交、Review、Ready、材料/Workspace 和失败原因没有变化
- **THEN** Coordinator SHALL 停止自动轮次并形成带轮次历史的 blocker
- **AND** 系统 SHALL NOT 设置普通轮次上限

### Requirement: Human blocker 以独立事项提交并持久化

`sdable_report_blocker` SHALL require a nonempty bounded list of Human-only blockers. Each item SHALL contain a short title, a concrete explanation of the observed constraint, and the action or input required from Human. The tool description SHALL direct the Agent to omit overall Ready status, unchanged Definition/OpenSpec, workspace or Evidence progress, and remaining Agent-owned work. Host SHALL reject absent, empty, whitespace-only, or out-of-budget items before writing any report. Coordinator SHALL persist each ordered item with stable identity, the current WorkRound's actual worker and originating Turn, then return immediately. A report SHALL NOT terminate an ImplementChange objective or require a second text report for a DefinitionRevision proposal.

The tool SHALL describe the existing fields individually. The title names the decision, permission, or information required; the explanation opens with a short paragraph naming the observed constraint, the blocked step, and the practical consequence, followed by separate paragraphs for optional background; the Human action names one specific action or asks one direct question when only one input is missing. For a decision, the guidance SHALL ask the Agent to put each option on a separate Markdown bullet with its consequence, and invite the Human to answer in their own words without requiring an exact phrase. The tool description SHALL include a complete example using the existing fields. Agent-owned repair, transient system failures and dedicated Definition Revision requests retain their own paths. The report retains the existing fields and validation bounds.

#### Scenario: A worker reports an actionable Human decision

- **WHEN** a current worker discovers an unresolved Human decision that prevents a specific dependent step
- **THEN** its report SHALL identify the decision in the title, the observed constraint and affected step in the explanation, and the expected answer and relevant consequences in the Human action
- **AND** the tool guidance SHALL show the complete format, including a separated background paragraph, individually listed choices with consequences, and a free-form reply
- **AND** the same persisted content SHALL be readable from the current WorkRound without requiring the Human to reconstruct the request from the transcript

#### Scenario: Multiple independent Human actions are required

- **WHEN** the current worker submits two valid Human-only blockers in one controlled call
- **THEN** both ordered items SHALL be durable independent WorkRound facts from the actual caller, without overwriting or terminating an objective
- **AND** the tool and the selected WorkRound presentation SHALL identify the same items without synthesizing an overall prose summary

#### Scenario: Invalid blocker submission

- **WHEN** the Agent omits the list or submits an empty, whitespace-only, or oversized item
- **THEN** the call SHALL fail before creating any blocker or changing any objective state

#### Scenario: Human resolves a structured blocker report

- **WHEN** Human processes or ignores one identified WorkRound blocker
- **THEN** the durable result SHALL retain the exact blocker, original payload and Human result, and only that item SHALL be processed
- **AND** the WorkRound projection SHALL indicate remaining unprocessed items. An ignore SHALL remain without a fabricated answer and SHALL NOT substitute for Ready or Accept.

## ADDED Requirements

### Requirement: WorkRound blocker 决议由 Coordinator 保存并恢复推进

当前 worker 报告的 WorkRound Human blocker SHALL 持久记录其来源 Change、Attempt 与 WorkRound。提交新报告 SHALL 校验当前开放轮次与 worker；Human 对已有事项的「处理」或「忽略」SHALL 校验事项本身的持久身份及版本。回复 SHALL 按 Project、Change、Attempt、WorkRound、blocker 身份与预期版本原子保存并标为已处理。处理保存 Human 的答复，忽略不伪造答复；相同命令重试 SHALL 返回同一结果，身份不符、版本不符或冲突决定 SHALL 明确拒绝。回复 SHALL NOT 读取 Session、写入第二份决定、提供「处理并继续」或启动 Turn。普通 Session 交互与原生权限保持其原 owner。

Coordinator SHALL 依据已提交决定、Turn 释放及当前轮次的既有准入推进；全部 blocker 有决定才解除依赖步骤等待，人工暂停、停止、轮次替换、重启默认暂停、资源准入、无进展及其他人工门槛继续生效。忽略只解除该 blocker 的自动 Accept 拦截，不改写 Ready、Review、Accept 或原资格。通知只唤醒目标轮次；漏通知及重启 SHALL 以已提交事实恢复观察，而非重放决定或旧 Turn。

#### Scenario: 决议保存与 Session 解耦
- **WHEN** Human 对持久待处理 blocker 提交「处理」或「忽略」
- **THEN** 系统 SHALL 在同一提交保存决定并标为已处理，回复 SHALL 不读取 Session 或派发 Turn
- **AND** 重复提交 SHALL 不重复结算，身份或版本不符与冲突决定 SHALL 明确拒绝

#### Scenario: 部分决定与全部决定
- **WHEN** 当前轮次仍有未决定 blocker，或当前 Turn 尚未释放
- **THEN** 依赖步骤 SHALL 保持等待且播放意图不变
- **AND** 全部已有决定、Turn 已释放且满足既有准入后，Coordinator SHALL 至多推进一次

#### Scenario: 停止暂停与重启后的决定恢复
- **WHEN** 已保存的决定通知丢失、Host 重启，或 Human 明确暂停或停止
- **THEN** 系统 SHALL 能按持久事实恢复决定状态。Stop 或轮次替换 SHALL 保留未决事项及其决策入口。关闭轮次后的决定只保存原事项的结果，SHALL NOT 重开原轮次、派发 Turn 或改变其他轮次的等待状态
- **AND** 重复通知或对账 SHALL 不重放业务命令或派发已结算轮次

### Requirement: 已答复的 WorkRound blocker 参与结算与恢复

Coordinator SHALL 使用当前 WorkRound 已保存的决定和原 Turn 释放事实结算报告，并沿既有交接传递实际答复或忽略。WorkRound SHALL 继续适用当前暂停、停止、重启与重复 Ready 复核规则。Session HumanBlocker 的提交、决议、Ready 检查、旧误停恢复和接续入口 SHALL 删除。

#### Scenario: 人工答复后正常结算
- **WHEN** 当前 worker 已提交 WorkRound blocker，全部事项已决定且原 Turn 已释放，当前轮没有 Ready 提交
- **THEN** Coordinator SHALL 交接该轮实际决定并按既有准入推进

#### Scenario: 重复 Ready 复核继续停止
- **WHEN** 后轮已提交 Ready，正式复核材料和失败结论与上一轮相同
- **THEN** Coordinator SHALL 继续按现有无进展规则停止，历史 blocker 答复 SHALL NOT 解除该停止

#### Scenario: 旧 Session HumanBlocker 无实时入口
- **WHEN** 运行时提交或读取已退役的 Session HumanBlocker 类型，或检查当前 worker 的 Ready 资格
- **THEN** Session SHALL 只接受其现存交互类型，当前 Human blocker 决议 SHALL 由 WorkRound 记录提供
- **AND** 旧 Session blocker SHALL 不产生会话接续、历史卡片或旧误停恢复动作
