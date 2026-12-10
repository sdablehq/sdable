# 第 0 阶段 · Agent 接入的上下文与接口

内部架构设计稿，供第一阶段骨架和第二阶段能力迁移共同引用。调研基线为 `3ccd4dca6`。下文的接口签名表达建议的职责、方向与时序，具体类型沿用仓库中的领域类型。产品行为以 Current Spec 为准，相关 active Change 单列于文末。

## 1. 上下文地图

Sdable 用自己的语言发布命令、接收事实。每个 Provider 适配器是这套语言与其原生 Agent 之间的防腐层。ACP 提供双方采纳的协议语言。三者是三个责任范围。DDD 中的 Session 聚合属于 Sdable，ACP 属于协议基础设施，每家的原生模型及其版本演进由上游拥有。

```mermaid
flowchart LR
    S["Sdable · Core 与 Host"] -->|"业务命令、查询、停止"| P["所选 Provider 的适配器"]
    P -->|"归一化事实、审批请求、操作结果"| S
    P -->|"标准操作或本家的扩展调用"| A["公共 ACP 会话与传输"]
    A -->|"响应、通知、对端请求、断连"| P
    A <-->|"协商后的 ACP 连接"| N["原生 ACP 对端或受管连接器"]
```

图中的箭头表示运行时消息方向。**编译依赖**按接口的定义权安排：Sdable 定义它调用的端口以及接收回调的契约；具体适配器实现这些端口并使用 ACP；ACP 传输不导入业务 Session 或厂商实现。装配入口根据已选接入创建适配器。Host 仍持有进程和连接资源，允许用同一个 Rust Host 和现有 sidecar 实现这张图。

| 责任范围 | 权威语言与数据 | 操作与失败由谁处理 |
|---|---|---|
| Sdable 会话与执行 | Session、Turn、队列项及 revision、输入来源、可发布的 Part、持久锚点、权限与委派范围 | Core 管准入、FIFO、归属和持久结算。Host 管连接资源、命令编排、交互等待及发布。界面消费其投影。 |
| 各 Provider 适配 | 原生会话、消息或 item 身份、扩展能力、原生事件、版本和私有回执 | 每家决定如何投递、如何认出结果、有哪些可验证的历史材料、何时能释放本家的原生等待。直接 ACP 和受管 sidecar 都服从同一业务端口。 |
| 公共 ACP | 协议版本、声明的协议能力、标准方法与内容块、请求 ID、响应、通知、对端请求 | 完成传输、请求关联、标准编解码和断连传播。调用的超时或等待策略由调用者选择，传输按策略执行。私有扩展的名字及 payload 只在所属适配器中得到解释。 |

**共享的准入依据是契约归属。** ACP 标准字段可由公共 ACP 实现一次；Sdable 正式发布的接口可由其所属边界统一验证，例如 MCP 调用归属。厂商或特定连接器的解释规则由各家分别实现，即使四家中三家的代码相同。JSON 编解码、读写、进程等待等没有厂商语义的基础操作可复用。

## 2. 身份与生命周期

| 概念 | 建立和失效 | 跨界时携带什么 |
|---|---|---|
| Provider 接入定义 | 随接入注册，描述如何准备和连接。Host 选择一次具体实现 | 标识用于配置、装配与诊断；能力以适用声明、初始化与探测为据。 |
| 已初始化的能力与活动连接 | 按现有初始化契约保存固定能力；Host 拥有每个活动连接实例，断开后结束其在途通信 | 保存能力的 supported、unsupported、unknown、failed 及依据。实际操作再检查活动连接、当前 Turn、输入和队列。旧实例迟到的消息不能结算新实例的操作。 |
| Sdable Session 与原生会话绑定 | Sdable Session 可跨进程延续。新建成功后记录相应原生身份；恢复时使用已保存的绑定和工作区 | 适配器可读取和回传不透明的原生会话标识。Host 校验绑定，分别报告能否继续交互、能否读取历史。 |
| Turn 与输入 | Sdable 建立 Turn，并在首次准入时为输入建立稳定身份。一次追加还要指出目标活动 Turn | 普通发送、同轮追加和历史回读沿用原输入归属。原生 message、item、Turn 与 Sdable 身份可以有不同粒度。配对需要适配器提供证据。 |
| 在途请求与位置 | RPC 请求 ID 结束于本次协议交换。原生屏障和事件配对状态结束于所属操作；聊天位置由 Sdable 在对应输出序列中建立 | 一个原生 ID 只有在适配器解释其含义后，才能作为归属或位置的依据。冷读依赖持久绑定、可信快照和原生回放。 |

