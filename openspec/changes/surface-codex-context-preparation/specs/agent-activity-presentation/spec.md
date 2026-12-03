## MODIFIED Requirements

### Requirement: Provider context compaction retains an explicit conversation boundary

Host SHALL 仅在所属 Provider 边界识别已支持的结构化压缩元数据，将其归一化为既有工具 Part 上的 `activityKind=contextCompaction`，并在实时投影与 Agent 实际重放的历史中保留原生 ID 和观测状态；SDable SHALL NOT 持久化压缩正文检查点。系统支持已验证的 Codex 与 Claude ACP 元数据 version 1。标题、普通 `kind=think`、不支持的元数据版本或其他 Provider 未验证的私有元数据 SHALL NOT 建立压缩分类。后续更新省略元数据时 SHALL 保留已知分类。该展示分类 SHALL NOT 触发压缩或改变 Turn、权限、Project、Change 的权威。

Codex 上下文准备 SHALL 是独立的临时实时提示，不得成为工具 Part、Message Part、持久事实或推断出的成功。只有实际收到的 app-server 已完成 response item，其 `internal_chat_message_metadata_passthrough.content_item_kinds` 含 `compaction.auto_fallback_prompt` 时，SHALL 建立准备提示；`token_budget.reminder` 与其他 kinds SHALL NOT 触发提示。完成能力协商后，Connector SHALL 仅通过版本化 ACP `session_info_update._meta` 扩展发送 Thread ID、Turn ID、raw item ID 和已报告的 kinds。SHALL NOT 发送内部 prompt 正文、notes、完整原始事件或旁路消息。Codex Provider SHALL 仅对匹配的活动 Session 与 Turn 接受该扩展，并经既有增量流投影“正在整理上下文” / “Organizing context”。没有收到 raw item、未协商该扩展或该恢复路径没有提供 raw event 时，SHALL NOT 显示准备提示，SHALL NOT 阻挡连接或 Turn，也 SHALL NOT 补造历史。Codex 正式 compaction 开始时 SHALL 使用相同主文案。原生 compaction Part 投影时，Host/UI SHALL 在同一次投影中撤下临时提示，并以原生 ID 展示 Part；由于两个原始事件没有共享 ID，任一层 SHALL NOT 合成共享 ID。

临时提示 SHALL NOT 持久化或作为历史回放，不得创建 Part、修改正式 compaction Part 或改变 Turn 终态。同一 Turn 仍活动时，重新挂载页面 MAY 读取当前 Host 快照。进程重启 SHALL NOT 从历史产物恢复准备提示。History SHALL 仅显示 Provider 实际重放的 Part。cold resume 后没有实际收到新的 raw 准备信号时 SHALL 不显示准备提示，但该 Session SHALL 仍可正常连接并执行 Turn；正式压缩 Part 仍按自身原生事实显示。普通工具 SHALL NOT 清除当前提示；正式 compaction 开始或完成、Turn 结束/取消/失败、断连或 Session 替换时 SHALL 清除提示。重复或过期的 raw item ID、较旧 Turn 及不匹配的 Session SHALL 被忽略；新 Turn SHALL 不带上一个提示。独立的正式完成事件 SHALL 保持 completion-only Part 语义，SHALL NOT 合成准备提示或开始事件。除原始信号明确表达的内容外，提示 SHALL NOT 被展示为已证明的自动/手动意图。

#### Scenario: Structured compaction starts and settles on the same Part
- **WHEN** 已支持的 Codex 或 Claude ACP 发送带 `_meta.contextCompaction.version=1` 的 `tool_call` 或 `tool_call_update`
- **THEN** Host SHALL 按报告的 toolCallId 保留同一个压缩 Part，以及真实的 running、complete 或 incomplete 状态
- **AND** 省略元数据的更新 SHALL 保留已知分类；仅收到完成事件或历史重放时 SHALL 建立相同分类，不补造先前的 running 事件

#### Scenario: Missing terminal event does not invent success
- **WHEN** 已识别的压缩在 ACP prompt 正常结束时仍为 `in_progress`
- **THEN** Host SHALL 将该 Part 收束为 incomplete，保留其 ID、分类和诊断；普通 running 工具 SHALL 保持既有 Turn 收束行为

#### Scenario: Compaction is a visible localized boundary
- **WHEN** 已识别的压缩出现在消息、推理或工具之间
- **THEN** Assistant SHALL 显示一个紧凑压缩图标和本地化标题：当前 Codex 正式压缩使用“正在整理上下文 / Organizing context”；当前 Claude 正式压缩保留“正在压缩上下文 / Compacting context”；实际完成使用“上下文已压缩 / Context compacted”；incomplete 或非当前的未终结活动使用中性“上下文压缩 / Context compaction”
- **AND** incomplete SHALL NOT 单独产生失败或阻塞标识、暗示成功，或把包含它的 Assistant 消息分类为失败
- **AND** 该边界 SHALL 按观测顺序保持在相邻工具组及最终回答过程折叠之外；重新加载后仅在 Agent 实际重放标识字段时显示
- **AND** 来源元数据没有区分自动与手动时 SHALL NOT 展示为自动压缩；运行反馈 SHALL 遵循既有 current-Part 规则，终态和 reduced-motion 呈现保持静态

