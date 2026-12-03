## MODIFIED Requirements

### Requirement: 独立审查按自身请求身份完成

已持久受理的独立审查与 WorkRound 请求 SHALL 按自身身份、实际取消事实和精确输入结算。

#### Scenario: 实施 Turn 结束而独立审查继续

- **WHEN** worker 的 Ready 已受理，且实际 Turn 终态已保存并释放 Host 占用
- **THEN** Host SHALL 如实完成原派发回执，并仅此时才允许 Coordinator 按原请求启动或复用独立 Review，保留其独立结算路径
- **AND** Review 拒绝时 Coordinator SHALL 开启新 worker 轮次；Review 成功时 SHALL 由 Core 检查 Ready 条件并在满足时形成 Ready
- **AND** 系统 SHALL NOT 要求 worker 为保持审查资格而空等

### Requirement: 提交 Ready 前同步当前目标与工作区

在 Agent 发出 ready 命令前，Host SHALL 将当前目标分支推进与托管 Workspace 自动同步。若 Workspace 已包含当前目标 head，Host SHALL 直接继续精确 Candidate 检查；若同步改变材料或产生文本冲突，Host SHALL 保持同一 Goal active、要求 Agent 在新基础上重新检查、解决可由 FrozenDefinition 推导的冲突并继续，而 SHALL NOT 要求 Human 点击 Run Again。只有 Agent 无法从 FrozenDefinition 与当前事实推导取舍、确实需要 Human 产品或权限决策的语义冲突才构成 Human blocker。

#### Scenario: Goal 自动吸收目标分支推进

- **WHEN** Agent 请求 Ready，但目标分支已推进且托管 Workspace 尚未包含其当前 head
- **THEN** Host SHALL 在原有写入条件满足时，通过 Host Git 一次性同步到当前目标 head，并在无冲突成功后保持同一 ImplementChange Goal active
- **AND** Agent SHALL 获得需要在新基础上重新检查的结构化结果；无法满足写入条件时 SHALL 只拒绝本次同步

#### Scenario: 后台观察不得破坏目标同步

- **WHEN** 界面或其他后台读操作在 Agent 请求 Ready 时并发观察同一个托管 Workspace，或一次同步因瞬时 Git index lock 中断
- **THEN** 只读 Git 观察 SHALL NOT 获取可选 index lock，Host SHALL 有界重试非语义锁冲突，并从无材料改动的半启动 rebase 恢复后重新同步
- **AND** 未完成 rebase SHALL NOT 因 HEAD 暂时位于目标提交而被解释为 Current

#### Scenario: Goal 内自动处理 Git 冲突

- **WHEN** 目标分支推进无法无冲突地同步到托管 Workspace
- **THEN** Host SHALL 保留仅限托管 Workspace 的可诊断冲突现场，保持同一 Goal active，并把具体冲突路径返回原 Agent 工具调用
- **AND** Agent SHALL 依据 FrozenDefinition 与当前事实解决、继续同步并重新验证；普通 Git 冲突本身 SHALL NOT 成为 Human blocker

#### Scenario: 冲突需要新的 Human 语义决策

- **WHEN** Agent 无法从 FrozenDefinition 与当前事实确定冲突内容的产品取舍或所需权限
- **THEN** Agent SHALL 通过受控 blocker 操作报告缺失的具体 Human 决策，Host SHALL 逐条持久保存来源 Session 的交互
- **AND** Host SHALL NOT 从 Git 冲突存在本身推断该 Human blocker

#### Scenario: Ready 同步使用原 owner 且不自阻塞

- **WHEN** 活 Turn 的 Ready 请求需要 Host 同步，调用者自身仍在等待该工具结果
- **THEN** 原 Ready/ImplementChange owner SHALL 在实际工具边界验证调用身份，按既有启动准入锁检查其他同 Workspace Turn、启动/停止及当前作用域资源，并取得运行期临时 Workspace 写占用后调用 Host 生产同步
- **AND** 已知 writer 无法证明让出时 SHALL 返回具体受阻，不盲杀全部 Session/Service、不基于投递自动创建 continue Turn

#### Scenario: 同步取消和结果未知沿原执行结算

- **WHEN** Ready 同步排队/执行期间 Stop 或取消，或进程效果与回执之间中断
- **THEN** 前置调用 SHALL 保留原失败身份且不保存 Ready 回执，原进程 owner SHALL 保留实际执行与尾部清理责任
- **AND** 同 Goal 和 Git 现场 SHALL 保留，不重放 Prompt、同步或新建 Git 续 Turn；显式继续和再次 Ready SHALL 重新读取真实材料

## ADDED Requirements

### Requirement: Worker Session 准入与轮次归属共同提交

Host SHALL 在同一 Project 提交中保存新 worker Session 及其 WorkRound 绑定，包括首次启动和 Coordinator 后续开轮。派发前的准入失败或回滚 SHALL NOT 留下可见的独立 worker Session；已提交的会话和轮次 SHALL 按原身份读取和恢复。Discussion Rail SHALL 以同一已提交的轮次归属区分 worker 与普通独立 Session。

#### Scenario: 首个 worker 从首次可读起归属于 WorkRound

- **WHEN** Running Change 的首个 worker Session 或后续轮次的 worker Session 被接纳
- **THEN** 在首个 Turn 派发前，首次读到该 Session 时也 SHALL 能读到同一 WorkRound 的 worker 绑定
- **AND** Discussion Rail SHALL 只通过该 WorkRound 的摘要提供 worker 入口，独立 Session 仍单独成行

#### Scenario: Worker 准入失败后复用原启动身份

- **WHEN** worker Session 与 WorkRound 绑定的共同提交失败，随后使用原启动身份重试
- **THEN** 失败提交 SHALL 不留下新 Session 或新轮次
- **AND** 重试成功 SHALL 只提交一个 worker Session 和一个对应轮次，随后读取该提交 SHALL 不重复创建

### Requirement: WorkRound 由实际 Turn 和 Review 结算推进

Coordinator SHALL 消费现有 Session 终态、运行占用释放及 Ready/Review 结算事实，依据实际角色、Attempt、轮次和 Turn 身份决定下一步。发送调用返回错误、回执投影失败或通知重复，不得替代已持久提交的 Turn 结果。不得依据会话空闲、聊天文字或不完整记录猜测成功，也不得重放已提交操作。

#### Scenario: worker 终态已保存但发送返回失败

- **WHEN** 当前 worker 的实际 Turn 终态已提交并释放，发送调用返回错误
- **THEN** Coordinator SHALL 依据原 Turn 和 Ready/blocker 事实决定有界续作、交接复核或保留失败
- **AND** 重复或旧轮次通知 SHALL NOT 触发额外派发

#### Scenario: worker 已结束后 Review 失败

- **WHEN** worker 已结束且独立 Review 随后以不可恢复的系统错误结束
- **THEN** Coordinator SHALL 保存原失败并明确收束 WorkRound
- **AND** SHALL NOT 伪造正式驳回或因此派发新 worker