“内容已发出”“Agent 接纳”“LLM 已将它用于生成”描述了三个可能不同的时刻。传输可观察发送；适配器只能报告其对端有依据的事实。Sdable 需要判定的是这条输入能否按现有契约结算、能否定位。接口无需让每个 Agent 凭空发出三个事件，也无需为这三个时刻新增三个持久状态。

## 3. 面向 Sdable 的接口形式

以下为按调用者分组的伪签名。它们描述端口的可观察效果，同步或异步实现均须维持所示作用域。已有类型承载得了的操作，优先在原 owner 上表达。

```text
准备与连接
  prepare(selection, environment) -> PreparationFacts
  connect(prepared, hostResources) -> Connection
  Connection.capabilities() -> CapabilityFacts
  Connection.open(New(workspace, draft?) | Restore(savedBinding)) -> Session
  Session.binding() -> SessionBinding
  Connection.close() -> CloseResult

模型发现（调用方无需先持有连接或正式 Session）
  Provider.listModels(discoveryContext) -> ModelCatalog
  Provider.modelParameters(discoveryContext, modelId) -> ModelParameters

会话操作
  Session.prompt(turn, acceptedInput, events) -> TurnResult
  Session.steer(targetTurn, claimedInput, settlement) -> DeliveryResult
  Session.cancel(targetTurn) -> CancelRequestResult
  Connection.readHistory(savedBinding, scope, cursor) -> HistoryReadResult

适配器调用 Host
  events.observe(scope, normalizedUpdate)
  events.requestPermission(scope, originalOptions) -> Decision
  settlement.record(claimedInput, targetTurn, position) -> RecordResult
```

- **准备和打开。** Host 提供工作区、受管资源和配置，适配器解释运行入口、认证、版本与原生配置。创建与恢复是显式意图。已有绑定恢复失败时保留绑定及诊断。连接能力是否支持历史正文读取由独立事实表达。
- **输入和输出。** `acceptedInput` 携带稳定身份、正文、有序附件和来源分离的 Sdable 补充上下文。适配器拥有成对的编码和回放解码。`observe` 传回归一化的正文、工具或其他已有更新；一次 prompt 的最终结果由 `TurnResult` 交给既有 Turn owner 结算。取消回执仅描述取消请求，终态仍沿原 Turn 收束。
- **查询和交互。** 历史查询带绑定、范围和游标，可独立于活动 Turn 使用，回应区分数据、能力缺失与读取失败。审批是需要在原请求上回复的双向交互。适配器保留原生选项及关联；Host 按已发布工具、权限、Session 和 Turn 决定可回答什么，答案回到原请求。相同原则适用于需要 Human 回答的输入。
- **资源。** Provider 只持有执行所需的资源引用。进程、预算、关闭、未完成的请求和诊断仍有唯一 Host owner。Provider 可实现其专有的正常关闭、隔离或清理证明。受管 Subagent 的创建、角色、父子关系和停止仍由 Sdable 管理。

### 查询的业务时机与原生数据的取得时机

公共端口表达调用方要查询的内容及其业务作用域。Provider 可以使用当前有效的目录、独立目录入口、已连接对端，或在原生会话建立后读取配置。连接初始化成功只能说明连接就绪。目录已取得、所选模型的参数已取得、本次发送的配置已确认，分别由对应操作提供依据。

`discoveryContext` 指定所选接入及有效配置，并标识此次使用属于一次性查询还是特定 Composer 草稿。调用方提供这些事实，适配器选择查询路径，Host 管理该作用域的资源。目录一次返回模型及完整档位时，可以直接满足后续参数查询。目录只返回模型标识时，按所选模型读取参数；尚待查询的档位不能被展示为该模型不支持。

