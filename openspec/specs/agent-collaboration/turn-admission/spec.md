# agent-collaboration/turn-admission Specification

## Purpose

规定每个 Turn 的输入快照与队列在派发、引导及重试时如何保持真实来源。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Agent Turn 和权限请求按 Session 隔离

根 Session SHALL 各自控制其活动 Turn、停止、运行结果与交互，父子关系仅扩展原本明确声明的家庭操作。

#### Scenario: 两个 Session 同时执行

- **WHEN** 一个 Session 正在运行 Turn，而 Human 在另一个与其无父子关系且符合条件的 Session 启动 Turn
- **THEN** 系统 SHALL 各独立根会话可同时按各自准入执行；发送、归档和停止只检查目标及实际委派关系。

#### Scenario: 后台 Session 请求权限或完成

- **WHEN** 非当前可见 Session 请求权限、建立完成或结算 Turn
- **THEN** 系统 SHALL 权限或结果归真实来源 Session，子请求仅回原子执行。

#### Scenario: 同一 Session 重复提交

- **WHEN** 同一 Session 已有非终态 Turn claim，且另一个发送请求到达
- **THEN** 系统 SHALL 同一 Session 原子拒绝第二个活动 Turn，窗口事件丢失和重启不能放行。

### Requirement: 每次 Turn 从 Agent Input 记录模型能力快照

Host SHALL 从 live catalog 解析模型、推理强度与 service tier；意图单向复制到 Agent Input，每个新 Turn 再复制完整输入快照。输入可独立修改，不查询、重配或中断已接纳 Turn。切换模型时仅保留仍受支持的显式值，其他取模型声明的默认值。无执行合约的能力不进入目录。配置仅影响本 Session 后续准入。

#### Scenario: Human 为下一 Codex Turn 选择快速速度

- **WHEN** 所选 Codex 模型的已验证 catalog 声明 Fast service tier，且 Human 在首个 Turn 前选择 Fast
- **THEN** Agent Input SHALL 保留该选择，发送时创建的 Turn SHALL 持久化该 service tier
- **AND** Provider SHALL 只从该 Turn 快照写入对应的受支持配置，后续 Turn SHALL 分别复制各自创建时的 Agent Input 配置

#### Scenario: Human 切换到不支持当前能力值的模型

- **WHEN** Human 从支持当前推理强度或速度的模型切换到不支持该能力或该值的模型
- **THEN** 系统 SHALL 根据目标模型的 catalog 清除或归一化该值
- **AND** SHALL NOT 将旧模型的能力值静默发送给目标模型

#### Scenario: Human 在 Agent 输出期间选择下一 Turn 的模型能力

- **WHEN** 一个 Agent Turn 正在输出，且 Human 在同一 Session 的 Composer 中修改模型、推理强度或速度
- **THEN** 系统 SHALL 保持运行中 Turn 的原快照，只在随后新捕获的输入采用新选择。

#### Scenario: 请求未声明的模型能力

- **WHEN** Draft、Session 更新或路由配置请求一个未由目标模型 catalog 声明的推理强度或 service tier
- **THEN** 系统 SHALL 在建立 Turn 及配置 Provider 前拒绝所选模型未声明的推理强度或 service tier。

#### Scenario: 一个 Session 切换模型不改变另一个 Session

- **WHEN** 同一 Agent 的两个 Sdable Session 均已建立对话，Human 在其中一个 Session 切换模型并发送
- **THEN** 该 Session 的下一 Turn SHALL 使用新配置
- **AND** 另一个 Session 的当前 Turn 与后续 Turn SHALL 继续遵循自身的配置快照
- **AND** 进程内共享配置 SHALL NOT 导致跨 Session 重配

### Requirement: 已绑定对话按新 Turn 快照应用受支持的模型配置

Host SHALL 在前一 Turn 结算后、下一 Prompt 前对照本 Turn 快照应用并核实当前 Provider 已接通的配置。仅热切模型、推理或速度时复用可用连接与原 Session。拒绝、超时、部分成功或确认不符时阻止 Prompt，返回原失败并保留原对话。Human 明确重试才重新配置；不得使用旧模型、重放消息或据其他 Provider 推定支持。普通历史归原 Provider，按 session-history 的绑定读取。

