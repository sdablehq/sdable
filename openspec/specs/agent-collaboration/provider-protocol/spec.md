# agent-collaboration/provider-protocol Specification

## Purpose

规定受支持的 Provider 协议和能力如何协商、按实际身份映射并保留诊断。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Agent 任务准入按能力而不是厂商身份

系统 SHALL 只依据 Agent 的可用性、会话能力与 Provider 已声明的执行能力决定某项任务是否可对该 Agent 开放。系统 SHALL NOT 以适配器标识、厂商名或运行时名称作为任务准入的放行或拒绝依据。任何因能力不足而被拒绝的入口 SHALL 说明缺失的能力，而不是缺失的厂商。

#### Scenario: 只连接一个非内置优先的 Agent

- **WHEN** 当前环境只连接了一个 conversational Agent，且该 Agent 不是任何内置流程默认使用的适配器
- **THEN** 系统 SHALL 允许 Human 为该 Agent 创建需要会话的流程会话，包括 Draft 阶段的 Change 会话
- **AND** SHALL NOT 以适配器标识为由拒绝该会话

#### Scenario: 能力不足时的拒绝说明能力

- **WHEN** 某个 Agent 未被判定具备完成目标流程所需的能力
- **THEN** 拒绝 SHALL 指明缺失的能力
- **AND** SHALL NOT 把拒绝表达为"需要某个特定厂商的适配器"

### Requirement: Provider 声明的执行能力投影到界面

Provider 能力 SHALL 从实际来源投影为 Session 执行资格。未声明或未检查时不得从内置身份、其他 Agent 或历史推断权限。

#### Scenario: 界面决定编辑被中断的消息

- **WHEN** 界面判断当前会话是否提供编辑被中断消息的入口
- **THEN** 系统 SHALL 公开是否支持编辑中断消息的能力事实，按实际能力准入。

#### Scenario: 能力未声明

- **WHEN** 某个 Agent 的 catalog 投影未声明某项执行能力，或该 Agent 尚未被检查
- **THEN** 系统 SHALL 缺失能力不借其他 Agent 或默认厂商补足。

#### Scenario: Human 自定义的 Agent 声明能力

- **WHEN** Human 添加的自定义 Agent 在其 Provider 档案中被声明具备某项执行能力
- **THEN** 系统 SHALL 自定义 Agent 通过同一声明与投影，无内置身份捷径。

### Requirement: Provider permission mapping is negotiated before prompting

Core 定义权限意图。适配器 SHALL 在新建和恢复的 Session 派发前应用并核实本家可表达的意图，返回确认结果或失败。阶段和消息来源不能替代权限选择。

#### Scenario: Configure a supported Provider mode

- **WHEN** Human submits a supported intent
- **THEN** 系统 SHALL 在新建或恢复的 Session 中确认 Provider 实际接受所需模式，保留配置确认。

#### Scenario: Provider omits rejects or downgrades a mode

- **WHEN** a mode is absent, rejected, or acknowledged with a different config value
- **THEN** Host SHALL fail before prompt
- **AND** Human MAY explicitly retry a supported intent without changing the earlier Turn

### Requirement: 未声明的速度请求明确失败

Host SHALL 拒绝模型未声明的显式速度请求，包括模型没有任何速度能力的情况；SHALL NOT 静默移除速度后继续执行。该规则 SHALL 适用于所有 Agent，保留既有模型和推理强度解析规则。

#### Scenario: 模型没有速度能力

- **WHEN** 请求显式携带 fast 或其他速度，而所选模型的已验证 catalog 未声明该能力
- **THEN** Host SHALL 返回不支持该速度的错误，不以标准速度继续执行

### Requirement: 工具语义和范围桥接保留客户端原生审批

Sdable SHALL 沿现有 MCP/ACP 接入向 Agent 客户端提供工具效果、实际目标与授权依据，并保留这些信息的来源和限制。桥接及受维护适配器 SHALL 不丢弃已接收且目标接口支持的信息。只能通过当前 Provider 实际支持并经过验证的通道传递专用上下文；普通文本、MCP annotations 或未经验证的元数据 SHALL NOT 被宣称为可信授权通道。各客户端 SHALL 继续拥有其原生审批决定；本能力 SHALL NOT 改写审批政策、关闭审批、扩大既有自动允许例外或伪造 Human 原生决定。

