## ADDED Requirements

### Requirement: 同轮投递资格绑定当前连接与目标 Turn

适配器 SHALL 依据本连接协商事实报告同轮投递能力，包括原 Turn 先结束时的行为；Host SHALL 依据该能力、目标活动 Turn 和在途输入判定本次资格。Host 只对能限制目标 Turn 并按所属 Provider 契约提供位置依据的路径启用同轮交付。Turn 终态只结算该次执行；新 Turn 由 Sdable 依准入规则建立。

#### Scenario: 缓存能力随连接与 Turn 更新

- **WHEN** 连接协商完成、活动 Turn 开始或结束、Steering 进入在途或 Uncertain，或连接失效
- **THEN** 系统 SHALL 按原连接、Turn、在途及未知事实更新支持与可用性，不改已接纳输入，也不凭品牌或历史成功推断。

#### Scenario: 内置 Agent 的显式 Steer 接入

- **WHEN** Sdable 定义一个可会话的内置 Agent
- **THEN** 缺少内置 Agent 的显式 Steer 声明时，构建或契约验证 SHALL 失败；声明不替代本连接的实际协商与认领时验证。

#### Scenario: 不支持或当前不可引导

- **WHEN** 连接未声明引导能力，或没有真实运行中的 Turn，或当前 Turn 为 review/compact，或存在尚未厘清的 Steering / Uncertain 输入
- **THEN** 系统 SHALL 缺少合格连接、活动 Turn，或 review/compact、冲突请求未决时拒绝引导，普通输入按队列处理。

#### Scenario: 新契约只经新初始化生效

- **WHEN** Human 更新具有已验证 Steering 接入的 Connector
- **THEN** 新安装制品变更的支持契约 SHALL 经新连接初始化确认才生效；不得用目标制品声明更新当前连接。

#### Scenario: 接入缺少空闲时的投递保证

- **WHEN** 同轮请求与原 Turn 结束可能竞争，适配器无法保证原生端将此请求限制在目标 Turn
- **THEN** Host SHALL 保留普通输入的队列路径，不发出可能自行开启下一 Turn 的引导请求。

### Requirement: 同轮输入按原认领结算与恢复

已接纳消息 SHALL 使用同一身份选择已协商引导或有序队列；效果未知不能被改为可安全重放。同轮投递 SHALL 以同一实际连接普通发送能交付的用户输入为参照，在 SDK 的同轮能力范围内尽量提供相同效果。格式由普通发送与 SDK 映射决定，同轮投递不另设格式清单。

正式时间线上的同轮输入锚点 SHALL 有两项依据：原认领输入属于目标 Turn 且满足既有消费条件，适配器按本家契约把可用输出位置关联到该输入。明确回执按其协议含义解释；通过流式事件推导位置时，推导条件和适用范围归该家。断连保留此前已知的事实。

#### Scenario: Human 引导待发送消息

- **WHEN** Session 存在运行中的 Turn 且连接支持 Steering，Human 在 Composer 发送普通消息
- **THEN** 系统 SHALL 按原消息认领；原生事实确认该输入已进入后续模型请求，或原生运行时已接纳并保证本轮继续处理，且上述任一路径均已取得本条输入的位置依据时，只发布一个锚点，不开新 Turn、不恢复旧暂停，其他项保留原序。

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
- **THEN** 普通 Composer 消息在原 Turn 正常结束且确认尚未交给 Provider，或适配器确认目标 Turn 已结束且输入未消费时，Host SHALL 将原项退回 Pending，由既有 dispatcher 按 FIFO 以原身份、正文、附件和配置启动一次下一 Turn。Stop、中断、格式不支持及精确交互接续沿用各自的暂停和恢复规则。

#### Scenario: 投递结果未知与恢复

- **WHEN** 投递发生错误、断连、超时、认领后重启，或仅观察到运行时接纳且原 Turn 已结束，仍无法确认消费
- **THEN** 系统 SHALL 保留原输入、诊断和 Uncertain，停止自动重发及冲突派发。Human 明确重新发送该条普通 Steering 消息时，Host SHALL 按原身份和当前 revision 只接纳一次本次授权，复用普通发送路由；该操作及明确删除均不恢复其他暂停项。

#### Scenario: 同一输入在普通发送与同轮投递中的效果
- **WHEN** 同一连接通过普通发送可交付一项输入，且 SDK 能在原 Turn 的既有安全边界承载该输入
- **THEN** 同轮投递 SHALL 尽量交付与普通发送相同的用户内容和相对顺序，沿用原消息身份和已确认的投递结果。
- **AND** 若 SDK 同轮能力确实受限，SHALL 如实反映限制并沿用已有未消费或结果未知的处理；部分交付不能被记录为整条成功。

#### Scenario: 结算成功后原生收尾失败

- **WHEN** Host 已按原认领持久记录消费及聊天位置，适配器随后报告释放原生等待失败
- **THEN** 系统 SHALL 保留唯一结算和原位置，附加收尾诊断；重开依已提交记录恢复，不重复投递。

