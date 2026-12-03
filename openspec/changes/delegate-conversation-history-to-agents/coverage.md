# Scenario coverage

> 2026-10-09 Current 收口：本轮已合入 init 的紧凑呈现与共享展示条款已推广；本表保留原有 Scenario 映射和历史结果，已推广条款以 Current 为准，其余仍属于 active delta。实际范围、证据及未完成实机验收见统一推广记录，不得把历史或 fixture 结果推断为本轮原生 PASS。

状态：工程实现与自动化收口；本 Change 的 Agent 能力继续 Proposed。2026-09-30，storage-compatibility 部分已由 [Current](../../specs/storage-compatibility/spec.md) 承接，表中对应行作为历史验证映射保留；其余行覆盖全部 Proposed 精确地址，并沿用 quality 的现有 Test Definition，不新建测试权威。定义映射表示责任归属，不声称其中所有发布级步骤都已运行。实际结果与证据边界见 [verification.md](verification.md)。

2026-09-30 展示部分推广时，两个完整成立 Requirement 及 11 条对应映射移出，当时剩余 149 条 Proposed 地址。与存储 Current 收口和 ACP MCP 修复合并后，当前 141 条 Proposed 地址均有映射，另保留 12 条已推广存储 Scenario 的历史映射。混合 Requirement 中与 Current 一致的展示 Scenario 是继承基线，具体边界见推广核对。

证据组：H = ACP peer / Host history cache / browser Agent-history / 隔离真实 Codex；G = Core Review 及 Host Definition recovery/materialization/projection；I = Core interaction fact / Host capabilities 与 user_input；D = Core delegation continuation / Host subagent communication；S = Core Session/queue/anchor 与相关会话契约、浏览器回归；M = 维护来源、转换、重开、备份、拒绝测试及兼容性门禁。原生 UI、旧发布物共存拒写、签名更新与断电验收不由这些组推断。