本能力的验证结果 SHALL 分别报告 Host 已生成、MCP 已提供、Provider 已接收、审批已作决定及操作实际执行的范围，并关联实际客户端、连接器版本、权限模式和调用身份。Host 发出信息、Agent 复述信息、fixture 通过或一次工具成功 SHALL NOT 单独证明原生审批器收到并使用了授权依据。无法观察的环节 SHALL 标明未证明。

#### Scenario: 合法范围调用通过真实客户端完成

- **WHEN** 真实 Agent 客户端接收当前工具与范围信息，并对有明确授权且符合领域准入的调用作出原生允许决定或按其既有政策允许执行
- **THEN** 调用 SHALL 在实际绑定目标完成，真实业务回读 SHALL 与原调用结果一致
- **AND** 验证 SHALL 区分逐次原生审批与原生政策直接允许，保留信息接收与实际使用的可核对证据，不虚构一次审批

#### Scenario: 越界调用保持拒绝且归因准确

- **WHEN** 真实 Agent 请求越出其授权或当前领域绑定范围的操作
- **THEN** 所属原生审批或 Host/Core 准入边界 SHALL 拒绝该操作，目标 SHALL 不发生越界写入
- **AND** 验证 SHALL 标明实际拒绝边界；Host 拒绝 SHALL NOT 被用作 Provider 审批已经生效的证据

#### Scenario: Provider 不消费某项上下文

- **WHEN** 当前 Provider 或连接器不支持相应上下文通道，或无法证明审批环节已消费相关信息
- **THEN** 结果 SHALL 明确不支持、信息丢失的位置或接收与使用尚未证明，SHALL NOT 宣称该客户端的本项桥接验收完成
- **AND** SHALL NOT 通过伪造 annotations、注入批准标记、修改 reviewer 政策或切换通道促使原拒绝动作执行

#### Scenario: 信息完整后仍需原生确认

- **WHEN** 客户端已收到信息但仍拒绝调用，或明确发出有效原生权限请求
- **THEN** 系统 SHALL 保留实际原因；仅真实原生请求 SHALL 沿既有入口由 Human 回应
- **AND** 普通拒绝 SHALL NOT 被转换为虚构权限请求；没有已验证原生继续能力时 SHALL 保持不可继续

### Requirement: Agent 连接通过原生权限访问真实 Git 资源

连接 SHALL 消费 execution-workspace 已解析的 worktree、private gitdir、common-dir 等必要实际资源，按原角色和 Provider 原生权限运行。只有资源身份变化或实际失败才走所属恢复。

#### Scenario: 新建恢复与冷历史

- **WHEN** Git Workspace 以原 requestApproval、approveForMe 或 fullAccess 新建、恢复或读取冷历史
- **THEN** Host SHALL 使用真实 Git 资源与原生权限映射，保留原逻辑 Session 与 Provider Session
- **AND** SHALL 不依赖 Git 专属厂商或权限档门禁、旧 launch fields 或旧 Prompt 重放

#### Scenario: Reviewer 与子 Agent 保留原角色

- **WHEN** 受控 Evidence Reviewer 启动或子 Agent 继承源 Turn 的 Workspace/权限
- **THEN** Host SHALL 沿原连接和角色合约提供真实 Git 资源，不为 Git 准入改写为 fullAccess
- **AND** 启动成功 SHALL 不被宣称为材料只读、Ready 或 Accept 证明

#### Scenario: 共享引用与 packed refs 写权限

- **WHEN** linked worktree 的原生命令需要写 common-dir 的引用、packed-refs 或 packed-refs.lock
- **THEN** Provider SHALL 按原权限机制处理完整实际范围，批准后可执行，拒绝或取消保留原含义
- **AND** Host SHALL 不因旧 private/objects/sdable refs 子集遗漏而制造假支持，也不自动提升权限

#### Scenario: 原连接基础更新

- **WHEN** 仍持有已退出 Git 隔离基础的原连接需要再次使用
- **THEN** 原 owner SHALL 收束不兼容基础并沿原 Session/providerSession 建立适用连接，失败保留原身份与诊断
- **AND** SHALL 不重放旧 Prompt、不自行切 Provider、不把未确认关闭当作已释放

#### Scenario: 热会话复用已解析资源

- **WHEN** Session 的工作区身份、权限范围与连接基础未被所属 owner 更新或失效
- **THEN** 后续普通输入 SHALL 复用已解析的必要 Git 资源，不重复执行 Git 身份发现
- **AND** 用户在外部静默替换内部路径的即时发现不属于热发送保证；实际资源访问失败 SHALL 保留诊断，不猜测新路径、扩大权限或重放输入

