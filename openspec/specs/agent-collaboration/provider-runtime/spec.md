# agent-collaboration/provider-runtime Specification

## Purpose

规定已建立连接及临时资源的复用、关闭、失效和重新建立。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Session 连接状态只记录自身连接事实

Host SHALL 只按实际 Provider Session 建立、断开和失败记录连接状态。Change 阶段与 adapter 预热不决定 Session 已连接。

#### Scenario: 新 Session 尚未建立 Provider 连接

- **WHEN** Host 创建 Session，且该 Session 尚未尝试建立 Provider 连接
- **THEN** 系统 SHALL 未连接时准确返回该状态，不预填失败。

#### Scenario: 只预热 Agent adapter

- **WHEN** Host 初始化了 Agent 的 ACP 连接，但尚未为某个 Session 建立 Provider Session
- **THEN** 系统 SHALL 仅预热 adapter 不发布 Session 已连接，实际会话建立并发出 Turn 后才记。

#### Scenario: Change 终态关闭所属 Session

- **WHEN** Accept 或 Delete 停止并回收一个 Change 所属的 Session 运行连接
- **THEN** 系统 SHALL 关闭并核查后只写所属 Session 的断开，其他会话独立。

### Requirement: Session 运行资源关闭由唯一连接所有者幂等结算

Host SHALL 通过同一连接实例的唯一关闭 owner 结算所有关闭调用，包括 App 退出、Accept 及临时发现。核验受管进程组、输出与任务；macOS 按创建身份识别原资源、PID 复用和 zombie。普通 Turn 取消不自动关闭 Session。Human 强制退出应用不另设门禁；未核实的资源不能记为已关闭。不能证明已释放时保留身份、诊断与恢复入口。

适配器 SHALL 报告可用的原生关闭操作及其已知后果。Host SHALL 依据当前持有、借用或已交接的资源关系决定本次释放范围。延迟到达的旧作用域清理只处理旧作用域仍持有的占用。

#### Scenario: 同一连接经两个入口串行关闭

- **WHEN** transport 索引先关闭一个连接，随后注册表对同一实例发起关闭
- **THEN** 第二次请求 SHALL 复用同一 owner 和已经确认的结果，进程终止与必要终态提交 SHALL 不重复执行
- **AND** 未完成的读取、所属资源核验或记录提交 SHALL 继续被观察或重试

#### Scenario: 根进程已回收但输出读取仍未结束

- **WHEN** owner 已经完成直接 Child 的等待回收，但 stdout 或 stderr 读取仍在收尾
- **THEN** 关闭 SHALL 保留未完成状态并等待真实读取结果，不再对旧 PID 重新执行进程树终止
- **AND** 读取失败 SHALL 保留所属错误，不把根进程不存在改造成重复终止错误或完整关闭成功

#### Scenario: 多个释放入口并发关闭同一实例

- **WHEN** Accept、正常退役或 App 退出同时请求释放同一个连接
- **THEN** 所有请求 SHALL 汇合到同一 owner 的关闭决定，只有一个执行者推进同一实际效果
- **AND** 超时、回调、租约释放和 Drop SHALL 遵守该决定，不创建第二关闭执行者或暗中升级策略

#### Scenario: 旧关闭结果晚于新连接建立

- **WHEN** 同一逻辑 Session 已取得新连接实例，旧实例的关闭或读取回调随后返回
- **THEN** 旧结果 SHALL 只结算原实例，不能关闭新实例、删除其索引或将其投影为断开
- **AND** PID 重用 SHALL 不获得原实例的关闭权限

#### Scenario: 已完成回收而必要记录提交失败

- **WHEN** 连接的进程和所属资源已核验结束，但必要关闭记录提交失败
- **THEN** owner SHALL 保留已完成事实及原错误，并使后续重试只核验和补齐未提交部分
- **AND** SHALL NOT 重新启动连接、再次终止旧进程或把记录失败说成外部效果未发生

#### Scenario: 单个连接失败仍保留其余关闭责任

- **WHEN** 一个 Change 有多个当前或退役连接，其中一个失败或仍待关闭
- **THEN** 已证明归属且无依赖阻碍的其他连接 SHALL 仍得到关闭机会，结果 SHALL 逐项可读
- **AND** 失败实例 SHALL 保留 owner 与诊断，整个 Change 关闭 SHALL 不因此被误报完成

#### Scenario: 临时能力发现关闭遇到有效用户身份变化的子进程