#### Scenario: 已有对话切换模型并继续交流

- **WHEN** Codex、Claude Code、OpenCode 或 Cursor 已有完成的 Turn，当前连接可用，且 Human 选择该运行时声明支持的另一模型并发送下一条消息
- **THEN** 下一 Turn SHALL 使用新模型及归一化后的附加能力
- **AND** Sdable Session 与 Provider Session 身份 SHALL 保持不变
- **AND** Agent SHALL 能继续使用原对话中仍可用的上下文
- **AND** Host SHALL NOT 仅因模型变化重建连接或重载历史
- **AND** 再次切回先前模型 SHALL 遵循同一规则

#### Scenario: 已有对话只调整推理强度或速度

- **WHEN** Human 在已有对话中只修改该模型支持的推理强度或 service tier 并发送下一条消息
- **THEN** 下一 Turn SHALL 在原可用连接与原 Provider Session 上使用该 Turn 的完整配置
- **AND** 返回默认选项 SHALL 使用该 Provider 为目标模型声明的默认语义
- **AND** 参数缺省 SHALL NOT 导致上一 Turn 的显式配置继续残留

#### Scenario: 会话配置失败后显式重试

- **WHEN** 新 Turn 的配置被拒绝、确认值不符、部分成功或在 Prompt 发出前响应中断
- **THEN** Host SHALL 记录该 Turn 的配置失败并阻止该 Prompt
- **AND** 原对话身份与已有历史 SHALL 保留
- **AND** Host SHALL 返回真实失败原因及未生效的配置结果
- **AND** Human 明确再次发送后，Host SHALL 重新核对新 Turn 的完整配置再发送
- **AND** 失败后的缓存 SHALL NOT 被当作配置已生效的证明

#### Scenario: 当前运行时不支持所选模型切换

- **WHEN** 已有对话准备发送新模型请求，但当前 Provider 没有声明所需模型配置能力或不再接受该模型
- **THEN** Host SHALL 在 Prompt 发出前拒绝请求并说明缺失或拒绝的能力
- **AND** 原对话身份、历史与 Human 选择 SHALL 保留
- **AND** Host SHALL NOT 改用默认模型、另一个 Agent 或替代对话继续发送

#### Scenario: 原连接失效后恢复原对话

- **WHEN** 已有对话的原连接确实失效，Human 明确发送模型切换请求，且所属 Provider 支持恢复原对话
- **THEN** Host SHALL 按该 Provider 的恢复合约，在原写入者释放后恢复同一 Provider Session
- **AND** Host SHALL 在恢复后完成新 Turn 的配置再发送 Prompt
- **AND** 原有历史与旧失败记录 SHALL 保留
- **AND** Host SHALL NOT 自动重放旧 Prompt

### Requirement: 消息事件分别记录来源与行为类型

用户消息锚点 SHALL 分开记录来源和动作种类。普通手输、Sdable 预设、委派及其原身份不得按正文猜测。

#### Scenario: 产品入口生成讨论请求

- **WHEN** Human 点击完善方案
- **THEN** 系统 SHALL 产品预设生成方案的已接纳用户事件记录 sdable 来源，不提升为执行。

#### Scenario: 其他产品生成入口

- **WHEN** Definition 确认与修改意见、执行或继续执行、Evidence Review 或交互回答产生消息
- **THEN** 系统 SHALL 分别保存 sdable 来源与行为 kind，专用确认、复核与回答资格沿原 owner。

#### Scenario: 普通输入和用户编辑

- **WHEN** Human 从 Composer 输入相同文字，或编辑既有消息重发
- **THEN** 系统 SHALL 同文手输或编辑重发标记 composer，被替换消息保留历史来源。

#### Scenario: 持久恢复和失败