### Requirement: 版本专属命令失败保留真实诊断

Agent 适配器 SHALL 在版本探查和版本专属模型命令失败的生产边界保留阶段、退出状态、可取得的脱敏 stdout／stderr 和期限信息，并沿既有结构化错误保持同一来源身份。帮助标题或输出首行 SHALL NOT 替代实际失败原因；可用输出因既有大小或敏感边界受限时 SHALL 明确其限制。

#### Scenario: 帮助文本先于真实错误

- **WHEN** 命令非零退出且先输出 DESCRIPTION 等帮助标题，后输出未知参数等真实错误
- **THEN** 系统 SHALL 在诊断中保留真实阶段、退出状态、可用的脱敏输出与期限，不用帮助文本覆盖真实失败。

### Requirement: Agent 内部重试由所属 Provider 解释

系统 SHALL 通过原执行绑定接收 Agent 内部重试与终止失败事实，由所属 Provider 按实际支持的原生契约解释，再提供给公共会话投影。重试执行、退避与原生恢复 SHALL 继续归 Agent 所有；Host SHALL NOT 为观测而重发 Prompt、切换模型或建立第二连接协议。未获证实的连接保留未知。支持范围 SHALL 区分实际协议、运行版本与验证覆盖。

#### Scenario: 不同 Agent 提供同一类重试事实

- **WHEN** 适用连接明确报告当前轮次内部重试
- **THEN** 所属 Provider SHALL 将其映射为同一公共观测语义，保留源原因及可取得的进度
- **AND** 公共层 SHALL 不解释各家私有字段或控制原生重试策略

#### Scenario: 未提供重试观测

- **WHEN** 当前 Agent 或运行版本没有明确且适用的重试观测契约
- **THEN** 系统 SHALL 没有可验证原生重试观测时，保持该能力未知或无支持，不从静默或普通输出猜测重试或计时。

#### Scenario: 最终响应携带失败事实

- **WHEN** 已支持的 Provider 在最终响应元数据中明确报告当前轮次失败，即使协议停止原因为普通结束
- **THEN** 所属 Provider SHALL 将该明确失败传递给既有结算 owner，保留同一来源诊断
- **AND** 系统 SHALL 不仅凭普通结束字段将其当作成功，也不将有明确终态的失败改写为未知结果

### Requirement: Provider 能力矩阵显式化且方言解析归属 Provider

已初始化的协议连接 SHALL 提供可查询的 supported、unsupported(reason)、unknown 与 failed 能力事实。适配器解释 Provider 方言，公共 Session 和工具消费归一化结果。适用性不得仅由品牌推得。私有回执的适用范围和含义 SHALL 由所属适配器依据该连接的契约解释。不同连接器使用相同字段时，各家分别提供本次操作成立的依据。原生等待、放行与收尾归拥有该操作的适配器；公共结算只依赖原输入的归属、投递结果与可回放位置。

#### Scenario: 初始化后能力矩阵可查询

- **WHEN** 一个 Provider 连接完成 ACP 初始化和能力协商
- **THEN** 系统 SHALL 提供协商与当前适用契约的矩阵并区分四种状态；支持状态与本 Turn 当下可用性分别记录。

#### Scenario: 单 Provider 能力不要求其他 Provider 补齐

- **WHEN** 某一能力仅由单个 Provider 适配器实现且其他 Provider 已证实不支持
- **THEN** 该单 Provider 实现 SHALL 被视为有效能力，其他 Provider SHALL 保留 `unsupported(reason)` 或 `unknown`
- **AND** 其他已成立能力 SHALL 继续可用，SHALL NOT 要求不支持的 Provider 伪造实现或返回占位数据

#### Scenario: 不支持或未知不伪造事实

- **WHEN** 聊天用时、完成时刻、消息阶段、elicitation、MCP 身份或其他可选事实对应的能力为 `unsupported` 或 `unknown`
- **THEN** 系统 SHALL 缺失能力不产生估算的原生事实；消费方保留缺失或未知。

#### Scenario: Provider 方言只在适配器解释

- **WHEN** Provider 发送私有原生事实、MCP 调用/授权标记、工具命名、elicitation 或空闲关闭信号
- **THEN** 只有所属 Provider 适配器 SHALL 解释该方言并映射为公共契约
- **AND** 中央逻辑 SHALL 消费归一化事实；新增或移除 Provider 时 SHALL NOT 需要修改中央 Provider 名称分支

