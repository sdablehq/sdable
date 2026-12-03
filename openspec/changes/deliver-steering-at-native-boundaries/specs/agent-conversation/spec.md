## MODIFIED Requirements

### Requirement: Steering 可用性按实际连接的协商契约确定

系统 SHALL 仅为已协商并满足适用安全空闲契约的 ACP 连接提供 Steering。连接器 SHALL 对其声明的后端能力负责；Host SHALL 消费本次 ACP 初始化结果，并验证适用契约，不以精确 Host／客户端版本证据矩阵作为 Steering 的启用门禁。系统 SHALL 在 Session/conversation 上缓存本次连接的 Steering 能力投影（supported/available）以供 UI 展示；普通发送 SHALL 由 Host 按实际 Turn、连接与持久队列认领并在投递时验证。

聊天区 SHALL 读取 Host 能力投影，不按 Agent 名称推断支持。

#### Scenario: 缓存能力随连接与 Turn 更新

- **WHEN** 连接协商完成、活动 Turn 开始或结束、Steering 进入在途或 Uncertain、可派发队首变化，或连接失效
- **THEN** Session/conversation 的 Steering 能力缓存 SHALL 只依据 Host 投影更新；SHALL NOT 以 Agent 名称、历史成功或客户端版本猜测
- **AND** 缓存更新 SHALL NOT 改写已经提交的输入、Steering 结果或历史位置

#### Scenario: 内置 Agent 的显式 Steer 接入

- **WHEN** Sdable 定义一个可会话的内置 Agent
- **THEN** 其集成定义 SHALL 显式声明已验证的安全空闲 Steer 契约或未验证状态，缺少声明 SHALL 使构建或契约验证失败
- **AND** Claude、Codex、OpenCode、Cursor SHALL 分别经过该声明与运行时 ACP 协商；仅 Agent 名称或产品支持列表 SHALL NOT 使 Steer 可用，未验证的连接 SHALL 继续仅能 Queue

#### Scenario: 不支持或当前不可引导

- **WHEN** 连接未声明引导能力，或没有真实运行中的 Turn，或当前 Turn 为 review/compact，或存在尚未厘清的 Steering / Uncertain 输入
- **THEN** 发送路径 SHALL 使用普通队列回退，UI SHALL NOT 显示 Queue/Steer 模式选择或要求独立的“调整方向”操作
- **AND** Host SHALL 独立拒绝无效 Steering 调用；缓存与 UI 状态 SHALL 反映真实回退结果

#### Scenario: 派生连接器以实际身份协商安全引导

- **WHEN** 有已验证安全空闲契约的受管 Connector 初始化并声明 Steering
- **THEN** Host SHALL 校验实际安装包身份、版本、完整性及初始化声明，`agentInfo` SHALL 与实际启动制品一致；历史验证记录只表达覆盖范围
- **AND** 受管 Codex 与 Claude SHALL 同时校验应用适配器声明的安全边界契约；仅原包 Steering 声明 SHALL 不授权即时抢占投递；缺少相符连接身份、版本或声明时 SHALL 进入普通队列

#### Scenario: 安全空闲扩展保留上游 Steering 默认行为

- **WHEN** 当前受管 Codex 原包通过协商，活动 Turn 在请求送达前结束或仍可引导
- **THEN** Host SHALL 在同一 ACP 连接提交 `_session/steering`；应用适配器 SHALL 等待原生安全边界后向原包发送 `_meta.steering.idleBehavior = promptRequired`，原包在活动 Turn 存在时返回 injected，在空闲时返回 promptRequired 且不自行开始新轮次

#### Scenario: Codex 按实际后端接口声明能力

- **WHEN** 受管 Codex 原包初始化选定的 CLI 或 App 后端
- **THEN** Host SHALL 使用本次 ACP 初始化与已验证的接入能力；后端的 schema 或历史验证记录 SHALL NOT 授权当前 Codex 的 Steering

#### Scenario: 后端探测失败时保留普通队列

- **WHEN** 当前 Codex ACP 已就绪且没有已验证的安全空闲契约
- **THEN** Host 与 UI SHALL 投影 Steering 不可用，普通输入 SHALL 继续经过既有队列
- **AND** 系统 SHALL 不发送试探性业务消息、自动升级或以客户端版本猜测支持

#### Scenario: 新契约只经新初始化生效

- **WHEN** Human 更新具有已验证 Steering 接入的 Connector
- **THEN** 新安装 SHALL 继续遵循既有制品校验、在途占用和显式维护边界，并只在新 ACP 初始化确认能力后授权 Steering
- **AND** 旧连接的能力与未决消息 SHALL 不从新安装事实改写；既有 Uncertain 和 Suspended 消息 SHALL 继续遵守各自的明确恢复规则

### Requirement: 已接纳消息按当前 Turn 能力引导或排队