- **WHEN** 已接纳 Turn 失败、Session 重载、历史分页或替换分支被读取
- **THEN** 系统 SHALL 已接纳来源跨重载、分页、分支与失败回读；同 Turn ID 换来源视为指纹冲突，未接纳不写虚构消息。

### Requirement: 内置消息按同一准入规则投递

内置、委派和普通消息 SHALL 通过同一 Turn 准入边界。已处理交互的接续须保留真实来源及稳定关联，不改变先前业务结果。

#### Scenario: 内置消息共用投递与展示封装

- **WHEN** 讨论、Definition 修改、执行、Evidence Review、交互处理后继续或内部委派生成下一条 Session 输入
- **THEN** 系统 SHALL 校验 kind、source、预设标题或已处理的精确引用，保留 composer/sdable/delegated 来源，接续不重复答案或授权。

#### Scenario: 交互继续消息在入队与准入之间保持来源

- **WHEN** Human 对已处理的 Questions、Form 或 URL 请求继续，目标 Session 空闲或繁忙
- **THEN** Core SHALL 在同一 Session 事务内绑定接续身份、队列输入及来源，再对外发布；后续准入沿该身份取得相同的 sdable 来源。

#### Scenario: 普通交互接续不构成新的授权

- **WHEN** Human 处理并继续普通问题、表单或 URL 请求
- **THEN** 系统 SHALL 实际来源 Session 收到精确请求与答案，普通接续不确认 Definition/Accept，也不恢复其他已停止工作。

#### Scenario: 材料决定不触发会话投递

- **WHEN** 用户在来源会话空闲、运行或停止时处理 Definition 修订，或重放原决定
- **THEN** 系统 SHALL 仅据材料决定更新该提案；此操作 SHALL NOT 入队、注入 Steering、创建 Turn 或恢复已停止工作。

### Requirement: Session 独立拥有普通消息队列

系统 SHALL 在 Session 内持久记录待发送消息及输入配置，并让所有 Human 普通消息（包括建立 Session 的首条消息）经同一队列准入后派发。入队与后续派发 SHALL NOT 依据 Change 阶段、工具调用、导航或页面挂载。队列 SHALL 复用普通 Turn 准入；Change 的停止历史与创建阶段 SHALL NOT 阻止连接或普通消息，SHALL NOT 产生 Definition 确认、Accept 或恢复 Change 自动执行的授权。队列派发 SHALL 由一个 Host-owned dispatcher 驱动，并以持久队列和 Turn 事实为准；SHALL NOT 依赖发送调用的未来继续存在。运行中追加 SHALL 由 Host 依据实际 Turn、连接与队列顺序选择同轮 Steering 或下一 Turn，沿用同一持久消息身份。

新提交的普通消息开始入队时，若已能由所属工作区事实确认绑定目录失效，Host SHALL 返回可定位的拒绝原因，保留原会话、历史与此前队列。已接纳的重复请求先依原身份核对结果。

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

#### Scenario: 首条消息接纳回执不依赖 Turn

- **WHEN** 新 Session 的首条普通消息已持久入队，Host 返回 Session 与当前消息计数的接纳回执，尚未返回 Turn
- **THEN** Renderer SHALL 接纳该回执、绑定真实 Session 并结束本地首发忙碌态，不读取不存在的 Turn，也不把该回执当成失败或触发重复发送
- **AND** 该回执 SHALL NOT 被解释为 Turn 已完成；后续执行事实仍由既有 Session 事件与权威读取投影

#### Scenario: 新消息接纳前原工作区已确认失效

- **WHEN** Human 在已绑定 Session 发送新消息，Host 在接纳前确认原工作区已回收或不再可用
- **THEN** Host SHALL 在本次队列提交前返回原因，本次提交不产生 Pending 项、用户锚点、Turn 或 Provider 调用。历史仍可按原绑定和 Provider 能力读取。
- **AND** 若失效发生在已接纳之后，系统 SHALL 保留接纳事实并按既有派发、失败和恢复规则结算。原目录恢复且其他条件有效时，后续显式发送可使用原绑定。

### Requirement: Agent Turn 提交具有稳定且可判冲突的身份