#### Scenario: 未知不被当作不支持

- **WHEN** 某能力尚无实际声明、实现或探测证据
- **THEN** 系统 SHALL 明确不支持和未能确认分别返回，未知不是永久禁用或授权依据。

#### Scenario: 安装声明与目标声明不一致

- **WHEN** 当前安装的连接器声明缺少 Host 已实现的某项能力，而仓库目标连接器声明包含该能力
- **THEN** 系统 SHALL 将差异记录为连接器交付/升级事实，并保留当前连接的真实能力状态
- **AND** SHALL NOT 因 Provider 名称、历史成功或目标声明而宣称该能力已支持，也 SHALL NOT 将其解释为 Provider 永久不支持

#### Scenario: 两家连接器返回同形的私有回执

- **WHEN** 两家连接器使用同名私有字段，只有其中一家对本次操作协商了该字段的消费确认语义
- **THEN** 只有该家的适配器 SHALL 在核对原操作归属后据此报告已消费；另一家的同形字段不能据此结算输入
- **AND** Host SHALL 按各自适配器报告的事实处理原输入，消费未知时保留原身份与诊断

### Requirement: ACP 图片输入按实际连接与模型限制准入

系统 SHALL 根据当前 ACP 连接实际协商的图片支持和当前模型明确声明的输入限制决定图片输入资格。目录缺省 SHALL 保留为未知。

#### Scenario: 连接支持且模型没有明确排除图片

- **WHEN** 当前 ACP 连接明确声明支持图片且模型支持图片或输入模态未知
- **THEN** Composer SHALL 提供图片选择和图片粘贴，Host SHALL 经现有图片内容块路径提交图片。

#### Scenario: 图片输入没有资格

- **WHEN** 当前 ACP 连接未明确声明支持图片，或当前模型明确排除图片
- **THEN** Composer SHALL 关闭图片入口，Host SHALL 拒绝图片请求并提供具体原因。

#### Scenario: 连接或模型改变

- **WHEN** 连接重建或选中模型改变
- **THEN** 系统 SHALL 使用当前能力重新计算资格，SHALL NOT 沿用旧连接或旧模型的放行结果。

### Requirement: 模型目录与所选参数按有效来源分别返回

系统 SHALL 让每个 Agent Provider 使用当前认证身份、运行时版本和连接配置边界内最全面的官方读取接口，并将明确声明的模型、推理强度与速度分别映射到统一 catalog。任一维度未被结构化声明时，Host SHALL 保持上游模型标识原样且不推断该维度；该维度缺失 SHALL NOT 清除同一模型已明确声明的其他能力。Provider 返回的扁平 preset 或模型 slug MAY 作为不可分解的模型标识进入选择框，但 SHALL NOT 仅按名称后缀拆分为模型能力。

#### Scenario: catalog 没有声明附加能力

- **WHEN** Agent 的最全面官方读取接口只返回模型标识
- **THEN** 系统 SHALL 只有模型 ID 时仍可选择，未声明维度保持缺失。

#### Scenario: 首次读取目录

- **WHEN** 调用方尚无选定模型
- **THEN** 系统 SHALL 按作用域返回当前接入实际可见的模型；按模型查询参数时才要求目标模型身份。

### Requirement: 正式派发前确认本轮工具范围与原生策略

Host SHALL 将当前 Turn 的角色、已发布工具与授权范围交给所属适配器，并以实际确认决定是否派发；拒绝、缺失或降级保留原输入。

#### Scenario: Provider cannot express the projection

- **WHEN** the selected Provider does not advertise or confirm the required tool-policy projection
- **THEN** Host SHALL fail before prompt with a structured diagnostic
- **AND** Human MAY retry later without silently switching Provider or widening permissions

#### Scenario: History replay does not approve

- **WHEN** Host replays historical tool or permission content
- **THEN** the projection SHALL NOT register a live approval or execute the historical call

### Requirement: 按签发身份验证对话 Part 的 MCP 调用归属

系统 SHALL 把“一次 Sdable MCP 调用属于哪个对话 Part”作为 Provider 可声明的连接能力处理。Host SHALL 在 ACP 初始化中声明支持该归属事实。Provider 连接器 SHALL 仅在实际观察到该次 Sdable MCP 调用的终态结果时，将签发的调用身份附加到对应 ACP tool call 的 `_meta`。