UI 缓存、渲染和动画进度 SHALL NOT 参与路由。Turn 运行中、能力可用且该消息在可派发队首时，普通发送 SHALL 以同一持久消息身份立即认领，在适用的原生安全边界注入当前 Turn，SHALL NOT 要求 Human 先入队再点击“调整方向”，SHALL NOT 创建新 Turn。能力不可用、没有活动 Turn 或当前 Turn 不可引导时，消息 SHALL 继续使用既有队列与下一 Turn 路径。

旧队列暂停标记 SHALL 仅投影保留的调度历史，SHALL NOT 成为 Session 持久运行许可；旧 Suspended 消息 SHALL 只经明确恢复重新进入准入，不随新意图恢复。

#### Scenario: Human 引导待发送消息

- **WHEN** Session 存在运行中的 Turn 且连接支持 Steering，Human 在 Composer 发送普通消息
- **THEN** Host SHALL 在实际连接、Turn 与队列允许时，在同一持久消息身份上立即认领，在适用的原生安全边界注入当前 Turn；不要求先入队或点击“调整方向”，不创建新 Turn
- **AND** 收到 injected 后 SHALL 将消息加入 Transcript 并保留其聊天流条目；其他未挂起消息保留 FIFO 顺序，旧 Suspended 消息 SHALL 不因本次引导恢复

#### Scenario: 主 Composer 选择本次跟进方式

- **WHEN** Session 存在运行中的 Turn 且 Human 在主 Composer 发送跟进消息
- **THEN** Composer SHALL NOT 展示 Queue / Steer 或“加入队列／调整方向”选择；按钮发送和键盘发送 SHALL 使用同一普通准入路径，并由 Host 选择 Steering 或队列回退
- **AND** 已接纳但回执丢失 SHALL 通过相同消息身份和 Session 权威状态判定，不得自动重放；未接纳 SHALL 恢复 Composer 草稿及附件

#### Scenario: 运行中默认 Steering

- **WHEN** Session 存在运行中的 Turn，实际连接和 Turn 支持 Steering 且消息处于可派发队首，Human 在 Composer 发送普通消息
- **THEN** 系统 SHALL 在提交时把该输入作为聊天流中的普通用户条目呈现，并立即以同一持久消息身份认领，在原生安全边界注入当前 Turn；界面 SHALL 据 Host 回执或队列投影更新原有条目；SHALL NOT 要求额外的“调整方向”操作，SHALL NOT 创建新 Turn
- **AND** 收到 injected 后 SHALL 在同一身份上记录 Steering 边界与结果；后续 Assistant 输出 SHALL 在该条目之后继续，SHALL NOT 复制条目或产生第二处时间 block
- **AND** 提交与投递失败 SHALL 保留原条目与真实诊断；未接纳 SHALL 恢复 Composer 草稿和附件

#### Scenario: 能力不可用时回退队列

- **WHEN** 连接未声明 Steering、没有活动 Turn、当前 Turn 不可引导（如 review/compact），或存在未厘清的 Steering/Uncertain 输入
- **THEN** 消息 SHALL 使用既有 Session 队列与下一 Turn 路径，Host SHALL 保留原发送意图
- **AND** 队列与最终时间线条目 SHALL 沿用既有身份、状态和恢复规则；缓存与实际落点不一致时，界面 SHALL 以 Host 结果更新同一条目

#### Scenario: 多消息顺序与在途排斥

- **WHEN** Turn 运行中且 Steering 可用时连续发送多条消息
- **THEN** Host SHALL 一次只允许一个 Steering 在途；后续消息 SHALL 在有明确结果前保持队列或等待，不得并发注入或越过较早的 Pending 消息
- **AND** FIFO、编辑版本检查、Uncertain 阻塞和显式恢复 SHALL 保持既有语义

#### Scenario: 原 Turn 在引导前结束

- **WHEN** Provider 在请求处理时已经没有运行中的 Turn
- **THEN** 连接器 SHALL 返回 promptRequired 且不消费消息、不自行启动新 Turn
- **AND** 对普通消息，明确的 `promptRequired/noRunningTurn` SHALL 将原认领退回 Pending。Host dispatcher SHALL 等原 Turn 结算后按原身份及 FIFO 自动启动下一 Turn，无需用户恢复；既有 Suspended 消息 SHALL 保持原状态
- **AND** 已触发的 Stop、中断、未知 Turn 结算或精确交互接续 SHALL 保留既有暂停与恢复语义；明确的 `unsupportedContent` SHALL 继续保留为已知未消费的 Suspended
- **AND** 到达安全边界后的结果 SHALL 只结算对应的在途请求，迟到的原生回执、Host 确认和 prompt 结算 SHALL NOT 更改同一 Session 后续请求的归属或结果

#### Scenario: 投递结果未知与恢复

- **WHEN** 引导发生错误、断连、超时或 Host 在认领后重启
- **THEN** 未决消息 SHALL 保持 Uncertain，保留原文与诊断且禁止自动重放；真实未决准入尚未厘清时 SHALL 拒绝冲突派发及引导，SHALL 不以新消息绕过该约束；其他未发送消息 SHALL 保留，旧 Suspended 消息 SHALL 不自动恢复
- **AND** Human MAY 明确删除不确定消息，界面 SHALL NOT 将不确定输入伪装成成功或安全可重试