| Capability | Requirement | Scenario | 既有 Test Definition | 证据组 |
| --- | --- | --- | --- | --- |
| agent-tool-access | Host 能力目录由当前执行入口派生 | Agent 读取当前能力 | session-runtime | H |
| agent-tool-access | Host 能力目录由当前执行入口派生 | 恢复期间发现当前工具且不执行 | session-runtime | H |
| agent-tool-access | Host 能力目录由当前执行入口派生 | 恢复完成后使用同一目录继续 | session-runtime, change-history-native | H |
| agent-tool-access | Host 能力目录由当前执行入口派生 | 目录读取不依赖初始化快照 | session-runtime | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 结算回执与历史读取交错 | session-runtime, preview-browser | H |
| agent-conversation-presentation | 问答历史保留明确配对并直接呈现 | 无 Agent 顺序锚点时阅读独立治理问答 | chat-activity, chat-governance, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 由已保存的展示锚点恢复助手身份 | session-runtime | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 分页与重试保持已验证身份 | session-runtime | H |
| agent-conversation-presentation | 恢复对话合并可定位治理事实且不重复绘制 | 问答在重新进入后回到原 Part | chat-activity, preview-browser, session-runtime | H |
| agent-conversation-presentation | 恢复对话合并可定位治理事实且不重复绘制 | 正文准确承载 Definition 与确认 | chat-activity, definition-review, preview-browser | G |
| agent-conversation-presentation | 恢复对话合并可定位治理事实且不重复绘制 | 更早页面或恢复失败保留治理可读性 | chat-activity, preview-browser, session-runtime | H |
| agent-conversation | Agent 正文与 SDable 治理事实具有独立所有权 | 普通输出结束并重启 | core, chat-governance, session-runtime | S |
| agent-conversation | Agent 正文与 SDable 治理事实具有独立所有权 | 治理材料独立于会话正文 | core, chat-governance, session-runtime | S |
| agent-conversation | Agent 正文与 SDable 治理事实具有独立所有权 | 未决输入保留而已知交付清理 | core, chat-governance, session-runtime | S |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 历史先于 load 响应到达 | core, session-runtime, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 同时打开和分页 | core, session-runtime, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 重试取得新历史快照 | core, session-runtime, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 重放的未完成活动不冒称取消 | core, session-runtime, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 仅 resume 或恢复不可用 | core, session-runtime, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 执行工作区回收后读取原 Agent 历史 | core, codex-live | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 历史工具和许可保持被动 | core, session-runtime, preview-browser | H |
| agent-conversation | ACP 历史读取独立于 Turn 执行 | 首次 prompt 前保存 Provider 身份 | core, session-runtime, preview-browser | H |
| agent-tool-access | 治理交互响应先持久后交付 | 保存失败或过期响应 | core, chat-governance, session-runtime | I |
| agent-connection | 浏览会话仅恢复 Agent 历史 | 打开已有 Session 或空白 Chat | change-detail-presentation, service-runtime, session-runtime | H |
| agent-connection | 浏览会话仅恢复 Agent 历史 | 显式连接失败并重试 | change-detail-presentation, service-runtime, session-runtime | H |
| agent-connection | 浏览会话仅恢复 Agent 历史 | 已验证 Agent 尚未连接 | change-detail-presentation, service-runtime, session-runtime | H |
| agent-connection | Agent 可用性约束对话操作 | Agent 在对话期间断开连接 | agent-adapters, chat-governance | S |
| agent-connection | 会话恢复保留原身份并明确可重试失败 | 模型切换恢复失败保留原 Provider 身份 | core | H |
| agent-connection | 普通对话历史归 Provider 持有 | 重启后读取原 Agent 历史 | core, codex-live | H |
| agent-connection | 会话恢复保留原身份并明确可重试失败 | 历史读取失败后展示原因并显式重试 | core | H |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 | Provider 支持 Session resume | agent-adapters, session-runtime | H |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 | Provider 不支持 Session resume | agent-adapters, session-runtime | H |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 | Provider 请求 Permission | agent-adapters, session-runtime | H |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 | Provider 能力不完整 | agent-adapters, session-runtime | H |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 | 协议版本不被支持 | session-runtime, setup-guide | H |
| agent-connection | Operation 决定对话连接复用与治理工具范围 | 进入新的执行 Operation | session-runtime, setup-guide | H |
| agent-connection | Operation 决定对话连接复用与治理工具范围 | 同一 Operation 连续 Turn | session-runtime, setup-guide | H |
| agent-connection | Operation 决定对话连接复用与治理工具范围 | 治理工具面随阶段变化 | session-runtime, setup-guide | H |
| agent-connection | 普通对话历史归 Provider 持有 | 首次启动存在旧 Session JSON | session-runtime, setup-guide | H |
| agent-connection | 普通对话历史归 Provider 持有 | 旧 Session JSON 导入失败 | session-runtime, setup-guide | H |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | 两个 Session 同时执行 | chat-governance | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | 后台 Session 请求权限或完成 | chat-governance | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | 启动回执仍在等待当前 Turn | session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | Human 打开 Change Discussion | session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | 同一 Session 重复提交 | session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | 一个 Session 提交持久修改 | session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | Human 分页读取 Transcript | session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 和权限请求按 Session 隔离 | 子许可在父入口呈现且回答原请求 | session-runtime, setup-guide | S |
| agent-conversation | 消息事件分别记录来源与行为类型 | 产品入口生成讨论请求 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 消息事件分别记录来源与行为类型 | 其他产品生成入口 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 消息事件分别记录来源与行为类型 | 普通输入和用户编辑 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 消息事件分别记录来源与行为类型 | 持久恢复和失败 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 消息事件分别记录来源与行为类型 | 旧数据来源未知 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 预设任务与交互响应按消息语义呈现 | 预设任务在统一矩形内展示品牌与标题 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 预设任务与交互响应按消息语义呈现 | 发送气泡统一浅青色并限制宽度 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation | 预设任务与交互响应按消息语义呈现 | 预设正文在同一矩形内展开 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation-presentation | 预定义场景统一标题与正文 | 所有预定义入口 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation-presentation | 预定义场景统一标题与正文 | 交互回答即时进入来源 Session 的对话流 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation-presentation | 预定义场景统一标题与正文 | Agent 只消费正文 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation-presentation | 预定义场景统一标题与正文 | 失败与历史恢复 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation-presentation | 预定义场景统一标题与正文 | 中断后编辑预定义消息 | chat-activity, chat-governance, preview-browser | S |
| agent-conversation-presentation | 消息阶段仅来自可验证的协议事实 | 流式阶段经持久化和重启保留 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 过程说明按消息阶段折叠并保留展开选择 | 最终答复开始时整轮过程统一收起 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 过程说明按消息阶段折叠并保留展开选择 | 最终答复中断后恢复完整过程 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 过程说明按消息阶段折叠并保留展开选择 | 过程展开选择在结论流式更新期间保持 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 过程说明按消息阶段折叠并保留展开选择 | 未知阶段和异常内容不被隐藏 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 过程说明按消息阶段折叠并保留展开选择 | 治理内容始终独立可见 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 聊天用时与完成时刻按所属轮次呈现 | 过程折叠后流式输出只有一处用时 | chat-activity, preview-browser | H |
| agent-conversation-presentation | 聊天用时与完成时刻按所属轮次呈现 | 过程折叠标题展示关联 Turn 用时 | chat-activity, preview-browser | H |
| agent-activity-presentation | 内部活动类别按结构化来源判定并更新 | 审批类别跨更新与恢复保持 | chat-activity, preview-browser | S |
| agent-activity-presentation | 内部活动类别按结构化来源判定并更新 | 临时思考提示不替代真实工具 | chat-activity, preview-browser | S |
| agent-activity-presentation | 内部活动类别按结构化来源判定并更新 | 异常与未知工具保持明确 | chat-activity, preview-browser | S |
| agent-activity-presentation | 内部活动类别按结构化来源判定并更新 | 已结束的内部提示不堆积为历史条目 | chat-activity, preview-browser | S |
| agent-activity-presentation | 活动类别按精确原生身份保存与恢复 | 临时提示跨正文历史与恢复保持一致 | chat-activity, preview-browser | S |
| agent-activity-presentation | Provider activity retains its observed identity through the shared Turn | ACP title differs from actual tool identity | chat-activity, chat-governance, definition-review, module-errors, preview-browser, session-runtime, session-runtime-live, styles | H |
| agent-activity-presentation | Provider activity retains its observed identity through the shared Turn | Tool update settles after a thought or parent update | chat-activity, chat-governance, definition-review, module-errors, preview-browser, session-runtime, session-runtime-live, styles | H |
| agent-activity-presentation | Provider activity retains its observed identity through the shared Turn | Existing Session data requires an explicit offline copy upgrade | chat-activity, chat-governance, definition-review, module-errors, preview-browser, session-runtime, session-runtime-live, styles | H |
| agent-activity-presentation | Provider context compaction retains an explicit conversation boundary | Structured compaction starts and settles on the same Part | session-runtime | H |
| agent-activity-presentation | Provider context compaction retains an explicit conversation boundary | Missing terminal event does not invent success | session-runtime | H |
| agent-activity-presentation | Provider context compaction retains an explicit conversation boundary | Compaction is a visible localized boundary | chat-activity, preview-browser | H |
| agent-activity-presentation | Provider context compaction retains an explicit conversation boundary | Interrupted compaction and diagnostics survive recovery | core, preview-browser, session-runtime | H |
| agent-activity-presentation | Provider context compaction retains an explicit conversation boundary | Unknown and historical activity remains truthful | chat-activity, core, session-runtime | H |
| agent-activity-presentation | Provider context compaction retains an explicit conversation boundary | Session payload expansion uses explicit versioned maintenance | core | H |
| agent-conversation | Session 独立拥有普通消息队列 | 空闲 Session 收到消息 | preview-browser, project-entry-errors, session-runtime | S |
| agent-conversation | Session 独立拥有普通消息队列 | 运行中连续发送 | preview-browser, project-entry-errors, session-runtime | S |
| agent-conversation | Session 独立拥有普通消息队列 | 编辑或删除排队消息 | preview-browser, project-entry-errors, session-runtime | S |
| agent-conversation | Session 独立拥有普通消息队列 | 暂停、失败与重启 | preview-browser, project-entry-errors, session-runtime | S |
| agent-conversation | Session 独立拥有普通消息队列 | 旧保存意见入口退役 | preview-browser, project-entry-errors, session-runtime | S |
| workspace-navigation-presentation | Session Rail 固定创建入口并保留静态悬停表面 | Human hover New Session 控件 | chat-governance | S |
| workspace-navigation-presentation | Session Rail 依据当前 Space 投影会话归属与注意状态 | Change 进入 Terminal Stage | chat-governance | S |
| workspace-navigation-presentation | Session Rail 依据当前 Space 投影会话归属与注意状态 | 非 Terminal Change 中的 Session 已读且停止 | chat-governance | S |
| workspace-navigation-presentation | Session Rail 依据当前 Space 投影会话归属与注意状态 | Session 同时具有活跃 Turn 和未读事件 | chat-governance | S |
| workspace-navigation-presentation | 选中会话仅在 Discussion 为当前目标时与主区域连接 | Human 选择 Rail Session | module-errors, project-entry-errors, session-runtime | S |
| workspace-navigation-presentation | 选中会话仅在 Discussion 为当前目标时与主区域连接 | Discussion 不是当前目标时断开 Session 连接 | module-errors, project-entry-errors, session-runtime | S |
| agent-tool-access | Host 统一承接有界交互请求 | 既有选择题迁移 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 表单返回结构化回答 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | URL 交互保留外部边界 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 取消与失效拒绝迟到结果 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 界面恢复与保存失败 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 既有权限请求迁移 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 交互从输入区延伸 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 回答后恢复输入草稿 | definition-review, preview-browser, session-runtime | I |
| agent-tool-access | Host 统一承接有界交互请求 | 回答出现在同轮原始位置 | definition-review, preview-browser, session-runtime | I |
| agent-conversation-presentation | 问答历史保留明确配对并直接呈现 | 回答一题或多题 | chat-activity, chat-governance, preview-browser | H |
| agent-conversation-presentation | 问答历史保留明确配对并直接呈现 | 重新读取问答历史 | chat-activity, chat-governance, preview-browser | H |
| agent-conversation-presentation | 问答历史保留明确配对并直接呈现 | 取消或历史缺少结构 | chat-activity, chat-governance, preview-browser | H |
| agent-conversation | Agent Turn 提交具有稳定且可判冲突的身份 | IPC 响应丢失后重试同一提交 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 提交具有稳定且可判冲突的身份 | Turn ID 被不同输入复用 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 提交具有稳定且可判冲突的身份 | 相同 Turn 仍在执行 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | S |
| agent-conversation | Agent Turn 提交具有稳定且可判冲突的身份 | Human 显式重试 unknown Turn | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | S |
| agent-conversation-presentation | Definition 文档使用稳定页签 | 文档乱序到达 | chat-activity, definition-review, markdown-rendering, preview-browser | G |
| agent-conversation-presentation | Definition 文档使用稳定页签 | 总览展示完整材料 | chat-activity, definition-review, markdown-rendering, preview-browser | G |
| agent-conversation-presentation | Definition 文档使用稳定页签 | 完整方案没有需求 | chat-activity, definition-review, markdown-rendering, preview-browser | G |
| agent-conversation-presentation | Definition 文档使用稳定页签 | Definition 输出中断时保留已到达材料 | chat-activity, definition-review, markdown-rendering, preview-browser | G |
| agent-input-presentation | Composer 提交按 Turn 接纳边界清空与恢复 | Human 提交后 Composer 立即清空 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | H |
| agent-input-presentation | Composer 提交按 Turn 接纳边界清空与恢复 | Turn admission 失败恢复精确草稿 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | H |
| agent-input-presentation | Composer 提交按 Turn 接纳边界清空与恢复 | 已接纳的执行失败不恢复草稿 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | H |
| agent-input-presentation | Composer 提交按 Turn 接纳边界清空与恢复 | 较新的输入或 Session 使旧提交回调失效 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | H |
| agent-input-presentation | Composer 提交按 Turn 接纳边界清空与恢复 | 普通运行状态更新不阻止失败恢复 | chat-governance, module-errors, preview-browser, project-entry-errors, session-runtime, setup-guide | H |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 重启后查看子历史 | core, session-runtime, preview-browser | D |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 子结果交付给父 | core, session-runtime, preview-browser | D |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 读取子详情不执行任务 | core, session-runtime, preview-browser | D |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 正常完成后再次查看 | core, preview-browser, session-runtime | D |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 应用在子任务执行中重启 | core, preview-browser, session-runtime | D |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 用户经父会话明确继续 | core, preview-browser, session-runtime | D |
| agent-subagents | 子历史恢复和重试不隐式重复执行 | 归档或删除父会话 | core, preview-browser, session-runtime | D |
| agent-subagents | 父子消息与追加任务保持持续交互和一次投递 | 运行中的子任务接收补充 | core, preview-browser, session-runtime | D |
| agent-subagents | 父子消息与追加任务保持持续交互和一次投递 | 向待命子任务追加工作 | core, preview-browser, session-runtime | D |
| agent-subagents | 父子消息与追加任务保持持续交互和一次投递 | 子结果回到父会话 | core, preview-browser, session-runtime | D |
| agent-subagents | 父子消息与追加任务保持持续交互和一次投递 | 有界等待可被新输入打断 | core, preview-browser, session-runtime | D |
| agent-subagents | 父子消息与追加任务保持持续交互和一次投递 | 投递回执未知 | core, preview-browser, session-runtime | D |
| agent-subagents | 子详情仅供查看并保留父交互现场 | 打开子详情并返回父 | core, preview-browser, session-runtime | D |
| agent-subagents | 子详情仅供查看并保留父交互现场 | 父跟进与子过程流式到达 | core, preview-browser, session-runtime | D |
| agent-subagents | 子详情仅供查看并保留父交互现场 | 后台子需要审批或结束 | core, preview-browser, session-runtime | D |
| agent-subagents | 子详情仅供查看并保留父交互现场 | 子能力不可用或历史不完整 | core, preview-browser, session-runtime | D |
| agent-subagents | 待决父子输入按实际进入 Turn 输入结清 | 未读消息跨普通导航保留 | core, session-runtime, preview-browser | D |
| agent-subagents | 待决父子输入按实际进入 Turn 输入结清 | 输入进入 Turn 后的已知或未知结算 | core, session-runtime, preview-browser | D |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 旧布局转换并再次打开 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 旧治理材料无法归属 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 旧交互缺少可选展示锚点 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 旧交互来源冲突或无法证明 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 早期交互直接保存回答正文 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 历史 Review 的旧意图字段显式转换 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 没有 Agent 历史副本 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 已发布步骤保持不可变 | core, release-framework | M |
| storage-compatibility | 会话所有权转换保留治理依据并退役正文副本 | 旧未完成转换不得替换执行器 | core, release-framework | M |
| storage-compatibility | 迁移步骤不可变且随拥有格式的发布物交付 | 已发布步骤被修改或迁移链缺失 | core, preview-runtime, release-framework | M |
| storage-compatibility | 迁移步骤不可变且随拥有格式的发布物交付 | 发布兼容性能力 | bundle, release-framework | M |
| storage-compatibility | 迁移步骤不可变且随拥有格式的发布物交付 | 新执行器取代旧目标转换 | core, release-framework | M |
| agent-connection | Provider 声明的执行能力投影到界面 | 界面决定编辑被中断的消息 | chat-governance, session-runtime | H |
| agent-connection | Provider 声明的执行能力投影到界面 | 能力未声明 | chat-governance, session-runtime | H |
| agent-connection | Provider 声明的执行能力投影到界面 | Human 自定义的 Agent 声明能力 | chat-governance, session-runtime | H |
| agent-connection | Provider 声明的执行能力投影到界面 | 未实现原生纠正时拒绝所有连接分支 | chat-governance, session-runtime | H |
| agent-conversation-presentation | Agent 历史恢复使用轻量加载提示 | 打开 Session 等待恢复上下文 | preview-browser, styles | H |
| agent-conversation-presentation | Agent 历史恢复使用轻量加载提示 | 恢复结果替换加载提示 | preview-browser | H |