Host SHALL 接收任何 Provider 提供的该事实，并 SHALL 以 Core Turn、ACP tool call Part 归属及持久交互或方案身份验证它。系统 SHALL NOT 以适配器标识、厂商名或运行时名称决定是否接收，也 SHALL NOT 依据 Turn、工具名、调用顺序、时间或文本相似度推断归属。

缺失、格式无效、跨 Session 或跨 Turn、Part 不属于对应助手消息，或找不到同一 Turn 内持久交互／方案的归属 SHALL 保持位置未知。上述情况 SHALL NOT 生成替代锚点、补写位置或部分写入归属。

#### Scenario: 适配器提供可验证归属

- **WHEN** 一个 conversational Provider 在其 ACP tool call 上提供与同一 Turn 内持久交互或方案匹配的调用身份
- **THEN** Host SHALL 验证该 Part 属于同一助手消息且为 tool call，并建立可读取的锚点
- **AND** SHALL NOT 按厂商身份 而忽略该事实

#### Scenario: Provider 未提供归属

- **WHEN** Provider 没有提供调用归属，或声明支持但未在实际 tool call 上携带
- **THEN** 对应交互或方案的位置 SHALL 保持未确认
- **AND** Host SHALL NOT 在 Turn 结束、消息末尾或聊天底部生成推断位置

#### Scenario: 归属与持久事实不符

- **WHEN** 调用身份不属于该 Core Turn 内的持久交互或方案，Part 不属于该助手消息，或同一身份已绑定到不同 Part
- **THEN** Host SHALL 拒绝该归属并保留原状态与诊断
- **AND** SHALL NOT 部分写入、覆盖既有锚点或把拒绝表达为成功

#### Scenario: 历史回放复现同一归属

- **WHEN** Provider 在历史读取中重新发出同一 tool call 并携带同一调用身份
- **THEN** 重载后 SHALL 复现相同锚点且只呈现一次
- **AND** 历史未携带该事实时 SHALL 保持位置未确认，SHALL NOT 按消息顺序或工具名补造

#### Scenario: 归属事实与 Provider 原生历史／Turn 事实分离

- **WHEN** Provider 提供了调用归属，但没有提供用于历史回放或 Turn 时间归属的原生事实
- **THEN** Host SHALL 只使用该调用归属建立锚点
- **AND** SHALL NOT 因缺少原生历史／Turn 事实而关闭该 Provider 的锚点，也 SHALL NOT 把该归属用于历史回放或 Turn 时间归属

### Requirement: ACP 接入按本连接协商结果启用能力

Host SHALL 在已实现的 ACP 版本和实际初始化契约内接受声明。声明与运行可用性各按其来源解释。

#### Scenario: 协商出可用版本

- **WHEN** 客户端与外部 Agent 完成初始化
- **THEN** 系统 SHALL 记录实际协商版本与声明来源，仅启用适用能力。

#### Scenario: 协商失败或没有共同版本

- **WHEN** 初始化失败或双方没有共同版本
- **THEN** 系统 SHALL 失败关闭并保留诊断，不静默降级到未协商的私有路径

#### Scenario: 尚未稳定的协议版本

- **WHEN** 一个仍处于草案状态的协议版本可用
- **THEN** 系统 SHALL 通过显式开关启用，并保持既有稳定版本为默认

#### Scenario: 版本变化但能力契约仍成立

- **WHEN** Host 或客户端版本变化后完成新的 ACP 初始化，实际安装材料有效且对端仍满足适用的 Steering 能力与安全空闲契约
- **THEN** 在已适用的支持范围内，Host SHALL 按协商和安全契约处理 Steering，不因缺少精确版本实测而禁用。实际操作依据当前 Turn 和队列；实际版本与已有验证覆盖分开保留。

#### Scenario: 支持记录不能代替协商

- **WHEN** 目录或历史证据记录了 Steering，但当前连接未声明能力或不满足适用契约
- **THEN** 系统 SHALL 不能以目录或历史成功替代协商；无安全契约时普通消息可排队，不发送 Steering。

#### Scenario: 连接重建使用新的能力结果

- **WHEN** ACP 连接退出、重连，或连接器替换后端进程
- **THEN** 同一次 Host 运行中，同一 adapter 的首次成功初始化清单在同一已提交制品有效期间 SHALL 保持固定；普通重连仍须按当前连接判断活性、协议和操作安全。Host 重启或该 adapter 显式升级并提交不同制品后，首次成功初始化 SHALL 为当前材料重新建立清单。磁盘外部变动不打断既有 Turn，连接替换不重放未确认输入。