#### Scenario: 前一段回复结束但尚无本条追加的位置依据

- **WHEN** 目标 Turn 内出现前一段回复的结束信号，当前材料只能确认该回复结束
- **THEN** Host SHALL 保留已发布输出及原输入已知的投递事实。待适配器给出属于该认领的有效位置且满足消费条件后才发布一次锚点。结果无法确认时沿既有未知与恢复规则处理。

### Requirement: 每次 Turn 固定已准入输入的模型能力

Host SHALL 从 live catalog 解析模型、推理强度与 service tier；意图单向复制到 Agent Input，每个新 Turn 再复制完整输入快照。输入可独立修改，不查询、重配或中断已接纳 Turn。切换模型时仅保留仍受支持的显式值，其他取模型声明的默认值。无执行合约的能力不进入目录。配置仅影响本 Session 后续准入。

#### Scenario: Human 为下一 Turn 选择快速速度

- **WHEN** 所选模型的已验证 catalog 声明 Fast service tier，且 Human 在首个 Turn 前选择 Fast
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

## REMOVED Requirements

### Requirement: Steering 可用性按实际连接的协商契约确定

**Reason**: 旧条款同时拥有公共结果和适配器验证，按权威归属拆分。

**Migration**: 公共场景由「同轮投递资格绑定当前连接与目标 Turn」承接，provider-codex 承接受管制品、扩展、后端与探测场景。同步更新对应 coverage 引用。

### Requirement: 已接纳消息按当前 Turn 能力引导或排队

**Reason**: 旧条款同时拥有公共结果和适配器验证，按权威归属拆分。

**Migration**: 公共场景由「同轮输入按原认领结算与恢复」承接，provider-claude 承接有序图片投递和回放场景。同步更新对应 coverage 引用。

### Requirement: 每次 Turn 从 Agent Input 记录模型能力快照

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「每次 Turn 固定已准入输入的模型能力」，专有场景归 provider-codex。迁移对应 Scenario 的 coverage 和现有用例。

## MODIFIED Requirements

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
- **THEN** Host SHALL 交付带来源的同一逻辑提交；适配器按其已验证接口投递，保留可见用户内容、顺序和指令作用域。

#### Scenario: A Provider has no verified native context channel
- **WHEN** 操作需要所选 Provider 的公开协议确实无法交付的内容
- **THEN** Host SHALL 说明缺少的交付能力并保留输入；只需普通内容的操作继续。

#### Scenario: 未接纳的补充不进入下一轮
- **WHEN** 带补充的输入被明确拒绝，随后同会话发起有效提交
- **THEN** 新输入 SHALL 仅取得对应的当轮补充。

#### Scenario: 首条指令交付后同轮普通跟进独立处理

- **WHEN** 首条指令已返回，原 Turn 仍可继续，Human 提交同文或异文的普通 Steering
- **THEN** Sdable SHALL 让后续输入按自身消息身份进入该 Turn，首条指令仅附加一次；首条指令的交付与本次输入消费分别核对。

#### Scenario: 首条关联失败或取消后收到回调

- **WHEN** 待交付首条输入与已登记内容不匹配，或已取消的提交收到迟到回调
- **THEN** 钩子 SHALL 拒绝此次交付；取消继续生效，先前的成功回执只归属原提交。

#### Scenario: SDK 要求拆分一次提交
- **WHEN** SDK 要求将同一次用户提交拆成多个原生项或消息
- **THEN** 系统 SHALL 允许该映射并保留用户内容的相对顺序、同一提交的关联以及原有用户身份。Provider SHALL 按公开合约发送该次必需指令；会话中已生效的指令沿用既有作用域。
- **AND** 用户看到一次提交；SDK 拆项本身 SHALL NOT 触发独立用户操作或将系统指令改写为用户正文。

### Requirement: 已绑定对话按新 Turn 快照应用受支持的模型配置

Host SHALL 在前一 Turn 结算后、下一 Prompt 前对照本 Turn 快照应用并核实当前 Provider 已接通的配置。仅热切模型、推理或速度时复用可用连接与原 Session。拒绝、超时、部分成功或确认不符时阻止 Prompt，返回原失败并保留原对话。Human 明确重试才重新配置；不得使用旧模型、重放消息或据其他 Provider 推定支持。普通历史归原 Provider，按 session-history 的绑定读取。

适配器 SHALL 根据目标会话的有效配置确认本次所需值。Host 以本次确认决定派发；目录可见或写请求已送达只按各自阶段记录。

#### Scenario: 已有对话切换模型并继续交流

- **WHEN** 所选 Agent 已有完成的 Turn，当前连接可用，且 Human 选择该运行时声明支持的另一模型并发送下一条消息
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

#### Scenario: 模型可选但正式会话仍使用原值

- **WHEN** 目录含模型 M，Human 选定 M，适配器在正式会话应用后取得的有效值仍为 N
- **THEN** Host SHALL 在 prompt 写出前报告配置不符并保留原输入、原会话及可重试选择。

