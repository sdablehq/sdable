## 派发字段与责任

WorkRound 在新 worker 接手、或独立 reviewer 首次获得已绑定材料时，各准备一份角色输入。Host 将这份对象一路传至 Provider。原 Session 的中断、补充消息和续作由角色自身处理，通用 Turn 发送器不查询 WorkRound。自然语言给出本轮动作，已有配置、决定和正式结论以 JSON 对象进入上下文。权限仍由 Turn 的现有执行边界决定，向上提交沿用原有 ready、blocker 和正式评审工具。

| Agent 可见字段 | 数据来源 | 派发时机 |
| --- | --- | --- |
| `workRound.roundId, ordinal` | Core 当前 Change、Attempt 和角色绑定的 WorkRound | 首轮与后续轮次 |
| `reason` | 同 Attempt 前一轮的 handoff 原因或结束状态，实际待交付 handoff 有精确原因时采用其原因 | 存在来源时 |
| `blockerDecisions[]` | 当前 Change 各轮已决定的 blocker 原记录，含 id、roundId、attemptId、originTurnId、content、decision | 两个角色每轮累计收到 handled 与 ignored；空数组表示尚无已决定项 |
| `previousWork` | 含工作报告的最近一份 WorkRoundSubmission，经 round 的 submissionId 关联 | 有报告时包含 roundId、attemptId、requestId 及 workReport。reviewer 可收到当轮 worker 刚提交的报告 |
| `previousReview` | 最近一次已有正式 result 的源轮次，与原 Ready 请求和 review Session 交叉定位 | 有记录时包含 roundId、attemptId、reviewSessionId、materialBasis、result；在同一 Human Rework 输入已有相同原结果时用 resultPath 引用 |
| `previousReview.comparison` | 两次 Review 各自冻结的选中 Evidence、Binding、Git 观察 | 仅复审。addedEvidenceIds、removedEvidenceIds、addedBindingIds、removedBindingIds、changedBindingIds；有真实提交时提供 previousHead、currentHead、previousTargetHead、currentTargetHead |
| `handoffId, handoffRoundId, additionalItems, handoffMaterialBasis, definitionDecisions` | Coordinator 选定的尚待交付 handoff 与其源轮次，额外项去除已随正式 Review 派发的 verdict | 初始 worker Turn 收到适用字段；恢复和普通消息沿用已交付状态 |
| `definitionChange` | 当前冻结 Definition 和已确认且替代过旧版本的 definitionConfirmed 历史事件 | 真实修订时包含 eventId、revision、previousRevision 和可从历史比较得到的承诺差异。已评审当前修订时省略 |
| 同级 `previewContext` | 既有 Host Preview 投影，在 reviewer 使用其送审输入 | projectServices 是项目配置，selection 是本 Attempt 的选择，services 是服务运行观察。仅据未选中无法确定运行状态 |

报告和正式评审按各自来源单独选择，允许跨 Attempt。中间轮次没有报告时，后续输入保留原报告的轮次。codebase 和逐 Requirement 的正式结论沿用原结构，Host 不把历史结论推导为当轮验证结果。

首个 worker Turn 的接纳事务同时消费选中的 handoff，二者一起提交或回滚。这个边界表示任务交给了该 worker。Provider 是否已收到字节、执行了哪些操作以及未知结果如何核对，均由现有 Session/Turn 恢复逻辑处理。恢复原角色和新建角色的派发路径独立。

## 观察的保存与恢复

Project SQLite 58→59 添加按 review Session 主键关联的 Git 观察，跟随原 Review 删除。在同一个接纳事务中使用 Ready 已观察的工作区和目标提交，不另行探测 Git。未出生分支没有提交标识，历史 Review 不补写当前仓库的 HEAD。重试复用原评审及原观察，原子写入失败后可以从未提交态重试。

## 验证范围

通过临时 Project 数据库、真实仓储方法和 Host Provider 帧测试覆盖自动路径。已有 Change 的清空、原生实机验证和真实 Agent 耗时对照由 Human 后续复跑。