Renderer SHALL 在提交前分配唯一 canonical Turn ID，Host SHALL 在 Provider dispatch 前将该 ID、精确输入指纹、Human intent 与 Turn claim 原子持久化。Provider 与界面 SHALL NOT 创建可竞争的提交身份或自动重放 outcome unknown 的 Turn。

#### Scenario: IPC 响应丢失后重试同一提交

- **WHEN** 一个 Turn 已持久结算，但 Renderer 未收到响应并以相同 Turn ID 与相同输入再次提交
- **THEN** Core SHALL 返回原 Session、Turn、治理锚点及已建立的执行结果，不重复派发。可视材料按 Provider 或同身份进程缓存的实际可用性读取。

#### Scenario: Turn ID 被不同输入复用

- **WHEN** 一个请求使用已存在 Turn ID 但 Session 或精确输入指纹不同
- **THEN** Core SHALL 明确拒绝该冲突
- **AND** SHALL NOT 修改既有 Turn、Transcript 或 Provider 状态

#### Scenario: 相同 Turn 仍在执行

- **WHEN** 一个匹配既有非终态 Turn 的重复请求到达
- **THEN** Host SHALL 报告该 Turn 仍在进行并保持原执行句柄
- **AND** SHALL NOT 建立第二个活跃 Turn 或第二次 Provider dispatch

#### Scenario: Human 显式重试 unknown Turn

- **WHEN** Human 在看到 post-dispatch unknown outcome 后选择重试
- **THEN** Host SHALL 以新提交身份开始新执行，保留原 unknown Turn 与治理锚点。普通旧正文仅在原 Provider 实际恢复或进程缓存可用时可读。

### Requirement: Steering 可用性按实际连接的协商契约确定

Host SHALL 按实际连接声明、经验证的安全空闲契约、当前 Turn 和在途请求决定 Steering 当下资格。传输/Provider 选择与消息是否已经消费分开记录。

#### Scenario: 缓存能力随连接与 Turn 更新

- **WHEN** 连接协商完成、活动 Turn 开始或结束、Steering 进入在途或 Uncertain，或连接失效
- **THEN** 系统 SHALL 按原连接、Turn、在途及未知事实更新支持与可用性，不改已接纳输入，也不凭品牌或历史成功推断。

#### Scenario: 内置 Agent 的显式 Steer 接入

- **WHEN** Sdable 定义一个可会话的内置 Agent
- **THEN** 缺少内置 Agent 的显式 Steer 声明时，构建或契约验证 SHALL 失败；声明不替代本连接的实际协商与认领时验证。

#### Scenario: 不支持或当前不可引导

- **WHEN** 连接未声明引导能力，或没有真实运行中的 Turn，或当前 Turn 为 review/compact，或存在尚未厘清的 Steering / Uncertain 输入
- **THEN** 系统 SHALL 缺少合格连接、活动 Turn，或 review/compact、冲突请求未决时拒绝引导，普通输入按队列处理。

#### Scenario: 派生连接器以实际身份协商安全引导

- **WHEN** 有已验证安全空闲契约的受管 Connector 初始化并声明 Steering
- **THEN** 系统 SHALL 核对实际包身份、版本、完整性、初始化声明及 agentInfo，Codex 2.6.0 原包须匹配；不符只入队。

#### Scenario: 安全空闲扩展保留上游 Steering 默认行为

- **WHEN** 当前受管 Codex 原包通过协商，活动 Turn 在请求送达前结束或仍可引导
- **THEN** 系统 SHALL 在有效 Codex 原连接使用 _session/steering 与 _meta.steering.idleBehavior=promptRequired；活动注入时记录 injected，空闲返回 promptRequired，不自行启动。

#### Scenario: Codex 按实际后端接口声明能力

- **WHEN** 受管 Codex 原包初始化选定的 CLI 或 App 后端
- **THEN** 系统 SHALL CLI/App 能力取实际初始化和验证过的接入，不因后端 schema 或历史记录推定。

#### Scenario: 后端探测失败时保留普通队列