#### Scenario: Interrupted compaction and diagnostics survive recovery
- **WHEN** 压缩失败、所在 Turn 被中断，或重启收束未完成工作
- **THEN** 既有 Part SHALL 保留压缩分类、incomplete 状态和可访问详情中的诊断内容，不仅因 Part 状态而产生 incomplete 或通用失败标签
- **AND** 真实的当前 Turn 失败、待处理交互、暂停的非空队列或执行阻塞 SHALL 继续由各自权威驱动的界面独立展示
- **AND** 实时投影与 Agent 实际重放的历史 SHALL 保持观测语义；后续独立 Turn SHALL NOT 激活旧压缩的动画或推断其完成

#### Scenario: Unknown and historical activity remains truthful
- **WHEN** 扩展缺失、格式不合法、版本不受支持，或来自尚未验证支持的 Provider
- **THEN** 普通工具事实 SHALL 保持可用，不提升为压缩分类，也不丢弃诊断
- **AND** Compact conversation 等旧标题 SHALL NOT 被追溯分类为压缩

#### Scenario: Session payload expansion uses explicit versioned maintenance
- **WHEN** 内存中的 Provider 投影增加仅用于展示的活动枚举值
- **THEN** 该展示扩展 SHALL NOT 要求 Session 存储升级；任何独立的持久治理数据变更 SHALL 使用已登记的版本化维护流程
- **AND** 正常运行 SHALL 按 storage-compatibility 拒绝不兼容的旧版或未来版本；只有既有的停止写入、完成备份的 Project 集合维护流程 MAY 发布持久数据转换

#### Scenario: Codex 准备标记开始临时提示
- **WHEN** Codex app-server 发出已完成的 raw response item，且 `internal_chat_message_metadata_passthrough.content_item_kinds` 含 `compaction.auto_fallback_prompt`
- **THEN** Connector SHALL 在已协商版本的 ACP `session_info_update._meta` 扩展中仅转发 Thread ID、Turn ID、raw item ID 和已报告的 kinds，Codex Provider SHALL 经既有增量流显示当前 Turn 提示“正在整理上下文” / “Organizing context”
- **AND** `token_budget.reminder`、不含精确准备 kind 的 item 及未协商的扩展 SHALL NOT 创建提示
- **AND** SHALL NOT 产生内部 prompt 正文、notes、完整原始事件、平行 Part 或合成身份

#### Scenario: 正式压缩接管准备提示
- **WHEN** 正式 Codex compaction 开始 Part 到达，且同一 Session 和 Turn 有准备提示
- **THEN** 同一次投影 SHALL 清除提示，并以原生 Part ID 显示正式 Part；主文案保持“正在整理上下文” / “Organizing context”
- **AND** raw 准备 item ID 与正式 Part ID SHALL 保持不同，SHALL NOT 推断二者有关联
- **AND** 单独到达的完成事件 SHALL 清除当前准备提示并按真实完成状态显示；它 SHALL 保留 completion-only 语义，SHALL NOT 合成准备提示或开始事件

#### Scenario: 准备提示只属于当前活动 Turn
- **WHEN** 普通工具到达、匹配的页面重挂读取活动 Host 快照、Turn 结束/取消/失败、Session 断连或被替换，或另一个 Turn 开始
- **THEN** 普通工具 SHALL 保留当前提示；匹配的活动快照 MAY 显示提示；所列终态或所有权变化 SHALL 清除提示；下一 Turn SHALL 不含此前提示
- **AND** 重复或过期 raw item、较旧 Turn 或不匹配 Session SHALL NOT 改变当前提示
- **AND** history SHALL 仅包含 Agent 实际重放的 Part，进程重启 SHALL NOT 恢复临时提示

#### Scenario: 冷恢复缺少 raw 信号时继续正常对话
- **WHEN** Thread 在进程重启后恢复，但当前恢复路径没有提供 raw 准备事件或尚未协商准备扩展
- **THEN** Host SHALL 不显示或补造上下文准备提示，不得从此前 Turn 或历史记录恢复该提示
- **AND** Thread SHALL 保持可连接并可执行新 Turn；若正式 compaction Part 实际到达，SHALL 仅按该 Part 的原生身份、状态和详情展示
- **AND** 新 Turn 结束、取消、失败或 Session 断连时，既有清理语义 SHALL 正常生效