| 同一个公共请求 | 允许的执行与资源归属 |
|---|---|
| 读取模型目录 | 可直接使用有效目录或已有连接上的声明。需要原生会话的接入可临时执行 `session/new`，取得目录后收束。两条路径都能在首条 Human 消息前返回结果。 |
| 为选定模型读取参数 | Settings 一次性查询结束后回收临时资源。Composer 提供草稿身份，允许需要原生会话的适配器复用该草稿的准备结果；切换 Agent、放弃草稿或退出时由 Host 收束。 |
| 把选择用于正式发送 | 首发接纳后，Host 可将同一草稿已准备的原生会话交给正式对话。发送前按正式会话确认模型及参数，选择失效时保留原输入和诊断。 |

Cursor 是后一种时序的现有例子。Sdable 目前先开目录会话，优先调用 `cursor/list_available_models`，也能从开会话返回的模型配置读取列表。选中模型后，适配器在原生会话内确认或切换模型，再按实际配置取档位。公共调用方无须知道这两次读取使用的 RPC。[目录实现](../../apps/desktop/host/src/agent_runtime/acp_catalog.rs) · [预会话发现及草稿交接契约](../../openspec/specs/agent-collaboration/connection-preparation/spec.md)

### 同轮投递怎样跨界

`settlement` 是这一次认领的、由 Host 提供的结算入口。它解决两件事必须按顺序发生的问题：Host 记录聊天位置，有些 Provider 随后才能放行原生输出。其作用域止于原队列项和目标 Turn；这是接口协作形式，不要求每家提供原生 commit RPC。

| 适配器取得的结果 | 跨界行为与业务结果 |
|---|---|
| 同轮消费成立，并取得可用切点 | 适配器把先前输出按序交付，再调用 `record`。位置可以是已投影的输出前缀，例如 Part 的已发布部分。Host 核对认领、目标 Turn 与位置，按现有持久结算和有序发布路径处理。适配器得到记录结果后完成本家的收尾。`DeliveryResult` 引用本次记录结果，调用方只结算一次。 |
| 明确没有运行中的目标 Turn，且该输入未消费 | 返回已有的未消费原因。普通 Composer 输入由 Host 按原身份和 FIFO 决定后续派发；停止、精确接续或其他来源沿用既有规则。 |
| 确定整条输入无法按要求交付，且尚未交付 | 返回内容限制及诊断，Host 依现有规则处理原项。部分内容可能已经进入 Agent 时，保留实际可知的投递范围与不确定结果。 |
| 请求可能已被接纳，消费或位置仍不确定 | 在操作仍有效时可继续等待属于原请求的事实。断连、目标 Turn 已结束等导致无法判定时，按既有 Uncertain 与恢复契约处理，保留身份和诊断。 |
| Host 已记账，后续原生释放失败 | 保留已记账事实，另报收尾失败。如果持久结算本身失败，保留主错误，适配器的收尾错误作为次生诊断。重开后以已提交的事实决定恢复，避免重复投递。 |

对受管 Codex/Claude，当前 sidecar 产生的 `boundaryId` 是待释放屏障的身份。两家分别拥有自己的等待和释放实现。OpenCode 的 `messageId` 切换可作为后续能力方案要验证的位置依据；今天的框架设计只要求适配器交付可用位置及其归属。Cursor 可以继续使用队列。三者都能检验这个接口，无须把任何一家尚未成立的能力登记为支持。

## 4. 面向原生 Agent 的接口形式

```text
适配器使用 ACP
  initialize(clientCapabilities) -> NegotiatedProtocol
  request(standardMethod, params, waitPolicy) -> Response
  requestExtension(method, payload, waitPolicy) -> WireResponse
  inbound() -> Notification | PeerRequest | Disconnected
  reply(peerRequest, resultOrError)
```