## 2026-09-29 问答展示修订

| Proposed Scenario | 验证落点 | 状态 |
| --- | --- | --- |
| 无 Agent 顺序锚点时阅读独立治理问答 | session-feedback.spec.ts：保留独立治理说明；问答、取消与旧字面响应共用用户气泡，不增加“你的决定”标题 | 通过；见 refine-conversation-feedback/verification.md |

修订背景、共享面板差量和统一验证记录见 [refine-conversation-feedback](../refine-conversation-feedback/proposal.md)。

## 2026-09-29 历史读取与结果回执交错

| Proposed Scenario | 验证落点 | 状态 |
| --- | --- | --- |
| 结算回执与历史读取交错 | agent-history-refresh.spec.ts：延迟 Provider read、先到回执、snapshot 代次、同代次新内容与 metadata、首次绑定、分页、切换与恢复；stored_turn_result 生产结果来源核对 | 修复前回归已失败；新增 11 项和既有 5 项修复后通过 |

正式目标 Provider 原文和实际 app-server 回读均完整。Human 后续澄清原现场是独立治理内容错位置顶；该读取竞态是受控回归确认的独立缺陷，不作为原现场根因。

## Review 条款转交（2026-10-16）

“Definition 确认基于独立持久 Review”及两个既有 Scenario 已完整转入 fix-definition-review-confirmation，其中确认与适用性语义按新 delta 修订。原有执行结果保持历史范围，不作为新规则的通过证据；本表移除对应两行，前述既往统计不代表转交后的实时计数。其余 Proposed 与历史映射不变。