- **WHEN** macOS 上临时能力发现连接结束，所属受控范围中的短命子进程改变了有效用户身份
- **THEN** 系统 SHALL 依据可核验的进程创建身份继续观察该子进程，不因有效用户身份变化本身将连接关闭报告为失败
- **AND** 资源仍运行时 SHALL 保留待关闭事实；全部关闭后置条件满足后 SHALL 完成该连接收尾，不留下仅由该身份变化造成的退出阻塞
- **AND** 发现过程 SHALL 保持不发送 Prompt、不建立 Conversation Session 的既有边界

#### Scenario: 根进程已退出但尚未回收时仍有所属资源

- **WHEN** 根进程已经退出但尚未回收，受控范围中仍有归属可核实的子资源
- **THEN** owner SHALL 保留原根进程身份依据并继续核验该范围，不把已退出但尚未回收的进程误判为身份已丢失
- **AND** 子资源结束后 SHALL 完成真实回收与其余收尾，不遗留仅由错误丢失根身份造成的永久待关闭状态

#### Scenario: 单个成员观察失败仍保留其他已确认事实

- **WHEN** 关闭时一个成员的系统观察实际失败，而同一受控范围内其他成员仍可核验
- **THEN** owner SHALL 保留原错误、已经确认的归属及其他成员的真实观察结果，并保留完成后续核验所需的身份依据
- **AND** 已证明归属且符合当前关闭授权的独立资源 SHALL 仍得到收束机会
- **AND** SHALL NOT 把该读取失败当成进程不存在、完整关闭成功或终止未知资源的权限

#### Scenario: 连续归属保留时显式重试能完成关闭

- **WHEN** 前次关闭因系统观察失败而未完成，Human 显式重试，且原连接的连续归属证据仍完整
- **THEN** 同一 owner SHALL 重新核验剩余资源，并在全部关闭后置条件满足后完成收尾
- **AND** 历史错误 SHALL 保留可追溯记录，但 SHALL NOT 在新的完整核验已经成功后单独造成永久阻塞
- **AND** 重试 SHALL NOT 重跑 Prompt、重新发现模型、重复提交已完成记录或处理后来建立的新连接

#### Scenario: 资源交接后旧草稿页面卸载

- **WHEN** 首发已接纳，草稿使用的原生绑定已交给正式 Session，随后旧页面发起清理，且该连接支持显式关闭
- **THEN** Host SHALL 按交接后的归属结清草稿占用。正式 Session 继续使用原绑定；原生关闭只由届时持有关闭权的一方在相应生命周期触发。

### Requirement: Change 专属连接优先正常关闭并保留明确强制边界

Host SHALL 优先用已协商的 session/close 正常关闭 Change 专属连接，隔离新工作并等待已有责任释放。正常期限内不发送 SIGKILL；正常尝试失败后按 Human 明确强制指令及原实例身份处理。未证明资源已释放时保留阻塞、诊断和重试依据。

#### Scenario: Provider 支持活动 Session 关闭能力

- **WHEN** 对应连接已协商 sessionCapabilities.close 且收到正常关闭请求
- **THEN** owner SHALL 使用 session/close 并按真实响应及后置条件继续连接收尾
- **AND** SHALL 保留逻辑 Session 历史，不把活动 Session 资源释放解释为历史删除或永久禁止后续普通对话

#### Scenario: Provider 未声明关闭能力

- **WHEN** 对应连接未声明 sessionCapabilities.close
- **THEN** owner SHALL 使用该 Provider 已支持的取消、EOF 或正常通知路径，不试探调用未协商方法
- **AND** 各 Provider 的预期退出结果 SHALL 独立核验，不借用其他 Provider 的信号或退出码证据

#### Scenario: 正常关闭宽限结束

- **WHEN** 正常通知已发出，但已知连接、读取任务或所属资源在观察期限内尚未结束
- **THEN** 结果 SHALL 标明具体待关闭对象和等待环节，保留原 owner，允许继续观察或明确恢复
- **AND** SHALL NOT 因期限结束、Future 丢弃或页面关闭自动强杀、声明成功或重放 Accept

#### Scenario: Human 强制处理已知剩余连接

- **WHEN** 正常尝试后 Human 对仍适用的精确剩余资源明确确认强制
- **THEN** 同一 owner SHALL 核验身份后升级处理尚未收束的部分，并有界等待和核验结果
- **AND** 已结束资源和新实例 SHALL 不被再次终止；SIGKILL 仅作为明确强制策略的末级手段，失败仍保留真实残留

#### Scenario: 根进程先退出且所属子资源仍存在

