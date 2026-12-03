## ADDED Requirements

### Requirement: 证明复核关联已接纳的 Ready 请求

Host SHALL 将每个新 reviewer 关联到实际导致本轮复核的已持久 Ready 请求。Core SHALL 在既有 Project 事务内同时接纳 reviewer Session 与 EvidenceReview 来源链，成功后才派发。首次接纳 SHALL 在同一事务中核对 Change 的 Running 阶段、当前 Attempt 与该 ReadyRequest 仍有效且未取消；Stop SHALL 取消作用域内原请求，不能通过新的明确用户动作复活它。已有来源的幂等回读本身 SHALL 不授予派发资格；reviewer Turn 登记 SHALL 在现有停止互斥边界内重新校验该 ReadyRequest 的当前身份、适用性与取消事实。来源链 SHALL 仅用于追溯、展示与导航，不产生委派 ownership，不授予工作材料写入或委派权限；精确输入、语义复核标准和 Ready 判定继续由原模块拥有。

#### Scenario: 同一请求的创建回执被重试
- **WHEN** 同一已接纳 Ready 请求再次到达 reviewer 创建边界
- **THEN** 系统 SHALL 保持同一 reviewer、请求与精确输入；相同身份不同输入 SHALL 拒绝
- **AND** 不得创建第二个 reviewer 或改绑已存在来源

#### Scenario: reviewer 接纳提交失败后恢复
- **WHEN** reviewer Session 与复核记录提交失败，随后以原请求重试或重新打开
- **THEN** 失败 SHALL 不留下只有 Session 或只有复核记录的部分接纳
- **AND** 成功提交后的来源链 SHALL 可恢复，响应丢失 SHALL 不重复生成节点

#### Scenario: 停止先于复核 Turn 登记完成
- **WHEN** reviewer 已持久接纳，但 Change 的 Stop 在复核 Turn 登记前完成
- **THEN** Host SHALL 在现有停止互斥边界内依据原 ReadyRequest 已取消的事实拒绝 Turn 登记，不创建 Turn 或输入锚点、不启动 Provider Turn
- **AND** 新的明确 Ready 请求 SHALL 按新的身份正常准入且不复活原请求；若登记先于 Stop，Stop SHALL 继续取消已登记的 Turn，普通工作会话的新对话不受原 reviewer 请求取消影响

#### Scenario: 展示关联不授予委派控制
- **WHEN** worker 能在列表看到关联 reviewer，并尝试以普通子任务接口读取结果、发消息、追加任务或停止 reviewer
- **THEN** 既有委派 ownership 检查 SHALL 继续拒绝 reviewer 作为其子任务
- **AND** reviewer SHALL 继续由 Host 独立只读派发，worker 的停止集合、配额、政策与复核结论权限 SHALL 不因关联而增加

### Requirement: reviewer 通过绑定工具提交唯一复核结果

reviewer SHALL 通过既有 sdable_submit_evidence_review 提交由[统一复核结果合约](../../../align-evidence-review-contract/specs/trusted-evidence-candidate-gate/spec.md)定义的一份完整结果。本 Requirement 仅拥有来源、身份和调用准入；结果形状、R/E语义及代码门禁以该合约为唯一Proposed定义。Host SHALL 从实际调用 Session 绑定持久 EvidenceReview、Ready 请求、Project、Change、Attempt、执行及精确输入，不接受 Agent 自报这些身份。工具 SHALL 只提供给受管 reviewer；根工作会话和普通子任务直接调用 SHALL 被拒绝。工具目录、上下文说明及调用准入 SHALL 使用同一会话能力声明。

Core SHALL 复用现有完整性和精确输入校验，持久接纳结论后才返回成功；相同 reviewer 和相同结论的重试 SHALL 返回既有接纳事实，冲突结论 SHALL 被拒绝。reviewer 对工作材料继续只读，不获得通用写入、交互、委派或 Ready 提交能力。复核上报 SHALL NOT 自行形成 Ready、Human Accept 或发布。

旧的从 Assistant 回复 JSON 解析复核结果的入口、Prompt 要求和执行路径 SHALL 删除，不得保留兼容回退。普通回复、过程文本或 Turn 完成 SHALL NOT 成为复核结果权威。已持久结论 SHALL 不因其后的回复或传输失败被覆盖；消费时仍须匹配当前输入，进程恢复 SHALL 保持现有 Ready 请求中断语义，不自动续作。

#### Scenario: reviewer 提交合法结果
- **WHEN** Host 绑定的 reviewer 调用专用工具，参数包含代码结论及权威输入每个 Requirement 的结论与理由，且当前精确输入仍匹配
- **THEN** Core SHALL 原子保存统一合约的完整复核及所属投影并返回成功回执
- **AND** Agent SHALL 不必传递 Project、Change、Session、请求或材料身份，后续 Ready SHALL 继续执行既有独立判定

#### Scenario: 重复上报与冲突上报
- **WHEN** 同一 reviewer 在首次成功后重试相同结论，或提交不同结论
- **THEN** 相同结论 SHALL 返回原接纳事实且不重复修改数据，不同结论 SHALL 被拒绝
- **AND** 持久化失败 SHALL 不留下部分正式结果，失败后可重试

#### Scenario: 越权身份或过期材料提交
- **WHEN** 根工作会话、普通子任务或缺少持久绑定的 reviewer 尝试提交，或复核期间相关材料、Requirement、Human 意见、规则、执行或阶段失效（包括原 ReadyRequest 已取消）
- **THEN** Host 或 Core SHALL 在接纳结果前拒绝，并保留已有来源和输入
- **AND** 工具目录的隐藏或 Prompt 说明 SHALL NOT 替代调用入口校验

#### Scenario: 回复没有上报不能形成复核结论
- **WHEN** reviewer 只返回自然语言或 JSON 回复，随后完成、失败或中断而没有已接纳的工具上报
- **THEN** 本次 Ready 请求 SHALL 返回 failed，保留未上报事实或运行失败的原结构化诊断，不接纳回复内容，不将系统失败转换为证据缺口或要求 worker 修改证据
- **AND** 本次工具调用与业务结算 SHALL 遵循 [Current Evidence 结果与旁路规则](../../../../specs/trusted-evidence-candidate-gate/spec.md)
- **AND** 不得从 commentary、final 或其他 Transcript 文本恢复旧解析路径

#### Scenario: 已接纳上报后传输中断
- **WHEN** 复核工具已成功持久接纳结果，随后 reviewer Turn 的回复或传输失败
- **THEN** 已接纳结果 SHALL 保留，Host SHALL 依据该结果与当前精确输入决定复核结论是否可用
- **AND** 其后的传输失败 SHALL NOT 把已接纳结果覆盖为失败，材料变化仍 SHALL 阻止旧结果进入 Ready
- **AND** 已保存结果不再匹配当前材料或规则时，本次 Ready 请求 SHALL 明确失败并保留历史结论，不将失效包装为对当前证据的语义拒绝