这些签名描述同一连接已有的通信方向。标准请求可提供类型化的便捷入口，扩展 payload 只在适配器与 ACP 交界处可见。对端通知及请求按照连接和原生会话路由至对应适配器，原始 RPC 关联沿同一连接返回。受管连接器内部如果还需要访问原生 Hook、SDK 或历史文件，该访问及版本适配也归该家所有。公共传输不会因此获得解释某种原生文件、处理某个私有方法或释放某个厂商屏障的职责。

## 5. 用实际场景检查设计

| 场景 | 用来检验的边界 |
|---|---|
| 普通输入发送后收到部分正文，随后连接断开 | 双向路径确实可用；已发布正文、连接错误和原 Turn 可关联；原输入保持同一身份。适合作为第一阶段的最小真实路径。 |
| 首发前，同一模型菜单分别接入能直接给出目录的 Provider、需要原生会话的 Provider | 两者沿同一发现端口取得列表及所选模型参数。一次性查询资源能回收，草稿准备资源能交接；仅打开菜单不会创建正式 Sdable Session 或 Turn。 |
| Steering 认领后原 Turn 结束，迟到回执抵达时已有新 Turn | 三个身份仍可区分：输入、目标 Turn 和原连接。迟到事实只回到原认领，且能区分明确未消费和消费未知。 |
| 同一段文字提交两次；实时位置已知，冷回放只读到其中一条的原生身份 | 适配器解释历史证据，Host 验证绑定；重复文本保留独立身份，位置缺口可表达。 |
| 对端请求工具审批，另一个 Session 同时使用同名工具 | 适配器归一化选项与事件对应关系，Host 校验归属和权限，回复只回到原 ACP 请求。 |
| 只替换一家连接器的私有回执或 Hook 时机 | 受影响的改动应落在该家适配、sidecar 和相邻验证；其余 Provider、业务调用方与标准 ACP 传输能沿用原接口。 |

## 6. 后续两个方案如何引用

**第一阶段引用第 1–4 节。** 所要证明的结果是依赖方向成立，且一条现有真实路径能双向穿过边界、能失败并由原 owner 恢复。复用现有 Session、队列和能力矩阵。以第 5 节的其余案例桌面推演接口能否容纳既有语义，各项能力的生产实现归第二阶段。

**第二阶段按能力引用上述接口。** 每项给出原生证据、负责的 Provider、实时与回放映射、明确未消费与未知的处理、原公共实现的移除范围。覆盖准备认证、模型配置、普通输入、Steering、输出和终态、工具与审批、续聊和历史，以及预热与回收。某家的能力要新增、改变可见结算或采纳新的位置推断时，另按行为差量评审。

**评审依据。** 当前行为对照 [Provider 协议](../../openspec/specs/agent-collaboration/provider-protocol/spec.md)、[Turn 准入](../../openspec/specs/agent-collaboration/turn-admission/spec.md)、[历史绑定与恢复](../../openspec/specs/agent-collaboration/session-history/spec.md)、[资源生命周期](../../openspec/specs/agent-collaboration/provider-runtime/spec.md) 与[委派关系](../../openspec/specs/agent-collaboration/delegated-sessions/spec.md)。待议行为分别对照[受管原生边界](../../openspec/changes/deliver-steering-at-native-boundaries/proposal.md)、[当轮输入与反馈](../../openspec/changes/restore-shared-turn-feedback/proposal.md)、[初始化能力](../../openspec/changes/freeze-agent-initialized-capabilities/proposal.md) 与[历史读取](../../openspec/changes/unify-agent-history-read-contract/proposal.md)。

**实现参照。** [现有适配器入口](../../apps/desktop/host/src/agent_runtime/providers/mod.rs)、[能力矩阵](../../apps/desktop/host/src/agent_runtime/connection_capabilities.rs)、[Core 队列结算](../../crates/sdable-core/src/session/message_steering.rs)、[Host 投递与结算次序](../../apps/desktop/host/src/commands/session/session_message_steering.rs)、[受管 sidecar](../../apps/desktop/sidecars/acp/sdable-acp-bridge.ts) 和[回放身份校验](../../apps/desktop/host/src/agent_runtime/input_replay.rs)。