- **WHEN** 根进程已退出，启动时已建立的受控范围内仍有登记资源或持有输出的子进程
- **THEN** owner SHALL 依据既有归属继续观察或按授权关闭它们，不依赖已经消失的根 PID 重新发现全部范围
- **AND** 主进程退出 SHALL 不单独证明全部资源结束，受控进程组 SHALL 不冒称覆盖任意脱离范围的后代

#### Scenario: 缺少归属证据或尚未正常尝试即请求强制

- **WHEN** 关闭所需身份无法证明、PID 已重用，或尚无正常尝试就请求强制
- **THEN** owner SHALL 拒绝不具备条件的强制操作并保留具体原因，不以 Human 的一般 Accept 或进程名称猜测授权
- **AND** 无法确认归属 SHALL 不妨碍其他已证明归属的独立资源继续收束

### Requirement: 连接关闭诊断可关联到真实资源和阶段

关闭等待或失败 SHALL 保留原操作、Session、连接实例、实际阶段、已知进程和未完责任。诊断排除凭据及完整协议 payload。错误保留原身份与 handling_failed，缺证据的阶段保持未知。

#### Scenario: 关闭失败能够定位所属连接与阶段

- **WHEN** 某连接在协议通知、等待、资源核验、输出收束或记录提交时失败
- **THEN** 同一次失败 SHALL 能从响应、回执和进度定位到原操作、连接实例和实际阶段
- **AND** 其他层 SHALL 不通过字符串重分类为新的错误，处理失败 SHALL 不覆盖主错误

#### Scenario: 缺少历史子阶段证据

- **WHEN** 读取只有父步骤总耗时或通用错误的旧记录
- **THEN** 系统 SHALL 保留已确认的资源与阶段事实，缺失的信息保持未知，不推断耗时或捏造完整关闭证明。

### Requirement: 闲置 Session 运行资源按可恢复能力有界回收

Host SHALL 回收可恢复且闲置 30 分钟的运行资源，或回收符合条件且超出最近十个窗口的闲置资源。此数不限制所有进程。准备或执行中的 Turn、仍需原 owner 的未知结果、未完工具或 Provider 工作、依赖该连接的原生权限、历史读取及已接纳待自动派发阻止回收；单独挂起的队列项或独立持久问题不阻止。旧实例关闭不能清除新实例；维护只观察已开启的关闭，失败保留责任并允许显式重试。

#### Scenario: 到达闲置期限或保留窗口溢出

- **WHEN** 可安全恢复且没有在用工作的 Session 闲置满 30 分钟，或符合回收条件的闲置资源超过 10 个最近使用保留窗口
- **THEN** Host SHALL 在既有维护周期内选择到期或最久未使用的资源，并通过原 owner 正常关闭该精确实例
- **AND** 成功后 SHALL 能观察到专属进程、桥接监听与相关工作已结束，运行索引已释放且会话连接事实为断开，原会话身份与记录仍然存在

#### Scenario: 在用工作或恢复能力不足时保护资源

- **WHEN** 候选会话存在任一在用工作，或无法证明其原身份可通过受支持能力安全恢复
- **THEN** Host SHALL 跳过本次自动回收，保留原资源与可追溯原因
- **AND** SHALL NOT 取消工作、回答权限请求、删除暂停消息或猜测恢复能力

#### Scenario: 长时间工作结束后才开始闲置计时

- **WHEN** 一项工作持续超过闲置期限后刚刚真实结束，且没有其他在用工作
- **THEN** Host SHALL 从该最后使用结束时开始计算闲置时间，SHALL NOT 因工作开始时间已过期立即按到期条件回收
- **AND** 容量回收仍 SHALL 依照当前最近使用顺序与实际在用事实判断

#### Scenario: 新使用与闲置回收同时发生

- **WHEN** 新消息派发、历史读取或工具请求与同一实例的回收准入并发
- **THEN** 新使用 SHALL 要么先取得实际使用权并使本次回收退出，要么在回收已经接纳后等待原 owner 完整释放，再按原身份取得资源
- **AND** 关闭失败时 SHALL 向该次使用报告实际阻碍并保留其身份，SHALL NOT 并行启动第二个写入者或重放结果未知的工作

#### Scenario: 正常回收未完成或失败

- **WHEN** 正常关闭宽限结束，或进程核验、输出收束、bridge 收尾及必要事实提交中的任一步失败
- **THEN** Host SHALL 保留具体剩余责任与原错误，已经完成的步骤 SHALL 不重复执行
- **AND** SHALL NOT 将资源记为已完整回收、撤销最后 owner 或自动强杀；显式重试 SHALL 只继续原实例未完成的责任

