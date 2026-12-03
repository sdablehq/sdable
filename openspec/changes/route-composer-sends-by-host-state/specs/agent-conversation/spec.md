## MODIFIED Requirements

### Requirement: Session 独立拥有普通消息队列

系统 SHALL 在 Session 内持久记录待发送消息及输入配置，并让所有 Human 普通消息（包括建立 Session 的首条消息）经同一队列准入后派发。入队与后续派发 SHALL NOT 依据 Change 阶段、工具调用、导航或页面挂载。队列 SHALL 复用普通 Turn 准入；Change 的停止历史与创建阶段 SHALL NOT 阻止连接或普通消息，SHALL NOT 产生 Definition 确认、Accept 或恢复 Change 自动执行的授权。队列派发 SHALL 由一个 Host-owned dispatcher 驱动，并以持久队列和 Turn 事实为准；SHALL NOT 依赖发送调用的未来继续存在。运行中追加 SHALL 由 Host 依据实际 Turn、连接与队列顺序选择同轮 Steering 或下一 Turn，沿用同一持久消息身份。

#### Scenario: 空闲 Session 收到消息

- **WHEN** Session 没有活动 Turn、没有暂停保留的待发送消息且 Human 发送普通消息
- **THEN** 系统 SHALL 在同一 Core 提交中持久接纳该消息并将其作为队列头；统一 dispatcher SHALL 启动下一 Turn，SHALL NOT 通过独立直发路径绕过队列
- **AND** 消息 SHALL 按既有 user-message 身份在 Transcript 中出现一次

#### Scenario: 运行中连续发送

- **WHEN** Session 有活动 Turn 且 Human 发送多条消息
- **THEN** 队首消息具备 Steering 条件时 SHALL 由 Host 认领，并在当前 Turn 的原生安全边界消费；已消费输入 SHALL 在聊天流按 Steering 边界呈现
- **AND** Steering 不可用或较早消息仍待派发时，后续消息 SHALL 在 Composer 队列中按接纳顺序保持可检视与操作，并在各自成为 Turn 输入时按 Core 顺序进入聊天时间线一次；前一 Turn 正常结算后顺序自动启动后续 Turn
- **AND** 每条消息 SHALL 只派发一次，不受导航和同 Session 多个调用方影响；Steering 在途结果未明确前，后续消息 SHALL 保持队列或等待

#### Scenario: Turn 失败后继续队列

- **WHEN** 一个已派发 Turn 以 Failed 终态结算，且队列未被暂停
- **THEN** 统一 dispatcher SHALL 继续启动下一条 Pending 消息
- **AND** 该失败 Turn SHALL NOT 被重放；只有 Interrupted 或 Unknown/Uncertain 结果 SHALL 停止自动续发

#### Scenario: 派发准入失败与重试

- **WHEN** 队列头消息的派发或 Turn 准入失败，且该 Turn 尚未被建立
- **THEN** 消息 SHALL 保持 Pending；Host SHALL 按 10 秒退避重试，最多 3 次，其他 Session SHALL 继续派发
- **AND** 第 3 次失败后 Session 队列 SHALL 暂停并保留真实失败原因，Human 明确恢复后 SHALL 重置重试计数
- **AND** Turn 已建立后的执行失败 SHALL NOT 计入该重试计数，并按「Turn 失败后继续队列」处理

#### Scenario: 编辑或删除排队消息

- **WHEN** Human 编辑或删除尚未派发的消息
- **THEN** Session SHALL 使用版本检查持久移除目标消息并保持其余消息顺序；编辑 SHALL 在撤回成功后将原文与图片交给主 Composer，重新发送按新消息接纳；已开始派发的消息 SHALL 拒绝修改

#### Scenario: 暂停、失败与重启

- **WHEN** Human 暂停/Stop、Turn 被中断或结果未知，或 Host 重启
- **THEN** 尚未派发消息 SHALL 保留，自动续发 SHALL 停止，只有 Human 明确继续才恢复；重启后的 Pending SHALL 转为 Suspended 并保留真实原因，SHALL NOT 自动派发；Human 新发送消息 SHALL 进入同一队列并可独立调度，不恢复暂停旧消息、不被旧队列永久挡住
- **AND** Unknown 派发结果 SHALL 对账原 Turn 身份，不自动重放；Dispatching/Uncertain SHALL 继续停止
- **AND** 存在已保留旧消息时，提示 SHALL 位于消息列表顶部，展示 Core 记录的真实原因，右侧为 Play 图标与“恢复旧消息”；Human 中断提示 SHALL 表达旧消息已保留且后来的明确新消息可独立调度，其他原因 SHALL NOT 冒称 Human 中断；真实 Uncertain 提示 SHALL 明确须先解决未决准入，SHALL NOT 声称新消息可绕过它
- **AND** 空队列 SHALL NOT 展示暂停行；原整行“继续发送”按钮 SHALL 移除；未知投递结果未解决前“恢复旧消息” SHALL 禁用

#### Scenario: 旧保存意见入口退役

- **WHEN** 系统启用 Session 消息队列
- **THEN** 旧保存意见 API、工具提示与准备消费路径 SHALL 不可达，旧意见 SHALL 不自动转换或发送

#### Scenario: 旧的未准入继续消息按原身份重试

- **WHEN** Human 明确重试一个已保存结果且尚无 Turn 的继续请求，旧队列发布记录错误地保存为 composer 来源
- **THEN** Core SHALL 依据精确的已处理交互、来源 Session、继续身份和待发送消息，在既有重试原子边界内将该未准入发布记录的来源校正为 sdable，并只恢复该条意图
- **AND** 校正 SHALL 保留事件身份、显示顺序、输入、答案及其他暂停消息；无匹配交互的普通输入、已准入 Turn、未知投递结果或不符合原队列发布形态的记录 SHALL NOT 被改写
- **AND** 重试失败 SHALL 保留已保存答案与稳定继续身份，成功准入后不同来源仍 SHALL 按既有冲突规则拒绝，重启 SHALL NOT 自动重放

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
