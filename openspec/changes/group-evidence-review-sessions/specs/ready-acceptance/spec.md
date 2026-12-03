## ADDED Requirements

### Requirement: Ready 请求持久保存实际发起会话

Host SHALL 在 Ready 请求接纳事务中，从真实调用上下文保存实际发起 Session。异步派发 SHALL 携带已持久请求身份及其来源，不得以可复用的 ActionExecution.sessionId、当前选中 Session、同 Change 最近活动或时间邻近替代来源。既有请求的来源 SHALL 不可改绑；状态查询及同键重复提交 SHALL 返回首次接纳事实。

#### Scenario: 同一 Change 由不同工作会话请求复核
- **WHEN** 工作 Session A 发起 Ready，随后 Session B 接续同一 Change 并复用活动 implementation 提交新的 Ready 请求
- **THEN** 两个请求 SHALL 分别保存 A 和 B，后续 reviewer SHALL 分别关联各自请求者
- **AND** execution 的初始 Session SHALL NOT 改写任一本轮实际来源

#### Scenario: 异步派发保留接纳来源
- **WHEN** Ready 接纳返回后 worker 结束 Turn、用户切换会话或后台稍后开始复核
- **THEN** 后台 SHALL 使用已接纳请求的 Session 来源
- **AND** 派发 SHALL NOT 读取 UI 选择来决定来源，亦不得要求 Agent 重复传入可派生身份

#### Scenario: 重复提交和重开保持原请求者
- **WHEN** 同一 Ready 请求被原 worker 或同 Change 后续 worker 重试、查询，或存储重新打开
- **THEN** 系统 SHALL 返回原请求与原来源，不新建复核节点或重新派发已接纳请求
- **AND** 原有并发拒绝、失败终态和重启不自动续作语义 SHALL 保持

### Requirement: Ready 提交由根工作会话汇总发起

Host SHALL 仅允许根工作 Session 提交新的 Ready 请求。普通委派子 Session SHALL 通过既有父子消息报告完成及证明，由父 Session 汇总后提交；其 Ready 工具目录 SHALL 仅暴露 status 查询，Host SHALL 独立拒绝直接 submit 调用并返回明确诊断。该限制 SHALL NOT 改写历史回执来源，或关闭同一 Change 的既有只读 status 查询。

#### Scenario: 子任务不能提前提交整个 Change 的 Ready
- **WHEN** 普通委派子 Session 获取 Ready 工具目录，或绕过目录直接调用 submit
- **THEN** 目录 SHALL 仅允许 status，Host SHALL 在任何写入或派发前拒绝 submit
- **AND** 根工作 Session 的正常提交 SHALL 保持可用，子任务 SHALL 可向父汇报而不创建 Ready 请求或 reviewer

#### Scenario: 子任务仍可查询历史 Ready 回执
- **WHEN** 普通委派子 Session 使用同一 Change 的既有 objectiveExecutionId 与 requestKey 调用 status
- **THEN** 系统 SHALL 按既有读取路径返回原回执及原来源，不触发复核或改绑
- **AND** 历史由子任务发起的来源 SHALL 保持，不转交当前父 Session
