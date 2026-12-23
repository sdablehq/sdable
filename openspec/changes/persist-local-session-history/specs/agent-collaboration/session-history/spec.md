## MODIFIED Requirements

### Requirement: 首次 Session 建立与既有历史恢复分流

首次建立、已有绑定的只读恢复及不可证明的旧身份 SHALL 按持久事实和本进程真实建立过程区分。

#### Scenario: 尚未发送的空白会话

- **WHEN** Human 打开新 Session 的空白聊天且尚未发送首条消息
- **THEN** 系统 SHALL 空白未发送会话不发起 Provider 历史请求。

#### Scenario: 首条消息正在建立 Provider 会话

- **WHEN** 首个 Turn 已开始、原 Provider 身份尚未写入，且 Host 能证明当前进程正在为同一 Session 建立首次 Provider 会话
- **THEN** 系统 SHALL 仅在同 Session 的首轮正在建立 Provider 身份且可证时标明 establishing，保留已有实时输入输出，不启动旧历史恢复或替代 Turn。

#### Scenario: 身份写入后读取历史

- **WHEN** 原 Provider 身份和工作区已经为该 Session 完整持久化
- **THEN** 系统 SHALL 优先读取本地可见消息，确需原生恢复时沿实际能力读取原身份，分别返回加载、仅可续聊或不可用。

#### Scenario: 无法证明首次建立或原身份

- **WHEN** 首次建立的进程归属已消失、派发结果未知，或既有会话有历史事实却缺失完整 Provider 身份
- **THEN** 系统 SHALL 不能证明首次归属、已有身份或派发结果时保留原因，不创建替代会话，旧结果不得覆盖较新状态。

### Requirement: Session 历史冷恢复沿用最后一个持久 Turn 的权限

当需要向 Provider 补齐原生历史且进程内缺少 Session 记录时，Host SHALL 使用该 Session 最后一个已持久化 Turn 的权限快照准备历史连接。最后一个 Turn SHALL 按开始时间、Turn ID 的既有稳定顺序确定，不按成功结果筛选。已有进程内 Session 记录时 SHALL 保留其权限。没有 Turn 或最后一个 Turn 尚无权限字段时 SHALL 保留既有 requestApproval 默认值。历史读取的被动执行边界不因权限快照改变。

#### Scenario: 冷恢复沿用最后一个持久 Turn 的权限

- **WHEN** App 重启后需从原 Session 补齐历史，且最后一个已持久化 Turn 保存了权限
- **THEN** Host SHALL 以该权限准备原 Provider Session 的历史连接，包括最后一个 Turn 失败或中断的情况
- **AND** SHALL NOT 回退到更早成功 Turn 的权限或无条件使用 requestApproval。失败后的显式重试 SHALL 仍保留原 Provider 身份与该权限

#### Scenario: 历史恢复与同权限续聊复用连接

- **WHEN** 原生历史已恢复且随后 Turn 使用相同权限
- **THEN** Host SHALL 复用仍可工作的连接与原 Provider Session，SHALL NOT 因历史读取自行选择不同权限而关闭连接
- **AND** 已有进程内 Session 记录的历史读取 SHALL 保留该记录的权限。后续 Turn 显式选择不同权限时 SHALL 继续按新 Turn 快照执行既有权限切换与唯一写入者规则

#### Scenario: 旧 Turn 没有权限快照

- **WHEN** 需建立原生历史连接，且原 Session 没有持久 Turn 或最后一个持久 Turn 缺少权限字段
- **THEN** 冷恢复 SHALL 使用既有 requestApproval 默认值，不从更早 Turn 猜测权限
- **AND** SHALL NOT 补写历史 Turn、新增 Session 权限持久字段或重放旧 Prompt

### Requirement: 原生对话事实沿同一身份传递

系统 SHALL 在已声明支持的 Provider 路径中保留原生 Session、消息及实际提供的 Turn、item 和工具调用身份、顺序与明确关联，使实时、历史读取、分页及适用的精确轮次刷新使用同一事实。不同 Provider 的消息、Turn、item 和工具边界 SHALL 由所属适配器分别映射，不默认等价。Core 业务身份与原生身份 SHALL 保持各自权威，通过真实提交或回执取得必要映射；原生字符串本身 SHALL 不接纳业务 Turn、授予权限或确认治理。Provider 持有原生记录，Sdable 保存可见消息。