## ADDED Requirements

### Requirement: 同轮输入在原生安全边界消费并保留回放身份

受管 Codex 与 Claude Code 的 Steering SHALL 由随应用交付的 ACP 适配器在已验证的原生安全边界消费。普通文本与自带工具 SHALL 不依赖 Agent 选择调用 Sdable 工具。适配器 SHALL 保留官方包身份，增强能力单独声明；不支持 Hook 契约的实际连接 SHALL 不启用 Steering。现有 Core 输入身份、队列状态、投递失败和恢复语义 SHALL 继续唯一持久权威。

#### Scenario: 等待边界的乐观输入跟随当前完整输出
- **WHEN** Steering 已接纳但仍在等待原生安全边界
- **THEN** 页面 SHALL 复用现有临时输入条目，将其显示在当前助手输出之后，当前 item 的新增文字 SHALL 保持连续
- **AND** 正常等待 SHALL 只显示输入气泡；自动进入下一 Turn 的普通消息 SHALL 沿用原身份展示，需人工处置的结果 SHALL 显示相应队列诊断
- **AND** Host SHALL 先等待同一 ACP 会话中此前的输出通知完成投影，再记录实际边界；提交成功后，已打开的会话 SHALL 原位采用已记录的正文与边界，无需切换会话或等待 Turn 结束

#### Scenario: Codex 模型响应完整后同轮投递
- **WHEN** Codex 正在输出文本或运行自带工具时接纳 Steering
- **THEN** 适配器 SHALL 等同步 PostModelRequest 完成边界后调用官方 Steering，保持同一原生 Turn，不取消当前生成
- **AND** 已完成正文和输入 SHALL 能从原生历史冷读，等待过程 SHALL 不伪造输入已被消费

#### Scenario: Claude 图文与工具批次同轮消费
- **WHEN** Claude Code 接纳 Steering 后到达根 Agent 的 Stop 或 PostToolBatch
- **THEN** 适配器 SHALL 复用真实连接声明并已验证的 `_session/steering`，把同一次提交的完整有序用户输入送入原 Turn，子 Agent Hook SHALL 不消费根输入
- **AND** 当轮必需补充 SHALL 经同一次提交的 UserPromptSubmit Hook 交付；用户正文 SHALL NOT 经 Hook 重复投递
- **AND** 附件与文本原生身份及顺序 SHALL 定位输入与冷读展示，不因其原生角色为系统记录而丢失用户展示

#### Scenario: 冷读复用实时输入与助手投影
- **WHEN** 关闭并重建连接后读取包含上述 Steering 的原会话
- **THEN** 适配器 SHALL 按原生身份及父链提供相同正文、输入顺序与精确 Core 输入关联；Host SHALL 验证已接纳 anchor 并复用实时的助手分段与轮次状态、可验证时间及操作资格
- **AND** CC 的重复 Hook 摘要 SHALL 不复制输入，其他系统附件 SHALL 不冒充用户输入，缺失关联 SHALL 不以正文匹配补造

#### Scenario: 边界未到达或消费结果未知
- **WHEN** 原轮次在消费前结束、被取消，或连接在消费过程断开
- **THEN** 确认未消费 SHALL 返回 promptRequired，由 Host 按「原 Turn 在引导前结束」处理；无法确认 SHALL 保留 Uncertain、原输入与诊断，禁止自动重投或启动新轮次
- **AND** 不适用的边界及失败 Hook SHALL 不声称 injected

### Requirement: 已验证执行用时与原 Core Turn 同步持久化

当 Provider 在同一已验证执行回执中给出 whole-prompt duration，Host SHALL 在已有 Core Turn 中保存该可选执行事实，不制造原生 Turn 或持久正文。实时及冷回放 SHALL 使用同一个值；多个无法精确归属的结果 SHALL 保持未知。所属 Project 数据库 SHALL 通过唯一连续相邻迁移新增该可选事实，旧来源保持未知，不猜测用时。

#### Scenario: CC 结果用时经过重启保持一致
- **WHEN** 单次 CC 执行结果给出已验证用时且 Core 接受该观察
- **THEN** 重启后原 Core Turn 的历史投影 SHALL 保留该用时，使用同一时间组件，不用不同钟源替换该数值
- **AND** 未提供或存在歧义的时间 SHALL 保持未知，不能由 attachment 时间差推算

#### Scenario: Project 相邻升级保留历史且失败可重试
- **WHEN** 受支持的上一 Project 数据库版本升级到执行用时字段版本
- **THEN** 数据与版本 SHALL 原子提交，原输入、轮次、历史决定及业务 payload 保持不变，历史用时为空
- **AND** 中途失败不部分提交，重启只继续未提交步骤，二次打开不重复执行
