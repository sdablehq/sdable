# agent-collaboration/governed-sessions Specification

## Purpose

本能力持有受治理轮次交接的 worker Session 身份、Ready 工具回执，以及同一 Change 内所有相关 Session 的关闭事实，使重试与中断恢复可以回读原操作结果。

## Requirements

### Requirement: Ready 工具受理、拒绝和状态读取

Ready 工具 SHALL 依业务 owner 的真实响应区分受理、同步拒绝、状态读取成功与调用失败；status 读取保留原请求身份和诊断。

#### Scenario: 持久受理和状态读取成功

- **WHEN** submit 已持久接纳，或 status 读取 working、completed/continue、completed/ready 或 failed 回执
- **THEN** 系统 SHALL 返回 isError=false、实际完成范围与原回执 data；状态读取不得重复派发或重新报告历史失败。
- **AND** 提交目标由原派发绑定确定，SessionController 核验调用。已受理的区间返回明确的回执引用和查询状态，Agent 无需填写 Turn 或轮次号。

#### Scenario: 准入或查询条件拒绝

- **WHEN** submit 违反已有工作请求、目标阶段、权限或精确身份条件，或 status 指向不属于允许范围的请求
- **THEN** 工具 SHALL 返回 isError=true 与原 owner 的拒绝原因，保留原请求和状态。常规拒绝默认不报告、不建立 Human blocker，不扩大查询权限。

#### Scenario: 未提交结果不冒充系统故障或语义否定

- **WHEN** reviewer 因常规拒绝后结束且没有完整正式结果
- **THEN** 系统 SHALL 成功读取并返回原 failed/未提交事实，不从结果推断系统异常或自动触发执行。

#### Scenario: 同步发现工作区存在未提交内容

- **WHEN** 原同步观察返回 tracked、untracked 或冲突内容形成的 workspaceDirty
- **THEN** 工具 SHALL 返回 isError=false、原原因、实际路径及提交或暂存后重试的指引，不生成 incident 或自动改动 Git。受理和 status 只返回实际已存在的请求身份与事实。

#### Scenario: 同步前置结果与真实故障分离

- **WHEN** 同一同步因 Git 不可用、权限、I/O、进程启动或内部读取失败而无法完成
- **THEN** 系统 SHALL 透传同步执行失败的原始结构化故障，保持可恢复身份；不能生成 continue 或重新派发。

### Requirement: 按可验证事实批量保存会话关闭结果

Host SHALL 按同一 Change 内可验证的关闭及任务停止事实批量提交 Session 状态，并从实际已提交结果恢复。Accept 进度、Git 和清理效果由原执行者负责。

#### Scenario: 多个已关闭会话集中保存

- **WHEN** 同一 Accept 观察中多个会话已确认关闭且任务已停止，其中部分断开事实需要更新
- **THEN** 系统 SHALL 在同一批次原子保存满足关闭条件且需要更新的 Session，保留其身份与历史，向 Accept owner 返回真实批次结果。

#### Scenario: 已满足状态的会话不重复写入

- **WHEN** 可更新范围中包含已归档会话、已断开且无需变更的会话或具有应保留启动失败的子会话
- **THEN** 系统 SHALL 跳过无需变更的状态写入，并按原业务规则保留子会话失败
- **AND** 全部无需更新时 SHALL 不产生新的会话状态变化；其他 Change 和无绑定会话保持原状

#### Scenario: 部分会话仍未确认关闭

- **WHEN** 本轮观察只确认部分会话已关闭，其他会话仍有未完成任务或关闭责任
- **THEN** 系统 SHALL 仅保存已确认且满足条件的子集，保留其他 Session 的身份和诊断，并返回未确认范围。

#### Scenario: 批量保存失败

- **WHEN** 本批保存过程中发生验证或写入失败且提交未成立
- **THEN** 系统 SHALL 保留原错误与失败阶段；未提交的批次中所有变化均不生效，已完成连接关闭保持原状。

#### Scenario: 保存结果未知后恢复

- **WHEN** 批量保存期间发生中断，或保存后响应、进度发布尚未完成，Human 随后明确恢复同一 Accept
- **THEN** 系统 SHALL 先回读 Session 和原关闭依据，复用已提交结果；仅对可确认尚未提交的记录继续，未知保留诊断。响应或发布失败不得重复关闭、重新提交已保存结果。

### Requirement: 按 Execute 策略派发或接续 worker Session

当 Coordinator 交接已确定的新轮次时，Host SHALL 在同一 Attempt、Workspace 下按已保存策略选择 worker，并记录该工作区间实际参与的 Session 及接手顺序。轮次选择、审核结论、输入变化及阻塞记录归 Change 执行 owner。

#### Scenario: 代码修复后形成新一轮复核

- **WHEN** 原 worker 处理正式意见并改变精确输入
- **THEN** 系统 SHALL 将返工派给选定的 worker，向它交付旧 Review 与上一轮工作报告作为交接材料。下一次送审独立受理。
- **AND** 优先续用时，Host SHALL 将工作交给与当前 Execute 配置兼容的原 Session；首段或配置不兼容时新开。

#### Scenario: Ready 谓词机械失败开启下一轮

- **WHEN** Review 通过，但 Ready 谓词存在可由 worker 修复的机械缺口
- **THEN** 系统 SHALL 消费 Coordinator 已确定的下一轮交接，交付其中指定的具体缺口和复验材料；该请求的执行不改写 Ready 结论。

#### Scenario: 新 worker 使用当前 Agent

- **WHEN** Coordinator 开启新 worker 轮次
- **THEN** Host SHALL 按当前有效 Execute Agent、模型和权限，复用原 Attempt/Workspace，建立独立 Session，不重绑或复用旧 Provider binding。只有实际取得新 Provider 身份才保存；暂时不可用且已有恢复操作时返回该实例的可用性供 Coordinator 等待；其余无可用 Agent 或 Provider 的情形保留原 blocker 语义。

#### Scenario: 旧 worker 命令被拦截与普通对话

- **WHEN** 属于已结束派发的调用发出 ready/blocker 命令，或 Human 与其普通对话
- **THEN** Host SHALL 按原派发和工作区间校验。已结束派发的调用不能新建或推进 WorkRound，原身份的幂等结果仍可读取；Human 按普通准入继续对话，不改变 WorkRound 或恢复自动工作。

#### Scenario: 原 worker 中断或报错后接手

- **WHEN** 续用失败或原 worker 中断
- **THEN** Coordinator SHALL 先读原派发和送审回执。确认尚未受理派发，或原执行已终止且仍有剩余工作时，由新 worker 接手；已有送审继续按原回执办理，结果未知保留原位。换人不增加送审次数，审核不通过按正常返工处理。
