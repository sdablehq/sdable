## MODIFIED Requirements

### Requirement: 从当前请求形成精确 Ready

Change Authority SHALL 在 Running 和当前 Attempt 上消费精确 Candidate、冻结方案、独立 Codebase 正式通过及所属域给出的适用材料与必要 Gate 结果。独立 Codebase 与适用 Gate 通过后，证据域可封存含未验证或未通过 R 的 Candidate。Change 可消费该 Candidate 形成 Ready，并保留原逐项结果、理由与限制供 Human 查看。封存或进入 Ready 均不产生 Accept 授权。

有局部声明或 Spec 差量时，形成 Ready 前 SHALL 以本次 Candidate 在隔离区归档，将归档结果与目标分支的当前精确提交试合并，回读最终树中受影响的完整 Spec，校验适用的 Context 归属，并核对本方案提交的声明原文。

#### Scenario: 当前 Candidate 和请求完成同一提交

- **WHEN** 复核返回且原请求的输入、Attempt、材料及所有阻塞条件仍适用
- **THEN** Core SHALL 在同一持久事务形成绑定该 Candidate 的 Ready，完成原 ImplementChange、WorkRound/Submission 与请求回执；提交失败全部回滚。原 requester Turn 已结束不取消已受理的请求。

#### Scenario: 当前工作中重复或改变提交内容

- **WHEN** 同一获派工作区间与请求键再次提交相同规范化 commitMessage、work report，或已有活动轮次而其他键发起请求
- **THEN** 重试返回原请求；同键变更内容或不同键争抢活动轮次在同步、写入和派发前拒绝。status 仅读回原请求。工具输入校验与 Coordinator 的派发归各自 owner。

#### Scenario: 输入过期或请求重放

- **WHEN** 当前材料、冻结承诺、Attempt 或适用意见已改变，或提交后响应丢失
- **THEN** 新转换必须重新满足精确条件；过期依据保持原阶段并返回原因。已提交的同一请求重放原结果；同 Change 的新执行可用原 objectiveExecutionId 与 requestKey 查询，其他 Project/Change 被拒绝。读回不重新派发或建立 Ready。

#### Scenario: 返工后再次送审

- **WHEN** 上次送审已结算，worker 完成获派的返工并再次提交，即使 Session 或 requestKey 相同
- **THEN** 系统 SHALL 按本次工作区间受理独立回执，送审次数仅在首次持久受理时增加；原请求重放和查询只返回原回执。

#### Scenario: Running 期间目标前进后提交 Ready

- **WHEN** Worker 提交 Candidate，目标分支在运行期间修改了同一能力
- **THEN** 系统 SHALL 以双方材料的试合并结果决定本次请求。结果可读且通过适用校验时按原事务形成 Ready；冲突或归属错误时结算本次请求，返回具体路径，保留 Running 和工作区供修正后再次送审。

#### Scenario: 候选声明偏离冻结版本

- **WHEN** 候选或试合并结果中，本方案提交的声明与冻结版本不同，即使两份声明均可通过治理校验
- **THEN** Host SHALL 返回具体路径，保留 Running 供修订或修正。

### Requirement: 原生接纳发布评审过的关系与行为

对局部声明模型，Host SHALL 通过原有接纳路径将通过审阅的声明、适用的行为归档结果及本次 Change 归档在同一目标提交发布。拒绝、目标发生变化以及中断恢复沿用精确 Candidate、目标写入和效果回执规则。

#### Scenario: Human 原生接纳一条纯结构关系

- **WHEN** Human 在隔离项目接纳已审阅的纯结构候选，目标和候选仍适用
- **THEN** 回执指向包含声明与归档的目标提交；已有行为 Spec 内容保持原样

#### Scenario: Human 原生接纳同时修改嵌套行为的关系

- **WHEN** 同一确认材料包含关系修订和对已有嵌套能力的行为 delta，Human 接纳该候选
- **THEN** 由 managed OpenSpec 回读归档后的完整 Requirement 和保留的 Scenario

#### Scenario: 退回候选或验收依据变化

- **WHEN** Human 将候选退回，或接纳前复检发现材料失配
- **THEN** 退回或拒绝原因沿现有 Change 路径可查；原命令不发布局部声明或行为。仅目标侧前进时使用既有基础变化检查和明确选择

#### Scenario: 发布中断后恢复原请求

- **WHEN** 写入前失败，或目标提交已落地但原回执尚未完成，原命令随后恢复
- **THEN** Host SHALL 核对原目标、材料及已有回执；条件适用时完成未结算的效果，已发布结果得到识别；材料冲突时保留现场。恢复成功时只有一次目标发布；持续冲突时不增加目标发布

#### Scenario: 发布单独创建的新 Context

- **WHEN** Human 接纳仅创建新 Context 的精确候选
- **THEN** 回执指向的目标提交 SHALL 包含该域的声明原文和本次 Change 归档，既有行为 Spec 保持原样。

#### Scenario: 发布新域与首份 Spec

- **WHEN** Human 接纳包含新域声明和首份 Spec 的精确候选
- **THEN** 回执指向的同一目标提交 SHALL 包含经确认的声明原文、由已审阅 delta 归档得到的完整 Spec 和本次 Change 归档。
