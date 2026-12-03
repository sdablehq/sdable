# 设计

## 运用第一性原理：统一问题清单

| 现象与触发条件 | 证据及原因判断 | 责任边界与受影响路径 |
| --- | --- | --- |
| App 启动 Agent 模型探测超过 6 秒 | 原诊断 technicalDetail 为 Agent probe timed out after 6 seconds；原始 Provider 为何超过 6 秒，根本原因尚未确认。当前只能确认期限被触发 | Host 模型发现；不声称延长期限解决 Provider 性能根因 |
| 版本、认证、目录查询共享短期限 | catalog 探测期限常量同时用于短命令与模型目录 | Host catalog 探测执行；按实际操作用途区分期限 |
| 超时摘要声称进程结果接收或回收失败 | process/tasks 将探测执行失败归为 processTaskFailed；原诊断没有附加回收失败证据 | 所属错误工厂及既有进程任务边界；保留超时主错误 |
| 统一超时分类后真实原因链丢失 | 正式 core 三个 finite/close 测试均失去原生 Tokio Elapsed 来源；本轮 factory 原先只赋超时身份，未保留真实 await 到期错误 | 同一超时生产者统一携带实际来源；原断言不变，手工 deadline 不伪造 Elapsed，process 整族验证 |
| 独立 CR 发现三个草稿入口仍被执行资格阻止 | Principles 新讨论、Running Change 新会话及无 Session 的 Change 讨论页签使用 conversationAgentAvailable/selection，初始化中或失败时不能打开草稿；这三处只创建草稿，不授权执行 | ProjectEntry 三处入口复用既有 draftAvailable；principlesNewSession/changeNewSession trigger 保留，发送/refinePlan/approveAndRun 准入不变 |
| 初始化中和失败时 Composer 隐藏加载、恢复 | ProjectEntry 从空 resolved intent 推导没有可用 Agent；AssistantComposer 外层 gate 隐藏模型加载和重试 | Host 运行期目录事实到页面/统一 Composer 的投影 |

上述清单以同一启动发现调用链为范围。修复在 Host 目录 owner 提供完整运行期事实，页面消费事实；不通过 Composer 自建计时器、补模型、自动换 Agent 或解析错误文案掩盖上游缺失。

## Spec 检查与复用检查

Current `agent-connection` 已要求每次启动发现、运行期持有、失败原位恢复、同 Agent 去重及配置变更淘汰旧结果。保留四个原 Scenario 身份，修改其中「目录失败在使用位置恢复」的只读输入区表述，明确可查看状态、编辑文本草稿并重试；其余三个既有 Scenario 内容保持。新增期限和可见初始化 Scenario 承载差量。`agent-input-presentation` 的统一 Composer、不可变 Session Agent、草稿及附件 owner 继续有效。`error-reporting` 的一次分类和 handling error 保留完整既有 Scenario，仅补具体探测超时路径。

复用 Host catalog、配置测试、运行期模型目录、现有目录重试与 generation；复用共享 Composer 模型状态、诊断复制和消息准入。初始化是现有 Agent 运行期事实的投影，不是第二套连接生命周期或持久模型。目录 ready 仅说明目录可用，执行仍遵循连接、配置和 Session 的既有准入。

相关 active Changes 分别处理 runtime 来源解析、Host panic 结算和进程执行托管。本 Change 只处理启动目录发现的期限、正常失败与恢复投影，不重复建立通用监督或进程控制面。

## 最小执行模型

已有通过配置测试的 Agent 在 App 启动时自动进入初始化中；阶段覆盖当前运行期目录发现。Host 投影当前 Agent 的进行中事实，完成后为就绪或初始化失败。未配置依赖真实配置事实，不通过空目录或空 intent 推断。配置未验证继续遵循 Settings 显式测试路径，不能以重新初始化绕过配置测试。

完整一轮 Provider 模型发现执行 budget 为 30 秒，各协议步骤共享从 Provider 探测开始计算的绝对 deadline，本地版本、认证等独立短命令继续采用各自期限。清理继续使用既有独立有界预算，不通过丢弃 blocking worker 宣称进程已停止。finite 失败返回前原 owner 可另用 2 秒清理接收，Claude 显式 session/close 使用独立 30 秒预算。因此本轮目录结算、command response 与 Composer 失败终态可能晚于 30 秒；30 秒只约束 Provider 模型查询执行，不保证整个 command 或界面在 30 秒以内到达终态。本 Change 不新增即时失败回复或第二投影生命周期。期限从对应 Provider 探测执行开始计时，不承诺所有 Agent、依赖准备及整个 App 30 秒内完成。失败或空目录结束本轮等待并成为失败终态；只有显式重新初始化、配置变更或既有配置测试通过等已有触发才启动新一轮。

原位重新初始化调用启动使用的同一 Host 能力。Host 对同 Agent 在途请求去重；配置或执行基础变更淘汰旧 generation，迟到成功与失败都不得覆盖新一轮事实。UI 不计时决定终态，不自动重试。单 Agent 的失败保持局部影响；已就绪 Agent 仍按正常准入可用。

## Composer 与既有 Session

共享 Composer 从 Host 投影当前选中或绑定 Agent 的状态：初始化中展示「正在初始化…」和忙碌反馈，允许编辑文本草稿并保留已添加附件，新增附件仍遵循已知模型能力；禁止依赖目录的发送；失败展示「初始化失败」、具体原因、重新初始化与复制诊断；就绪显示正常模型选择。没有配置才提供「去配置」。新 Draft 可选择已就绪 Agent，已绑定 Session 保持原 Agent 的不可变绑定。