- **WHEN** 当前 Codex ACP 已就绪且没有已验证的安全空闲契约
- **THEN** 系统 SHALL 无安全契约时保留普通队列，不发探测性业务消息、不自动升级或按版本猜测。

#### Scenario: 新契约只经新初始化生效

- **WHEN** Human 更新具有已验证 Steering 接入的 Connector
- **THEN** 新安装制品变更的支持契约 SHALL 经新连接初始化确认才生效；不得用目标制品声明更新当前连接。

### Requirement: 已接纳消息按当前 Turn 能力引导或排队

已接纳消息 SHALL 使用同一身份选择已协商引导或有序队列；效果未知不能被改为可安全重放。同轮投递 SHALL 以同一实际连接普通发送能交付的用户输入为参照，在 SDK 的同轮能力范围内尽量提供相同效果。格式由普通发送与 SDK 映射决定，同轮投递不另设格式清单。

#### Scenario: Human 引导待发送消息

- **WHEN** Session 存在运行中的 Turn 且连接支持 Steering，Human 在 Composer 发送普通消息
- **THEN** 系统 SHALL 按原消息认领；原生事实确认该输入已进入后续模型请求，或原生运行时已接纳并保证本轮继续处理时，只发布一个锚点，不开新 Turn、不恢复旧暂停，其他项保留原序。

#### Scenario: 主 Composer 选择本次跟进方式

- **WHEN** Session 存在运行中的 Turn 且 Human 在主 Composer 发送跟进消息
- **THEN** 系统 SHALL 普通发送走同一路由，回包丢失按同身份事实核对，不自动重发。

#### Scenario: 运行中默认 Steering

- **WHEN** Session 存在运行中的 Turn，连接支持 Steering 且缓存声明 available，Human 在 Composer 发送普通消息
- **THEN** 系统 SHALL 保留原身份、Steering 边界和实际结果，后续输出有序，不因此开启下一 Turn。

#### Scenario: 能力不可用时回退队列

- **WHEN** 连接未声明 Steering、缓存 unavailable、没有活动 Turn、当前 Turn 不可引导（如 review/compact），或存在未厘清的 Steering/Uncertain 输入
- **THEN** 系统 SHALL 不可引导时依原队列和身份恢复，过期资格以 Host 当次拒绝为准，不以 UI 试探。

#### Scenario: 多消息顺序与在途排斥

- **WHEN** Turn 运行中且 Steering 可用时连续发送多条消息
- **THEN** 系统 SHALL 最多一项在途，未明则后续等待，保留 FIFO、编辑版本、Uncertain 排斥及显式恢复。

#### Scenario: 原 Turn 在引导前结束

- **WHEN** 普通输入等待原生边界时原 Turn 结束，或 Provider 处理请求时已无运行中的 Turn
- **THEN** 普通 Composer 消息在原 Turn 正常结束且确认尚未交给 Provider，或 Provider 明确返回 promptRequired/noRunningTurn 时，Host SHALL 将原项退回 Pending，由既有 dispatcher 按 FIFO 以原身份、正文、附件和配置启动一次下一 Turn。Stop、中断、格式不支持及精确交互接续沿用各自的暂停和恢复规则。

#### Scenario: 投递结果未知与恢复

- **WHEN** 投递发生错误、断连、超时、认领后重启，或仅收到 injected 且原 Turn 已结束，仍无法确认消费
- **THEN** 系统 SHALL 保留原输入、诊断和 Uncertain，停止自动重发及冲突派发。Human 明确重新发送该条普通 Steering 消息时，Host SHALL 按原身份和当前 revision 只接纳一次本次授权，复用普通发送路由；该操作及明确删除均不恢复其他暂停项。

#### Scenario: Claude 运行中追加图片
- **WHEN** 受管 Claude 正在执行 Turn，普通发送已可交付该图片，Human 在 Composer 追加一张图片，或在前后文字之间追加图片，原 Turn 到达可消费的安全边界
- **THEN** 在本次验收的受管连接上，Claude SHALL 在原 Turn 取得实际图片和该提交的有序用户内容，能够根据图像本身继续回答；Host SHALL 按原输入身份记录一次已确认投递。
- **AND** 重开会话后，输入 SHALL 仍归属原提交，按既有有序回放规则显示一次。SDK 可按需拆项，拆项不产生新的用户操作。