#### Scenario: 回收一个会话不影响其他会话

- **WHEN** 同一 Agent 的多个 Session 中只有一个符合自动回收条件
- **THEN** Host SHALL 只释放该 Session 所属运行资源，其他会话的活动工作、连接与 Agent 级能力发现资源 SHALL 保持各自的所有权
- **AND** Accept 或应用退出同时处理该实例时 SHALL 汇合到同一关闭结果，不产生第二次终止

### Requirement: 会话工具通道空闲等待且可主动关闭

会话工具通道 SHALL 在没有新连接、请求或工具面变化时被动等待实际事件，SHALL NOT 为发现新连接或关闭请求进行固定短周期探测。新连接、工具面变化与关闭请求 SHALL 各自唤醒必要处理。工具请求与当前权限判定 SHALL 继续使用既有生产者及消费者，不因等待方式改变而重放请求或降低准入。

关闭 SHALL 由原 bridge owner 阻止新接纳、主动唤醒等待、关闭所属连接并接收实际工作结束结果。已经发出唤醒、取消等待或释放句柄 SHALL NOT 单独证明资源全部结束。监听失败 SHALL 保留原结构化错误并由同一 owner 收尾；失败或未完成 SHALL 进入所属连接关闭结果。

#### Scenario: 无连接事件时保持空闲

- **WHEN** bridge 保持可用但没有新连接或请求，且工具面没有变化
- **THEN** 监听 SHALL 保持被动等待，不产生固定频率的新连接探测
- **AND** 新连接到达后 SHALL 能正常接纳并沿既有路径处理工具请求，不等待人为设置的轮询间隔

#### Scenario: 无客户端时关闭或与新连接并发

- **WHEN** Host 请求关闭一个正在等待的 bridge，期间没有客户端或有新连接同时到达
- **THEN** 关闭 SHALL 主动唤醒等待；新连接 SHALL 要么在关闭前登记并被同一 owner 收尾，要么在关闭准入后被拒绝
- **AND** 关闭 SHALL 不依赖未来客户端连接才能完成，且不得遗留未登记的 socket、线程或工具请求

#### Scenario: 监听失败与后续恢复

- **WHEN** bridge 的监听或等待实际失败
- **THEN** Host SHALL 保留所属 Session 与连接实例可关联的原结构化错误，并由原 owner 收束已登记资源
- **AND** 原实例完整释放后，后续符合准入的使用 SHALL 能建立新的 bridge 并恢复原 Provider Session；未完整释放时 SHALL 不报告成功或并行替换

### Requirement: Agent 运行时预热不建立 Conversation Session

App 就绪后 Host SHALL 按当前已验证配置代次至多预热一次，以真实 home 建立一次性 Provider Session，不 prompt、不创建 Sdable Session 或写其存储。仅选择可验证无历史残留的路径，按已协商能力关闭并检查结果；真实 Turn 优先，退出时回收。

#### Scenario: 启动后预热可用 Agent

- **WHEN** 应用就绪，某 adapter 已配置且可用，且其临时 Session 关闭路径与无残留验证通过
- **THEN** Host SHALL 顺序创建并关闭该 adapter 的临时 Provider Session，且 SHALL NOT 发送 Prompt 或创建 Sdable Session/Turn/Transcript
- **AND** 预热完成或失败 SHALL NOT 改变任何 Session 的连接状态；失败只保留诊断

#### Scenario: adapter 无法证明干净清理

- **WHEN** adapter 未声明正常关闭路径，或预热后观察到 Provider 持久会话或 rollout 残留
- **THEN** Host SHALL 跳过该 adapter 的预热，并继续使用普通连接路径
- **AND** SHALL NOT 将跳过报告为 Agent 不可用、连接失败或模型能力缺失

#### Scenario: 真实 Turn 抢占预热

- **WHEN** 真实 Turn 在预热进行期间开始使用同一 adapter
- **THEN** 预热 SHALL 被取消或跳过，SHALL NOT 阻塞或延迟该 Turn
- **AND** 预热资源 SHALL 由原 owner 收束，不改变 Turn 的 Provider Session 身份

#### Scenario: 运行时 generation 变化

- **WHEN** connector、Provider 可执行文件或运行时 generation 发生变化
- **THEN** Host SHALL 在下一次就绪窗口重新预热受影响的 adapter
- **AND** 普通模型或权限选择变化 SHALL NOT 单独触发预热；既有 Session SHALL 保持原连接与身份