初始化阶段保留 Session 历史、临时草稿和附件，不因状态变更重挂并清空输入区；已有 Session 的查看和切换不被目录准入阻止。当前 Turn 的停止操作仍遵循既有 Turn 事实，目录初始化不能剥夺停止入口。消息发送恢复后仍由原 Host/Core admission 决定。

## 结构化错误

所属探测生产者区分查询到期、执行启动/退出、结果接收与真实清理失败，使用既有稳定身份传播。诊断保留可用 Agent、阶段、实际期限和耗时，未知关联保持未知；不能先转为 String 后由上层重新分类。查询超时为主错误，本轮发现结算前已观测的 finite 处理失败或 ACP 显式 session/close 失败使用既有 handling_failed 附加。Codex RegisteredProbe 的 Drop 通过原 retirement owner 异步回收；已返回响应无法包含未来才发生的回收失败，晚到失败继续使用原 owner 的独立诊断边界。本 Change 不扩展通用 retirement 生命周期，也不声称已经验证未来回收诊断与当前 response 的统一归并。重试只重做只读运行期发现，不重放 Session Turn 或业务 Action。

## 成熟模式比较

采用已有连接、目录发现和配置测试使用的异步操作模式：状态属于执行 owner，界面投影等待/成功/失败，恢复由显式动作进入同一能力。取消或迟到请求通过已有 generation 淘汰。这些约束已经有生产者和消费者；无需引入通用启动工作流、持久初始化实体或新的事件总线。外部框架的重试缓存层不能替代 Host 对本机进程、配置及 Session 的权威，因此保留最小本地扩展。

## 依赖批次与验证

1. 先确定本 delta 与 coverage；Host owner 收敛运行期事实、期限及错误通路。
2. Renderer 仅消费收敛后的事实，移除空 resolved intent 的错误 gate，接通统一 Composer 与原位恢复。
3. 覆盖成功、超时/失败、去重与过期结果、重试恢复、新 Draft/既有 Session/多 Agent；执行 OpenSpec、coverage、受影响测试与必要基础检查。

自动化 fixture 证明控制面和界面语义；真实 Agent 与原生 App 的启动、失败和恢复必须单独记录。没有执行的证据标为未验证，不以构建或 fixture 宣称原生验收。Current 推广及 Human Accept 继续保留明确治理边界。

## 收敛后的接口与文件责任

Host 复用 `ModelDiscovery` 的 Pending/Loading/Ready/Failed 与 generation，确定性投影 `initializationStates`（未配置、初始化中、ready、failed）；失败明细继续来自同一 `modelDiscovery`。不建立独立可写初始化状态机，不改变 ACP/live connection 的独立事实。

IntentResolution 增加 `displayTarget`：ready 时采用同一 selection，未 ready 时保留显式选择或首个已保存默认候选身份（合法仅指配置结构合法，不按目录 ready 挑选）。该目标仅用于展示和打开输入区，不能授权发送。既有 ChatDraft 保存 Host displayTarget 的展示快照，防止另一默认候选先 ready 使当前 Draft 自动更换 Agent、重挂 Composer 并丢失附件；该快照仅参与展示，不新增持久字段。实际 submission 必须仍经当前 selection、conversationAvailable 及 Host/Core 准入；当前 resolved selection 与展示 Agent 身份不一致时按既有 admission-failed 拒绝，显式 Agent 切换继续使用既有 adapter 与 conversationAvailable 路径。ProjectEntry 三个仅打开草稿入口（Principles 新讨论、Running Change 新会话、无 Session 的 Change 讨论页签）统一复用既有 draftAvailable，不复制执行 gate；保留现有 Session 路径及发送/refinePlan/approveAndRun 准入。新会话入口、Rail 与既有 Session 统一区分展示目标和执行资格，所有目录 pending 时仍能展示 Agent 名称及初始化状态。

Host catalog/进程边界 owner 负责期限、状态与错误；UI owner 消费初始化投影及 displayTarget；本 Change 文档 owner 负责 delta、方案和证据记录。新增超时错误 `processExecutionTimedOut` / `90808`，Host owner 已核对错误目录空位；生产者构造结构化超时，诊断带脱敏 adapter、operation、timeoutMs。本轮发现结算前已观测的清理失败使用 handling_failed 附加。

### 官方执行语义比较

协调者通过 Context7 核对当前 Tokio 官方文档：已开始的 `spawn_blocking` 工作不能被 abort 终止，`shutdown_timeout` 也不会取消已开始工作。外围 timeout 或 drop waiter 只能停止等待，不能证明底层探测已停止。因此选择将同一绝对 deadline 下沉至原 Probe/ACP 请求执行并保留原 owner 的清理责任，不新增外围等待状态机。

来源：[Tokio spawn_blocking](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)、[Tokio JoinHandle](https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html)。

### 有限执行器范围

模型目录调用显式向既有 finite 执行器传入共享绝对 deadline。普通 finite 调用仍保留原 stdin、wait、drain 的各阶段期限，避免本 Change 改变无关命令的累计等待行为；清理继续采用独立 owner budget。统一 `processExecutionTimedOut` 分类由真实超时生产者完成，不依赖错误文案。