#### Scenario: 升级后新能力生效或旧能力撤回

- **WHEN** Host 使用新提交制品建立首个成功的 ACP 连接
- **THEN** 设置页、历史读取、Steering 和原生上下文派发等现有消费者 SHALL 采用新制品实际协商出的适用能力。新增能力可以使用，撤回能力按所属操作契约处理。旧握手晚到 SHALL NOT 覆盖该结果。

#### Scenario: 新连接未能完成握手

- **WHEN** 新制品已提交且首个握手失败
- **THEN** Host SHALL 保留新安装、具体错误和显式重试入口。旧清单及候选记录不能授予能力；成功重试后 SHALL 由新握手建立清单。

#### Scenario: 同一 Host 内升级后恢复原输入

- **WHEN** 原会话因缺少原生上下文通道在派发前保留输入，升级后新握手确认所需通道，Human 显式重试
- **THEN** Host SHALL 在原会话和已接纳输入身份下按现有规则派发一次，由实际 Turn 结算。会话恢复或协商失败 SHALL 保留原事实；已派发且结果未知的输入 SHALL 按既有核对流程处理，禁止因升级自动重发。

#### Scenario: 提交后主动验证与业务准备并发

- **WHEN** 已在运行的 Host 刚提交新制品，同时收到连接或业务准备请求
- **THEN** Host SHALL 立即启动并共享一次针对当前安装的初始化。安装状态、认证状态、协商结果及连接活性分别按真实事实投影。自动验证 SHALL NOT 创建业务 Turn、重发输入或宣称已有会话已经迁移。

### Requirement: 本地 Agent 按执行绑定选择正式接入路径

Host SHALL 按注册的 Provider 实例及接入路径（ACP 或官方 SDK）建立运行绑定，持有运行资源。每次发送、追加、交互回应、取消与恢复 SHALL 核对原会话、原执行及适用能力。Provider 解释本家操作、位置证据和诊断。ACP 路径复用标准编解码与协商，SDK 路径在所属适配器内使用官方客户端及原生执行句柄。

#### Scenario: Provider 支持 Session resume

- **WHEN** 已连接 Agent 在 ACP 初始化时声明 `session/resume` 且持久化 Provider Session 的 Workspace 身份仍匹配
- **THEN** 系统 SHALL 同工作区原绑定声明 resume 且适用时可显式恢复同一 Provider Session；分别报告续聊与历史可回放。

#### Scenario: Provider 不支持 Session resume

- **WHEN** 已连接 Agent 同时缺少 `session/load` 与 `session/resume`，或既有 Provider Session 无法安全恢复
- **THEN** 系统 SHALL 无 load/resume 或无法安全恢复时保留原身份与原因，不新建替代会话、不从本地正文补造、不在重启后续派。

#### Scenario: Provider 请求 Permission

- **WHEN** ACP Provider 在 Turn 中请求文件系统、命令或 Tool Permission
- **THEN** 系统 SHALL 只沿原请求的真实操作、选项和范围回应，验证 Session/Turn/角色与选项；原生批准不改变领域权限，不单凭路径在项目外拒绝正常原生请求。

#### Scenario: Provider 能力不完整

- **WHEN** 一个已发现 Provider 无法证明文本流、结构化 Tool 生命周期、Stop、错误分类、持久化往返和 Session continuation 的完整合约
- **THEN** 系统 SHALL 缺少文本、工具生命周期、Stop、错误、持久化往返或 continuation 证明时仅允许配置/检测，不授予 Chat-capable。

#### Scenario: 协议版本不被支持

- **WHEN** Agent 在初始化时协商出本 Host 未实现的协议版本，或没有返回版本
- **THEN** Host SHALL 失败关闭并报告协商到的版本与支持版本
- **AND** SHALL NOT 使用未协商的私有路径继续连接

#### Scenario: 断开的旧连接收到迟到事实

- **WHEN** 同一 Sdable Session 已绑定新连接，旧连接的对端请求或结果迟到
- **THEN** Host SHALL 保持原连接和原操作的归属，只向有效原请求回应；迟到事实不能结算新操作。

#### Scenario: 同一业务动作在不同运行绑定上执行
- **WHEN** 页面提交同轮输入，实际绑定为一个支持该动作的 ACP 或 SDK 执行
- **THEN** Host SHALL 沿原绑定结算同一认领，根据适配器报告的消费事实和输出位置发布锚点；运行绑定失效时保留原归属与诊断。