#### Scenario: 同一输入在普通发送与同轮投递中的效果
- **WHEN** 同一连接通过普通发送可交付一项输入，且 SDK 能在原 Turn 的既有安全边界承载该输入
- **THEN** 同轮投递 SHALL 尽量交付与普通发送相同的用户内容和相对顺序，沿用原消息身份和已确认的投递结果。
- **AND** 若 SDK 同轮能力确实受限，SHALL 如实反映限制并沿用已有未消费或结果未知的处理；部分交付不能被记录为整条成功。

### Requirement: 停止保留队列与新消息独立接纳

Session SHALL 复用既有持久队列和 Turn 去重。Stop 后旧队列 SHALL 保留且停止自动续发；恢复旧队列 SHALL 是明确操作。新明确消息 SHALL 可按普通准入启动或入队，不顺带恢复旧队列，也不被旧暂停消息永久挡住。Change stage SHALL 不单独限制普通聊天。

#### Scenario: 旧暂停队列与新消息共存

- **WHEN** Stop 后仍有旧排队消息且 Human 发送新消息
- **THEN** 新消息 SHALL 可执行，旧消息 SHALL 保持暂停且不被自动消费；明确恢复旧队列后才按其真实顺序处理

#### Scenario: 队列重启与未知派发

- **WHEN** Host 在派发前后中断并重启
- **THEN** 系统 SHALL 按持久消息与 Turn 身份对账，不重放未知结果，不自动恢复旧队列；新消息仍受真实执行占用约束

### Requirement: Agent input preserves user and Harness source boundaries
Core SHALL 在接纳输入时区分用户正文、附件与 Sdable 指令；Host 按一次逻辑提交交给所选 Provider。Provider SHALL 按其公开接口及指令作用域交付该输入并保留用户身份和顺序。已排队输入使用接纳时快照。Evidence Review 沿用受限 POLICY 与 ReviewInput。首条必需指令只交付一次。

#### Scenario: A normal or governed Turn is sent
- **WHEN** 派发普通、预设、委派或 Evidence Review 输入
- **THEN** 原生用户输入 SHALL 保留已接纳的正文与附件，Provider SHALL 通过该版本文档指定的接口在同一次逻辑提交中交付必需指令。

#### Scenario: A later Turn refreshes its context
- **WHEN** 同会话再次提交相同正文而当轮事实已变，包括恢复后接纳新输入
- **THEN** 新提交 SHALL 使用本次快照，已排队输入保留其接纳时快照。

#### Scenario: Provider 按其公开入口交付内置上下文
- **WHEN** 已接纳输入带有 Sdable 内置上下文
- **THEN** Host SHALL 交给所属 Provider。Codex、Claude Code 复用原生指令与钩子；OpenCode 通过同一 prompt 的 assistant-only 文本块发送；Cursor 通过同一 prompt 的独立 `<sdable>` 文本块发送。公共层 SHALL NOT 要求连接统一声明 TurnSupplement。

#### Scenario: A Provider has no verified native context channel
- **WHEN** 操作需要所选 Provider 的公开协议确实无法交付的内容
- **THEN** Host SHALL 说明缺少的交付能力并保留输入；只需普通内容的操作继续。

#### Scenario: 未接纳的补充不进入下一轮
- **WHEN** 带补充的输入被明确拒绝，随后同会话发起有效提交
- **THEN** 新输入 SHALL 仅取得对应的当轮补充。

#### Scenario: 首条指令交付后同轮普通跟进独立处理

- **WHEN** Codex 首条指令已返回，原 Turn 仍可继续，Human 提交同文或异文的普通 Steering
- **THEN** Sdable SHALL 让后续输入按自身消息身份进入该 Turn，首条指令仅附加一次；钩子放行与该条输入的原生消费分别核对。