历史投影 SHALL 按来源分级确定 Core Turn 归属：原生输出身份可用时，SHALL 使用原生身份；原生输出身份缺失时，MAY 以已核对的原生输入锚点界定该轮唯一输出；两级来源均不可用时，SHALL 保留未知。展示归属 SHALL 只用于时间、完成时刻和既有操作资格，SHALL NOT 写入持久事实或授予治理资格。

#### Scenario: 实时输出后重新读取历史

- **WHEN** 同一 Provider 返回带真实消息及适用的原生 Turn/item 身份的历史
- **THEN** 消息、工具及其来源关联 SHALL 与已观察实时事实保持一致，不按数组位置、文本、最后一轮或临时消息编号重新推导归属
- **AND** 页面只取得部分内容时 SHALL 保留原生边界，未加载 SHALL 不被解释为删除或完整

#### Scenario: 原生输出身份缺失且输入锚点唯一

- **WHEN** Provider 完整回放未提供助手输出的原生 Turn 身份，而已核对的原生输入锚点界定的区间内只有一个已完成的 Core Turn
- **THEN** 该区间的助手输出 SHALL 使用这个 Core Turn 的持久身份、时间和操作资格
- **AND** 归属 SHALL 由已核对锚点和回放消息边界确定，不按数组位置、文本或临时编号选择

#### Scenario: 锚点缺失或区间存在歧义

- **WHEN** 输入未核对、区间内出现第二个 Core Turn、区间内有未核对输入，或输出跨区间且无法唯一确定
- **THEN** 助手输出 SHALL 保留未知归属
- **AND** SHALL NOT 以位置、文本或候选顺序猜测 Core Turn

#### Scenario: 重载包含同轮追加输入的对话

- **WHEN** 历史按原生顺序返回同一轮内追加的输入，以及输入之前与之后的助手内容
- **THEN** 历史投影 SHALL 保留输入前后的助手正文与活动、原有 Part 身份和相对顺序，并复用实时聊天的分段结构
- **AND** 同轮多个已核对输入 SHALL 保持同一 Core Turn 归属；轮次操作栏 SHALL 仍在最后一个助手段出现
- **AND** 历史缺少可核对关联时 SHALL 保留已返回的内容与顺序，不推断额外轮次或操作资格

#### Scenario: 原生数据缺少必要关联

- **WHEN** 某 Provider 或历史记录不能提供所请求操作必需的原生关联
- **THEN** 系统 SHALL 明确该操作不可用或位置未知并保留原材料；当前合法发送与独立治理读取 SHALL 沿原准入继续
- **AND** SHALL NOT 通过扫描旧回答或改写已有持久身份制造可定位、时间完整或精确刷新成功

#### Scenario: 消息分页不授予精确 Turn 刷新

- **WHEN** Provider 支持普通消息分页或完整回放，但不能证明目标 Core Turn 与原生范围的精确对应
- **THEN** 精确 Turn 刷新 SHALL 保留旧内容并报告缺失的关联或能力
- **AND** SHALL NOT 隐式完整回放、扩大到其他 Turn 或因普通历史可读而补造刷新成功

### Requirement: Agent 正文与 SDable 治理事实具有独立所有权

Sdable SHALL 随项目保存用户可见输入、回复、分段、附件与来源。Core 继续持有身份、指纹、交付、读取锚点及治理事实。系统 SHALL NOT 保存原始协议日志、隐式提示或将会话内容解释为治理依据。

#### Scenario: 普通输出结束并重启

- **WHEN** 一个普通 Agent Turn 完成并在随后重启应用
- **THEN** Core SHALL 保留其身份、结果、路由及回执，按会话和事件身份保存可见消息，分页读回原有顺序、图片位置、工具诊断和替换结果
- **AND** 重启后 SHALL 在不连接 Agent 的情况下读取本地已保存的记录，读取不触发执行

#### Scenario: 治理材料独立于会话正文

- **WHEN** Agent 历史不可用而 Session 有 Definition、Human 决策、交互响应或执行回执
- **THEN** 这些 SDable 所有事实 SHALL 仍可读取、校验和按原授权恢复
- **AND** SHALL NOT 从 Provider 回放正文、事件位置或界面解析推断 Human 确认或执行权

### Requirement: 原生历史按绑定与请求范围返回