## 2026-10-17 冷恢复权限局部推广

三个权限场景已转交独立的完整 Requirement「Session 历史冷恢复沿用最后一个持久 Turn 的权限」推广至 Current；原历史所有权与恢复差量继续 Proposed。剩余 136 个实际 Proposed 地址保留原映射。推广及未执行回归的边界见推广记录。

## 2026-10-17 公共提交 Current 基线继承

以下三项继承 Session 公共提交推广的 Current 基线；本 Change 自身的历史所有权与恢复差量仍为 Proposed。映射不代表完整 Catalog 或其他 Provider 已验证。

| Capability | Requirement | Scenario | 既有 Test Definition | 证据组 |
| --- | --- | --- | --- | --- |
| agent-conversation | 内置消息按同一准入规则投递 | 内置消息共用投递与展示封装 | core, preview-browser | S |
| agent-conversation | 内置消息按同一准入规则投递 | 交互继续消息在入队与准入之间保持来源 | core | S |
| agent-conversation | Session 独立拥有普通消息队列 | 旧的未准入继续消息按原身份重试 | core | S |

## 预设输入与公开思考摘要

- 「预设默认任务与主动输入分层」：既有 `chat-governance` 的 `AssistantThread.browser.vitest.test.tsx` 验证两个正文区域与按需分割线；Host `predefined_input_projects_the_same_segments_live_and_after_provider_replay` 验证 UTF-8 边界、原始正文和重放；Core 返工仓储用例验证本次命令与意见对应，普通继续无返工输入。真实 Codex 验收入口为 `real_codex_restart_loads_history_and_continues_bound_session`。
- 「Reasoning channels require observed protocol facts」、「Structured reasoning follows its observed channel in the timeline」、「Reasoning replay retains exact Part and channel identity」的四条继承 Scenario 和「Chat activities share compact vertical spacing」使用 `vitest-node` 和 `vitest-browser`，以 `structuredReasoning.vitest.test.ts` 和 `StructuredReasoning.browser.vitest.test.tsx` 验证真实顺序、正文、空提示及分组，并在完整聊天中验证通过审批随工具归组、拒绝审批独立成行及各活动块的间距。`projectEvent.vitest.test.ts` 覆盖审批状态更新与相同事实重放的分组一致性。这里只显示 Provider 已公开的摘要。