#### Scenario: 首条关联失败或取消后收到回调

- **WHEN** 待交付首条输入与已登记内容不匹配，或已取消的提交收到迟到回调
- **THEN** 钩子 SHALL 拒绝此次交付；取消继续生效，先前的成功回执只归属原提交。

#### Scenario: SDK 要求拆分一次提交
- **WHEN** SDK 要求将同一次用户提交拆成多个原生项或消息
- **THEN** 系统 SHALL 允许该映射并保留用户内容的相对顺序、同一提交的关联以及原有用户身份。Provider SHALL 按公开合约发送该次必需指令；会话中已生效的指令沿用既有作用域。
- **AND** 用户看到一次提交；SDK 拆项本身 SHALL NOT 触发独立用户操作或将系统指令改写为用户正文。

### Requirement: 首条 Human 消息与 Session 创建原子进入统一队列

首条 Human 消息的接纳 SHALL 在同一 Core 提交内创建固定根 Session 与原始 Pending 项，成功回读一次、失败无空 Session；失去回包用原身份核对，实际执行由普通队列启动。

#### Scenario: 首条消息原子创建并入队

- **WHEN** Human 在 Draft 中发送首条消息
- **THEN** Core SHALL 原子创建固定 Session、首条 Pending 消息与用户锚点，成功后返回其身份。统一 dispatcher 在空闲时启动首 Turn；按真实执行取得 Provider 身份。

#### Scenario: 创建或入队失败

- **WHEN** 首条消息的 Session 创建或队列写入失败
- **THEN** Core SHALL 返回原失败原因，不留下空 Session 或已接纳消息；显式再次发送按同一提交身份重试，成功只建立一次。

#### Scenario: 首条消息回执丢失

- **WHEN** Core 已提交 Session 与首条队列消息，但 Renderer 未收到响应
- **THEN** 相同身份和输入的重试 SHALL 返回既有 Session 与队列事实，SHALL NOT 再次创建 Session 或重复入队

#### Scenario: 首个 Turn 失败

- **WHEN** 首条消息启动的 Turn 以 Failed 结算
- **THEN** Session 与已接纳消息 SHALL 保留，队列 SHALL 按「Turn 失败后继续队列」处理
- **AND** 系统 SHALL NOT 回滚 Session 或把该失败伪装成未接纳

### Requirement: 接续输入共用队列且正文与上下文分离

持久交互接续 SHALL 通过真实来源 Session 的既有消息队列一次接纳。同一继续身份关联已处理结果，正文、上下文、实际投递分别可核对。

#### Scenario: 繁忙与空闲来源会话

- **WHEN** Human 明确继续已处理交互，来源 Session 处于空闲或运行中
- **THEN** Core SHALL 按来源 Session 在一次持久提交中关联继续身份、等价输入及上下文，提交后才发布；发布前崩溃不会留下半条记录，重读后按同一身份继续。空闲与忙碌分别按已有队列调度。

#### Scenario: 完整交付且不重复上下文

- **WHEN** 队列派发一条绑定已处理交互的输入
- **THEN** 系统 SHALL 实际派发提供可读正文、完整原请求及精确答案，内部上下文独立；按实际交付避免重复注入，不要求 Agent 回填可推导身份或确认消费。

#### Scenario: 重试重启与历史输入

- **WHEN** 相同继续请求重试、派发失败或 Host 重启
- **THEN** 系统 SHALL 按原身份回读；重启与重试保留暂停、失败及未知，不自动派发，不改旧输入指纹或重做业务。

### Requirement: 未决输入的保留与结清

Core SHALL 保留继续或重试所需的未决输入和精确交付身份，在交付得到确认后清理已结清的待交付材料。

#### Scenario: 未决输入保留而已知交付清理

- **WHEN** 消息尚未提交、正在派发、正在引导或投递结果未知
- **THEN** Core SHALL 保留精确待交付内容、身份和原提交指纹
- **AND** 明确结清或移除后 SHALL 清理普通正文与图片，保留足以判重与判冲突的身份和摘要；未知结果 SHALL NOT 自动重放