读取本地消息不表示具备原生历史能力。对已验证支持原生分页的 Provider，系统 SHALL 将首次窗口、补页与指定 Turn 的阅读范围传递到原生读取边界，保留原游标及所属身份；SHALL NOT 为返回一个有界页面先聚合全会话正文后再切片。Provider 缺少对应能力时 SHALL 明确限制，不广告或伪造支持，也不静默退回全会话加载。缓存与虚拟窗口 SHALL 只承担有界展示和既有读取复用。

#### Scenario: 未接通的 Provider 不建立兼容回退

- **WHEN** Provider 未声明或未通过某原生历史读取能力验证
- **THEN** 系统 SHALL 报告该读取能力的实际边界，不使用旧全量回放或本地 Transcript 旁路补齐
- **AND** 适用的普通流式执行、独立治理材料和已保存 Human 决定 SHALL 不因该读取限制被重新解释

#### Scenario: 连接只能整段回放

- **WHEN** 请求原生分页或指定 Turn，连接只能完整读取
- **THEN** 系统 SHALL 报告该范围不可用；完整读取保留独立入口。

### Requirement: 回放的用户输入绑定 Core 已接纳提交

已有本地原话的输入 SHALL 保留其正文和附件。补齐缺失的旧输入时 Host SHALL 展示原 Provider 返回的内容，凭确切的原生提交关联恢复 Core 来源和类型。普通历史仅作展示投影，读取不触发派发或治理状态变更。

#### Scenario: Framed input survives restart and chunked replay
- **WHEN** Host 重启，Provider 将历史用户内容拆分或合并
- **THEN** Host SHALL 在原生回放中按原生边界显示返回内容；新输入的 Sdable 补充不进入用户气泡。

#### Scenario: User text contains transport-looking content
- **WHEN** 用户输入 JSON、Unicode、首尾空白或形似帧头的文字
- **THEN** Host SHALL 原样发送并展示 Provider 返回的用户文字。

#### Scenario: Multiple Sessions or consecutive inputs are replayed
- **WHEN** 不同 Session 或同一 Session 的同文提交被读取
- **THEN** Host SHALL 只将确切原生提交关联到对应 Core 锚点；无关联时按普通消息读，真实身份冲突沿既有诊断处理。

#### Scenario: Old and framed inputs are adjacent without an assistant reply
- **WHEN** 相邻的旧记录和新消息之间没有助手回复
- **THEN** Host SHALL 按实际协议边界归组并展示两者的返回内容。

#### Scenario: A predefined or image-only input is replayed
- **WHEN** 已关联输入具有预设标题或只有图片
- **THEN** Host SHALL 保留已核对的来源、预设标题及同次实际返回的图片。

#### Scenario: 格式与隐藏上下文变化不阻断阅读
- **WHEN** 显示历史时当前语言、上下文或旧文本序列化形式不同
- **THEN** Host SHALL 展示实际返回内容，既有 Core 提交指纹保持有效。

## ADDED Requirements

### Requirement: 会话历史在本地独立恢复

系统 SHALL 按项目、会话和稳定事件身份维护可见记录，保留已接纳输入、回复的最新已保存进度、明确中断和来源。旧记录仅在原绑定及实际能力范围内补齐。

#### Scenario: 中断时还有第二条待投递

- **WHEN** 第一条已接纳，回复写入部分内容，第二条仍在队列，进程意外退出
- **THEN** 重启后 SHALL 可读第一条和已保存的回复片段，中断可辨认，第二条保持原有排队或待核对状态
- **AND** SHALL NOT 重发原输入、补造成功或将未确认的同轮补充发布为已注入

#### Scenario: 图片多次引用

- **WHEN** 用户反复发送同一张截图并重新浏览会话
- **THEN** 系统 SHALL 在项目内复用原图，按各次消息恢复顺序和插入点，记录主动使用，滚动与后台读取不计入主动使用

#### Scenario: 本地有多页消息但原连接不可用

- **WHEN** 原 Provider 已不可用且本机保存了多页会话
- **THEN** 系统 SHALL 按本地游标继续翻页并保留原连接的诊断，SHALL NOT 因阅读而恢复执行或发起新的投递

#### Scenario: 旧版仅存锚点

- **WHEN** 原绑定返回部分历史、重复事件或暂时无法读取
- **THEN** 系统 SHALL 保留本地消息，显示可读范围或缺口，按已核实的身份补齐，重复读取不新增同一条消息
- **AND** 不得按文字相同推断同一提交，也不得从本地记录推导原生能力
