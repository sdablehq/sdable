## 三个责任区的依据

| 责任区 | 这一方独有的信息 | 由此承担的决定 |
|---|---|---|
| Sdable 会话与执行 | Core 持有输入、队列、目标 Turn、权限、父子关系与已提交的结果。Host 知道当前活动连接、草稿占用、交接记录与已发布输出。 | Core 决定准入和持久结算。Host 按原认领有序发布，按当前持有关系释放资源。Composer 表达草稿动作，Settings 保存意图。 |
| 各 Provider 适配器 | 原生消息、Hook、配置和错误的含义由该家的运行时与版本定义。 | 适配器决定原生操作时序，将结果关联到 Sdable 交给它的操作，报告证据和限制。本家的受管 sidecar 与 Host 内适配代码共同承担这项职责。 |
| 公共 ACP | 协议规定本连接上的标准操作、请求和响应的关联，以及通知的传递方式。 | 传输负责协商、编解码、关联和断连传播。私有载荷送回所属适配器解释。 |

运行时由 Host 调用所选适配器，再由适配器使用 ACP。端口由消费结果的 Sdable 定义，适配器依赖该端口与 ACP。原生 Agent 拥有自身会话和生成过程。

## 身份与生命周期

| 概念 | 建立、交接和失效 |
|---|---|
| 草稿与发现作用域 | 工作区草稿以 composerIdentity 标识选择。Host 以草稿身份或单次查询持有资源及输入代次；模型目录按接入、认证、有效连接配置划定。退回旧页面或迟到结果不能转移占用。 |
| 连接与原生绑定 | Host 拥有活动连接实例，适配器交付不透明的原生 Session 绑定。恢复沿用工作区和持久绑定。借用资源只释放本次占用，连接关闭由持有方幂等执行。 |
| Session、Turn、输入 | Session 是业务对话。Core 准入产生 Turn 和稳定输入身份，快照固定模型、权限、角色与工具范围。连续同文输入分别认领；新轮次不得借用旧认领。end_turn 结算当前执行。外部源触发后续 Turn 的准入属于后续独立能力。 |
| 位置与回执 | Sdable 的位置可指已发布 Part 的前缀。原生消息 ID、RPC ID、屏障 ID 各归原操作。适配器解释本家依据并返回位置或限制；Host 校验后记录，原生屏障的放行留在适配器。 |
| 能力与可用性 | 固定的初始化清单、当前活动连接、当前操作资格分别引用既有事实。未知、未支持和失败保留区别；运行中等待审批、目标 Turn 结束等变化由本次操作处理。 |

## 证据怎样成为业务结果

同一条 Steering 的三个观察可能先后到达：请求写出、运行时接纳、该输入在目标 Turn 的可定位消费。适配器按本家契约解释观察，Host 掌握原认领和已发布前缀，因此正式锚点由 Host 按两方事实共同结算。表中端口给出了其他操作的同类交接。

| 调用 | 输入、返回与终点 |
|---|---|
| 页面 → Host → 适配器：listModels / modelParameters | listModels(scope) 返回目录；modelParameters(scope, modelId) 返回目标模型参数。Host 关联代次，管理草稿复用与单次查询释放。 |
| Host → 适配器：open / prompt / cancel | 新建传工作区、草稿绑定与执行上下文；恢复传持久原绑定。每次发送传已准入输入与当前 Turn 快照。必要配置失败则保留原输入；取消通知写出后继续等待原执行终态。 |
| 适配器 → Host：observe / requestPermission / requestForm / requestUrl | 传连接、原请求、Session 和 Turn；Host 按权限和原始选项或表单回应；临时请求随原执行失效，持久治理问题沿原身份待答。 |
| Host ↔ 适配器：steer / record | Host 认领输入并指定目标 Turn；适配器按原生证据报告消费与位置，先交付先前输出。Host 核对认领并记录一次，适配器据记录结果完成原生收尾。消费未知保留输入与诊断；确认未消费按既有来源规则恢复。聊天位置属于 Sdable 输出序列，原生屏障 ID 属于该家。 |
| Host → 适配器：readHistory / release | 传原绑定和读取范围，分别报告回放、分页、仅续聊、范围受限或失败；缺位置时保留原结算与位置诊断。Host 按持有或借用关系释放资源；断连或收尾失败保留原身份和主诊断。 |

## 规范归属与迁移

provider-protocol 管协议与归一化，connection-preparation 管发现，turn-admission 管准入与队列。session-history 管读取，session-interactions 管原请求，provider-runtime 管唯一连接 owner，delegated-sessions 管受管父子会话。Provider Spec 承载厂商保证及其适用制品；目录和 sidecar 部署属于实现设计。

公共条款回答哪一个 owner 必须交付什么结果。逐项检查 Requirement、Scenario、接口参数和错误值，包括没有厂商名但只由一家定义的字段。共用三个连接器的私有惯例也分别归三家。直接使用标准协议字段可共享编解码；Sdable 签发的 MCP 归属由 Host 验证。实现簇按本家真实时序重组，跨语言同属一家。
本差量将模型与档位、来源检测、权限模式、TurnSurface、输入编码、重试、历史与交互归属对应到公共及四家能力文件。基线的场景若整条属于一家，随原生保证迁移；混合场景同时保留公共结果和该家验证。无需变更的现行领域契约如父子关系、工具治理以及持久结算沿用 Current。

## 用新接入检验归属

候选 Spec 固定后，以 Antigravity 的不同实现反查条款。若同一 Sdable 结果能用另一原生方式兑现，而公共条款强制旧方法，将旧方法迁回其 owner。若遇到真实的新产品语义，记录触发条件与未来决策；本期验收检查既有专用逻辑有无残留。新能力可在未来接入时修订 common。

## 对照实现

T3 的 Antigravity 接入按该家的回复结束线索、待处理追加与后续事件关联边界。Sdable 由适配器解释这些线索，Host 以目标 Turn、认领及位置决定发布。协议若提供足够精确的回执，按该回执的实际范围取证。[T3 实现](https://github.com/pingdotgg/t3code/blob/main/apps/server/src/provider/acp/AntigravityProtocol.ts#L1238)

Zed 将只读配置、设置后的有效配置、显式关闭能力和界面释放策略分别表达。Sdable 将配置事实从适配器返回给页面与 Host，将关闭决定交给当前资源 owner。这些区别约束可观察行为，允许沿用现有类型表达。[Zed 配置接口](https://github.com/zed-industries/zed/blob/main/crates/acp_thread/src/connection.rs#L417) · [Zed 生命周期接口](https://github.com/zed-industries/zed/blob/main/crates/acp_thread/src/connection.rs#L147)