#### Scenario: 预热与退出并发

- **WHEN** 应用退出时预热尚未完成
- **THEN** Host SHALL 停止新的预热并回收已创建的临时 Provider Session 与进程
- **AND** 清理结果不确定 SHALL 按既有退出失败规则报告，SHALL NOT 声称已完整回收

### Requirement: 热会话沿用已确认基础发送输入

已建立 Session 的普通发送 SHALL 沿用当前连接、工作区资源和已确认配置，直到所属 owner 观察到断开、显式配置或工作区变化、实例替换或实际操作失败。系统 SHALL NOT 为每条消息重新探测环境、恢复历史或要求独立 adapter 发现连接保持存活。首次建立、实际重连与已知失效后的恢复 SHALL 沿原 owner 执行所需准备和协商，不把持久绑定表述为存活连接；该过程 SHALL 复用未失效的工作区资源，不连带重复无关发现。昂贵检查 SHALL 由实际消费或已知变化触发，SHALL NOT 新增定时扫描、文件指纹或全量探测来判断是否需要执行。

同一连接实例已确认的模型、推理强度与服务档位保持不变时，后续输入 SHALL 不重复发送等值配置请求。实际选择变化 SHALL 按协议完成必要配置；模型变化影响其他配置时 SHALL 处理其真实重置语义。新连接 SHALL 不继承旧实例的配置确认。权限意图、工具范围和执行互斥 SHALL 继续由原准入边界执行，SHALL NOT 因优化提升权限、绕过实际拒绝或盲目重放结果未知的输入。

#### Scenario: 相同配置的连续热发送

- **WHEN** 同一存活 Session 连续发送普通输入，配置和工作区依据未变化
- **THEN** 系统 SHALL 复用连接与已确认配置，不重复环境探测、Git 身份发现、历史恢复或等值 ACP 配置往返
- **AND** adapter 发现连接的独立失效 SHALL 不强迫仍可用的 Session 连接重新准备

#### Scenario: 修改模型或能力选择

- **WHEN** Human 为下一次输入修改模型、推理强度或服务档位
- **THEN** 系统 SHALL 在发送前应用实际差量及模型切换所需的重置，拒绝或不一致 SHALL 保留原输入和真实诊断
- **AND** SHALL 不把新配置写入已运行 Turn，亦不为跳过请求而忽略已知变化

#### Scenario: 连接退出后再次发送

- **WHEN** 原连接已经退出或被正常回收，Human 再次发送
- **THEN** 系统 SHALL 通过既有 owner 恢复原 Provider 身份并重新协商所需配置，恢复失败 SHALL 保留输入与错误
- **AND** SHALL 不建立替代会话掩盖恢复失败，不复用旧实例的能力或权限确认

#### Scenario: 热路径实际操作失败

- **WHEN** 未被事前探测的外部变化使配置操作、资源访问或实际投递失败
- **THEN** 所属操作 SHALL 报告实际失败，保留持久输入和已发生的事实
- **AND** 是否允许后续派发或人工恢复 SHALL 沿既有队列与 Turn 语义决定；结果未知 SHALL 不自动重发

#### Scenario: 全局讨论不承担 Change 执行准备

- **WHEN** Human 在未绑定 Change 的 Project 讨论发送普通输入
- **THEN** 系统 SHALL 直接使用 Project 登记工作区及已有资源，不取得无关 Attempt、不验证 Change 执行工作区，也不为普通发送读取执行分支或 dirty 状态
- **AND** 用户明确关联的 Change 摘要 SHALL 按原任务范围读取；实际获授权的 Git 操作仍 SHALL 在操作边界使用所需当前状态与原生权限

#### Scenario: 同工作区的新会话与重连

- **WHEN** 同一运行期另一 Session 或恢复的连接使用尚未被 owner 失效的同一工作区资源
- **THEN** 系统 SHALL 复用已解析资源，不重新进行 Git 身份发现；新连接仍 SHALL 完成自身所需的协议和权限协商
- **AND** Project 工作区为 linked worktree 时 SHALL 保留完整必要 Git 目录范围，不因会话为全局讨论而省略

#### Scenario: 执行工作区实际变化后消费

- **WHEN** 绑定 Change 的实际工作区被所属 owner 切换或原资源已失效，随后输入需要执行
- **THEN** 系统 SHALL 取得当前实际目录对应的资源，不复用原目录权限，不预先扫描其他工作区
- **AND** 本轮消费以外的全局讨论资源 SHALL 不因无关 Change 变化而失效