本次定向验证：四个相关 Change 的 OpenSpec strict 校验与 Current Scenario coverage 生成通过；桌面 TypeScript、源码行数和 85 项定向 Vitest 通过。隔离检出 Host 测试编译通过，输入协议与接纳 24 项、会话标题 1 项通过；返工命令读取的 Core 用例通过。真实 Codex 使用正式 Connector 与受支持模型完成首轮回信，但附带技能上下文预算提示，现有精确输出断言在重启重放前失败。未验证原生 App，也未在用户原 Change 上复现；方案修订内容套件的 5 条旧文案失败已用 Git 基线复现。

- 独立 CR 回归：「预设默认任务与主动输入分层」由 Host `structured_replay_keeps_provider_extras_outside_the_verified_input` 直接走 Provider chunk 投影，检查 UTF-8 分段、附带资源和文本、原纠正正文。「业务返工与 Agent 调度分离」由 Core `rework_input_survives_until_first_managed_worker_admission` 验证重开 Project 后的原返工意见，及无 Turn、绑定轮次、接纳执行 Turn 三个边界。

独立 CR 修复验证：98 项定向前端测试、Catalog 前端构建与源码规模、三项 active Change 的 OpenSpec strict、Current Scenario coverage、Core 返工回归和主分支生产 Host 编译通过。主分支 Host 测试编译被另一个 Definition 修改中残留的 `write_named_documents_with_steps` 引用阻断；在 `b4a240c96` 基线应用同一 Rust 差量后，25 项 Host 输入重放测试通过。真实 Codex 通过上游 ACP Connector 和 Host 默认模型完成首轮，重启后的 `session/load` 被持久 Provider 绑定检查拒绝，尚未进入输入重放；原生 App 页签切换和公开摘要长文分页未单独验收。
