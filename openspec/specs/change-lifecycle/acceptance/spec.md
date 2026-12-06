# change-lifecycle/acceptance Specification

## Purpose

规定从当前 Candidate 提交 Ready、从明确授权接纳 Accept 或 Rework，以及中断验收恢复到 Done 的条件。

## Requirements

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

### Requirement: Accept 和 Rework 只接纳原材料上的明确命令

Authority SHALL 固定该次实际授权来源、Change、材料版本、Candidate、冻结 Definition、适用复核、经复核的完整提交说明及原展示限制。委托命令还须匹配所属 Project、任务与有效授权。规则升级或其他历史 Review 的排序不能切换原依据。仅最初冻结的全量 Spec/Principle 指纹不同不能拒绝首次或恢复 Accept。已知未实现的冻结承诺须经 Rework 或 Human 明确修订；Accept 不删减原承诺或将其推广为 Current。

明确返工 SHALL 以原决定回执结算，再将已提交的事实交给 WorkRound Coordinator。普通返工与经确认恢复工作区的返工 SHALL 由 Coordinator 单独决定后续轮次和角色会话。

#### Scenario: 首次 Accept 核对依据

- **WHEN** Human 明确 Accept 或有效委托请求验收，且尚未发生材料变换效果
- **THEN** 核对当前输入与原呈现依据；原依据失效时拒绝、保持阶段且不归档或提交。原 Review、R 结论和限制保持原值。来源字符串不能代替实际授权。

#### Scenario: 目标前进时保持 Ready

- **WHEN** Ready Candidate 已不包含当前目标提交，即使原 WorkRound 仍为 Play
- **THEN** 保留原阶段、Candidate、轮次、未提交意见及验收回执，向调用者提示基础变化并提供检查。重复读取或调度唤醒不提交 Rework、不创建新 worker；是否返工由 Human 明确决定。

#### Scenario: 接受基础变化检查的结果

- **WHEN** 用户明确接受本次隔离检查结果，或当前范围内的委托允许接受该结果
- **THEN** 将原 Candidate、冻结依据、目标 ref、parent、最终 tree 及未复核范围绑定到本次命令。检查、取消和只读查看不产生验收；基础再次变化不能转移原命令。

#### Scenario: 保存返工意见并重新打开

- **WHEN** Human 在 Ready 保存绑定到精确 Candidate 的多条 Requirement 意见和整体意见，随后重启或原 Candidate 已变化
- **THEN** 保存核对 Candidate 和所见意见草稿的版本。并发覆盖被拒绝且保留输入；重启后可回读同一 Candidate 的意见。新 Candidate 不显示旧意见；提交原草稿时若 Candidate 失配，拒绝、保留原草稿且不转移意见；匹配时原命令重放整批一次，材料未变化也须重新复核。

#### Scenario: Rework 与 Accept 竞争

- **WHEN** 针对同一 Ready 同时提交 Accept、正式 Rework 或采纳修订
- **THEN** 在原阶段、Candidate、材料及各操作所需意见依据上只接纳仍适用的操作。普通答复与意见草稿保持 Ready，不独立阻断 Accept。明确 Rework 原子提交匹配的整批意见、清除当前 Candidate 绑定并再入 Running，保留历史 Candidate、观察与待复核边界；业务提交不隐式派发 Agent。

#### Scenario: 返工决定唤醒 WorkRound

- **WHEN** 返工决定已提交，WorkRound 同时收到返工通知与自动推进通知
- **THEN** Coordinator SHALL 按当前轮次处理这次返工。已有适用 worker 时保留其会话与提交资格；需要开始工作或复核时，仅由 Coordinator 创建对应角色。重复通知不额外创建轮次。

### Requirement: 中断验收沿原计划核验并收口

Authority SHALL 持久保存原命令、判断依据、步骤结果、失败及最终收口时间。归档、Git、关闭、目录和 Guide 等外部工作按已有 owner 和顺序确认；只有未物化 OpenSpec Definition 且 FrozenDefinition 没有 Requirements 时才将归档标为不适用。新计划先确认使用者关闭再回收工作区，历史计划按原顺序核验。

#### Scenario: 首次验收尚未产生效果

- **WHEN** 旧 Accept 已失败，已核验所有效果均未生效且不存在未知结果，原 prepared 回执已结算
- **THEN** 可以放弃旧计划并保留其历史；新的明确 Human Accept 建立独立命令。旧 Ready 缺少精确说明时只能恢复已有计划，不能借新命令填补。

#### Scenario: 恢复消费既有正式 Review 的 Ready

- **WHEN** 请求 B 的 Candidate 复用了请求 A 的正式 Review，Accept 已接纳但在材料变换前中断并重新打开
- **THEN** 按原 Candidate 中的消费请求 B 及固定的 Review Session 核对其原 Review、政策、输入与正式结果。分别保留 A 的来源和 B 的消费身份；同一材料可继续原计划，材料漂移时拒绝。已经生效的材料效果仍依原回执恢复。

#### Scenario: 已经归档或提交后进程中断

- **WHEN** 既定效果已生效、部分失败或结果未知
- **THEN** 保持 Ready 和同一可恢复计划。未结算或未知的效果围住冲突 Rework 与新 Accept。按原依据与目标后置核验，已完成步骤跳过、可执行步骤继续、未知先观察。目标不再包含原集成提交或回执矛盾时保留现场与决策原因。已改变材料或已删除目录不触发首次准入复查。人工恢复保留原委托来源及实际恢复者。

#### Scenario: 外部效果已成而最终提交失败

- **WHEN** 关闭与清理等后置已满足但 Guide 或最终 Authority 写入失败
- **THEN** 保留原收口时间并阻止冲突 Accept 或 Rework；幂等完成原 Guide 后才提交 Done。停止或响应超时不重放 Git、关闭和删除，操作完成以持久事实为准。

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
