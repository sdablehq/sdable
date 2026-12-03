## ADDED Requirements

### Requirement: ACP 历史读取独立于 Turn 执行
Session 历史读取 SHALL 独立于所属 Change 的当前阶段与执行工作区存续；Host SHALL NOT 仅因 Change 阶段变化或原执行目录不存在而拒绝历史读取。Host SHALL 按当前实际协商能力及公共历史读取契约读取原 Provider Session：已实现的分页模式 SHALL 只读请求范围，明确完整回放模式 SHALL 在 load 前注册同 Session 更新接收器、依序接收并在成功且验证完成后发布；已选模式失败 SHALL NOT 自动切换。仅 resume 时 SHALL 明确可继续但没有历史。恢复缺失、失败、工作区不匹配或身份不可证明时 SHALL 如实返回不可用，不新建替代 Provider Session、不注入本地 Transcript。新业务 Operation 仍可从治理权威建立新 Session，但 SHALL NOT 冒称恢复旧对话。

#### Scenario: 历史先于 load 响应到达
- **WHEN** Agent 在 load 响应前发送用户、助手、工具和压缩更新
- **THEN** Host SHALL 保留其实际顺序与已支持的展示语义，成功返回后一次发布同会话快照
- **AND** SHALL NOT 丢消息、重复提示词、创建 Turn 或按位置联配本地 Turn

#### Scenario: 重放的未完成活动不冒称取消
- **WHEN** Agent 历史重放包含没有可证明终态的工具、思考或压缩活动
- **THEN** Host SHALL 将该活动标为 incomplete 并保留已观察的诊断；界面 SHALL 将其作为历史活动事实保留在可展开详情中，SHALL NOT 仅凭该状态添加未完成、失败或当前阻塞标记
- **AND** 界面 SHALL NOT 仅凭 incomplete 或 Turn 中断标记宣称 Human 已取消；只有独立且明确的取消事实 MAY 显示为取消，当前工作阻塞 SHALL 由既有 Turn、交互、队列与执行事实独立投影

#### Scenario: 同时打开和分页
- **WHEN** 同一 Session 被并发打开、子详情刷新或请求更早历史
- **THEN** Host SHALL 合并同一适用范围的恢复请求，分页模式按原生边界发布窗口，完整回放模式从同一已验证内存快照提供展示分页；冲突读取 SHALL 沿同一 Session owner 串行
- **AND** 游标 SHALL 绑定快照代次；旧会话、旧代次的结果 SHALL NOT 覆盖当前展示或改写 Core 读取位置

#### Scenario: 重试取得新历史快照
- **WHEN** Human 显式重试或 Provider 绑定变化后，Host 成功发布新代次的 Agent 历史快照
- **THEN** Host SHALL 在分页响应中明确给出快照代次，界面 SHALL 用新快照替换旧代次回放，不得按事件 ID 合并成重复或混合的对话
- **AND** 同代次已翻页内容 SHALL 保留；加载期间接纳的实时消息 SHALL 仅在能证明归属当前 Provider Session 且未包含于新快照时保留，失败或不可用 SHALL 不虚构正文

#### Scenario: 结算回执与历史读取交错
- **WHEN** 同一 Provider 路由的完整历史仍在读取，而 Turn 结算或幂等回执先投影当前 Host 缓存与独立治理记录
- **THEN** 界面 SHALL 按 Provider 路由与历史快照代次接纳结果，SHALL NOT 仅因回执到达而永久丢弃仍适用的较新历史读取
- **AND** 回执未包含普通正文 SHALL NOT 取消已有历史读取；后续历史成功后 SHALL 显示正文，失败 SHALL 提供明确诊断和重试
- **AND** 迟到的旧快照 SHALL NOT 覆盖新快照，同代次旧读取 SHALL NOT 覆盖已接纳的新消息或更新；Session 或 Provider 路由变化后的结果 SHALL NOT 进入新会话

#### Scenario: 由已保存的展示锚点恢复助手身份
- **WHEN** 完整 Provider 历史中出现 Core 已保存交互事实所引用的 Part 身份
- **THEN** Host SHALL 在原 Session 内校验该交互所属 Turn、助手锚点及 Part 的唯一对应关系；仅无歧义的对应 SHALL 保留原 Core 助手事件身份，供展示关联使用
- **AND** 合成的默认 Part ID、缺失身份、重复命中或冲突对应 SHALL NOT 被提升为已验证身份；普通正文仍按 Provider 回放顺序可读，治理记录保持独立可读
- **AND** 输入 frame 只证明其用户事件，SHALL NOT 单凭随后消息的位置、相似文本或 Turn 结束推断助手身份；该关联 SHALL NOT 新建 Turn、补写正文或改变确认和执行权限

#### Scenario: 分页与重试保持已验证身份
- **WHEN** 已验证的历史快照分页、重复读取或通过显式重试重新生成
- **THEN** Host SHALL 按公共历史读取契约，在分页模式验证实际范围后发布页面，在明确完整回放模式验证完整快照后提供展示分页；已验证用户和助手身份 SHALL 保持一致，未验证消息 SHALL 继续使用所属缓存代次内身份
- **AND** 无效输入 frame 引发的读取失败 SHALL 保持既有失败与重试语义，不发布部分验证的替换快照

#### Scenario: 仅 resume 或恢复不可用
- **WHEN** Agent 只能 resume、未声明恢复能力、load 失败或绑定工作区失配
- **THEN** 界面 SHALL 区分无历史可继续与不可用及实际原因，暂时失败提供明确重试
- **AND** 后台轮询 SHALL NOT 循环重连，历史缺失 SHALL NOT 伪装成完整空会话
- **AND** 存在已派发、结果未知、Agent 输出锚点或无法证明未派发的 legacy 历史，而 Provider Session ID/工作区缺失或只有部分绑定时，浏览 SHALL 报不可用，Turn SHALL 拒绝以 session/new 代替恢复
- **AND** 仅有可证明未派发且身份写入前的首轮已知失败时，MAY 重试首次建立；不得凭错误文案猜测执行是否发生

#### Scenario: 执行工作区回收后读取原 Agent 历史
- **WHEN** 已有 Session 保留原 Provider 绑定，其执行工作区已回收，Human 打开该 Session 历史
- **THEN** Host SHALL 使用原 Provider Session ID 与原工作区地址请求 Agent 历史，不以所属 Change 阶段或本地目录已回收为由提前拒绝只读恢复
- **AND** SHALL NOT 新建替代 Session、改绑到 Project 工作区或重建已回收目录；支持恢复的 Agent 返回的普通正文 SHALL 保持可读

#### Scenario: 历史工具和许可保持被动
- **WHEN** load 或 resume 期间收到 tool_call、Permission 或 MCP 执行请求
- **THEN** 通知 MAY 投影已有工具内容，执行请求 SHALL 被拒绝且不触发 Human 审批或业务 handler
- **AND** 重放 SHALL NOT 登记自动审批 key、产生 Action、改变 Definition 或再次执行工具
- **AND** MCP 工具目录查询 SHALL 保持只读发现，不因执行禁令隐藏当前已注册工具

#### Scenario: 首次 prompt 前保存 Provider 身份
- **WHEN** new/load 已取得 Provider Session ID 且当前 Turn 尚未派发 prompt
- **THEN** Host SHALL 先将该身份和可信工作区持久到原 Session
- **AND** 保存失败 SHALL 阻止 prompt；首次 Turn 失败或应用重启 SHALL NOT 丢失已提交的恢复身份

## MODIFIED Requirements

### Requirement: Agent Turn 和权限请求按 Session 隔离

系统 SHALL 允许没有父子关系的 Session 各自拥有独立的活跃 Turn、停止准入、错误结算和权限请求。一个根 Session 的活动 SHALL NOT 阻止另一个符合条件的独立根 Session 启动或操作。父会话整体停止 SHALL 覆盖其活动子运行；子许可仍归属原子 Session/Turn，但 SHALL 在父会话交互入口呈现并返回原请求。主区域 SHALL 只展示显式选择的 Session 或 New Discussion Draft，后台 Session 的事件、权限请求、ActionExecution 或完成状态 SHALL NOT 切换或覆盖该选择。

#### Scenario: 两个 Session 同时执行

- **WHEN** 一个 Session 正在运行 Turn，而 Human 在另一个与其无父子关系且符合条件的 Session 启动 Turn
- **THEN** 两个 Session SHALL 各自保持独立的活跃状态和结算路径
- **AND** 停止、归档和发送准入 SHALL 只检查目标根 Session 及其明确持有的子关系，不影响其他独立根 Session
- **AND** 一个 Session 等待历史读取时 SHALL NOT 持有阻塞其他 Session 接纳或结清的全局 Turn 锁

#### Scenario: 后台 Session 请求权限或完成

- **WHEN** 非当前可见 Session 请求权限、建立完成或结算 Turn
- **THEN** 权限请求和运行结果 SHALL 保留在来源 Session；子来源请求 SHALL 由其父交互入口呈现，不改变原请求的执行归属
- **AND** 当前可见 Discussion 的 Transcript、错误和选择 SHALL NOT 被后台事件或 ActionExecution 替换

#### Scenario: 启动回执仍在等待当前 Turn

- **WHEN** Approve & Run 或 Resume 已使 Change 进入 Running 并建立普通 Session 的活跃 Turn，但启动命令仍在等待该 Turn 结算
- **THEN** 界面 SHALL 从 Running 与非终态 Turn 投影可用的 Stop，而 SHALL NOT 让先前的本地启动 pending 状态继续禁用该控制
- **AND** Human SHALL 能关闭仍在进行的启动 ActionExecution 进度展示；关闭只影响展示，SHALL NOT 取消、结算或改写 ActionExecution 与 Turn
- **AND** needs-input ActionExecution SHALL 保持可见，直至 Human 完成所需输入或该执行结算

#### Scenario: Human 打开 Change Discussion

- **WHEN** Human 从 Change Detail 打开 Discussion
- **THEN** 系统 SHALL 恢复仍属于该 Change 的显式选择，或选择该 Change 最近建立的非归档 Session
- **AND** 不存在 Session 时 SHALL 展示零 Session 的 New Discussion Draft，不得展示空白 Established Chat

#### Scenario: 同一 Session 重复提交

- **WHEN** 同一 Session 已有非终态 Turn claim，且另一个发送请求到达
- **THEN** Conversation Store SHALL 原子拒绝第二个活跃 Turn
- **AND** 进程重启、窗口重建或 UI 事件丢失 SHALL NOT 绕过该约束

#### Scenario: 一个 Session 提交持久修改

- **WHEN** Host 提交一个 Session 的输入接纳、Turn、治理记录、归档、删除或读取锚点修改
- **THEN** Core SHALL 在一个事务中仅增加、更新或删除该命令改变的关系行
- **AND** SHALL NOT 删除并重建无关 Session 的关系行或通过完整内存快照覆盖并发成立的事实

#### Scenario: Human 分页读取 Transcript

- **WHEN** Chat 请求一个 Session 的最新 Agent 历史或使用上一页返回的不透明 cursor 请求更早历史
- **THEN** Host SHALL 从同一会话缓存代次返回有界历史页，并明确是否仍有更早内容；Core 治理读取序号独立返回
- **AND** 并发追加 SHALL NOT 改变同代次更早页含义，旧代次游标 SHALL 被明确拒绝；Provider 显示顺序 SHALL NOT 改写 Core 已读位置

#### Scenario: 子许可在父入口呈现且回答原请求

- **WHEN** 后台子 Session 产生有效待处理许可，Human 在父会话回答
- **THEN** Host SHALL 校验父子关系及原子 Turn 请求身份，并将回答仅交付给原执行
- **AND** 当前页面选择 SHALL 不被后台事件切换；父或子停止后迟到回答 SHALL 被拒绝

### Requirement: 消息事件分别记录来源与行为类型

本 Requirement 中普通正文与展示字段的保留范围 SHALL 遵守 Agent 正文所有权：实时与 Agent 实际重放可见，SHALL NOT 由 Core 保存完整正文。Core SHALL 仅保存来源锚点、必要治理事实及尚未结清的输入；明确结清后清理队列正文，已知同身份重试以原指纹校验。

系统 SHALL 在 SessionEvent 的可选 source 中保存 composer 或 sdable 来源。source SHALL 仅表达输入入口来源，不改变 kind、权限、Definition 确认或 Accept。普通输入和用户编辑后的输入 SHALL 为 composer；SDable 生成的方案请求、Definition 确认与修改意见、执行与继续执行、Evidence Review 请求及交互回答历史 SHALL 为 sdable。所有这些入口 SHALL 使用同一 Transcript 来源字段。

#### Scenario: 产品入口生成讨论请求
- **WHEN** Human 点击完善方案
- **THEN** 首条 userMessage SHALL 在实时投影中携带 sdable 来源并显示特殊气泡，Core SHALL 保留来源锚点；Agent 历史无可证明关联时 SHALL NOT 猜测来源
- **AND** 该来源 SHALL NOT 将讨论提升为执行命令

#### Scenario: 其他产品生成入口
- **WHEN** Definition 确认与修改意见、执行或继续执行、Evidence Review 或交互回答产生消息
- **THEN** Host SHALL 保存 sdable 来源；固定任务 SHALL 使用品牌预设展示，交互响应 SHALL 使用普通浅青色输入表面
- **AND** 原有精确确认和执行资格校验 SHALL 保持不变

#### Scenario: 普通输入和用户编辑
- **WHEN** Human 从 Composer 输入相同文字，或编辑既有消息重发
- **THEN** 新输入 SHALL 为 composer 并显示普通气泡；被替换的历史 SHALL 保留原来源

#### Scenario: 持久恢复和失败
- **WHEN** 已接纳 Turn 失败、Session 重载、历史分页或替换分支被读取
- **THEN** 已持久来源 SHALL 保持；重放相同 Turn ID 时不同来源 SHALL 被视为不同输入而拒绝
- **AND** 接纳前失败 SHALL NOT 伪造持久消息

#### Scenario: 旧数据来源未知
- **WHEN** 升级既有 Conversation Store
- **THEN** 明确为 humanCommand 或 systemNotice 的旧消息 SHALL 迁移为 sdable 来源
- **AND** 其他未知旧消息 SHALL 保持无来源，不通过固定文案猜测或回填按钮来源

### Requirement: 内置消息按同一准入规则投递

所有内置按钮或 Host 生成的 Session 消息 SHALL 复用公共投递入口及既有预设标题、正文和来源封装；入口 SHALL 在 Turn 准入前统一校验，直接提交、队列派发与内部委派 SHALL NOT 绕过。业务 owner SHALL 在投递前完成各自权限和业务资格校验。

#### Scenario: 内置消息共用投递与展示封装
- **WHEN** 讨论、Definition 修改、执行、Evidence Review、交互处理后继续或内部委派生成下一条 Session 输入
- **THEN** 系统 SHALL 在同一公共入口校验 kind、source 与非空预设标题，并由同一展示封装产生历史消息及 Provider 输入展示信息
- **AND** Human 的普通 Composer 输入 SHALL 保持 composer 来源；内置 Human 发起请求 SHALL 为 sdable，Agent 委派 SHALL 保留 delegated 与真实 actor
- **AND** SDable 预设消息 SHALL 使用既有 icon、标题及可展开正文；交互答案本身 SHALL 保留原交互结果和响应展示语义，不因继续请求生成而重复写入或变成执行授权

#### Scenario: 交互继续消息在入队与准入之间保持来源
- **WHEN** Human 对已处理的 Questions、Form、URL、Definition Revision 或 Human blocker 请求继续，目标 Session 空闲或繁忙
- **THEN** 系统 SHALL 在同一 Session 原子提交中先绑定该交互的稳定继续身份，再让队列发布消息；队列与 Turn 准入 SHALL 从该持久关联读取同一 sdable 来源
- **AND** 系统 SHALL 通过公共预设消息封装传递“处理交互并继续”标题及完整请求正文；重复请求 SHALL 复用原继续身份，不重复处理答案或派发

#### Scenario: 普通交互接续不构成新的授权
- **WHEN** Human 处理并继续普通问题、表单或 URL 请求
- **THEN** Agent SHALL 在来源 Session 收到该请求的真实内容与答案，用户界面 SHALL 在原交互锚点保留结果详情，并在队列实际派发后按普通用户输入展示等价正文；本次接续只继续对话
- **AND** 系统 SHALL NOT 因答案为同意、工具成功或 source=sdable 推导 Definition 确认、Human Accept 或恢复已停止工作的权限

### Requirement: 预设任务与交互响应按消息语义呈现

展示 SHALL 在来源事实之外区分预设任务与 Human 交互响应，SHALL NOT 仅因 source 为 sdable 就把交互响应展示为预设命令，也 SHALL NOT 匹配正文、翻译、Session 位置或 Agent 类型来猜测语义。

#### Scenario: 预设任务在统一矩形内展示品牌与标题
- **WHEN** 渲染 SDable 生成的固定任务消息，包括完善方案、Definition 确认或调整、执行或继续执行及 Evidence Review
- **THEN** 消息 SHALL 使用一个浅青色矩形区域，SDable icon 与明确动作标题 SHALL 共同位于容器左上方，正文 SHALL 在标题下方使用相同容器宽度和统一内边距
- **AND** 长标题 SHALL 自然换行，图标 SHALL 对齐首行且不挤压文字；SHALL NOT 保留独立圆形图标座、连接桥、标题与正文分别定宽或右对齐的旧表面
- **AND** 普通 Composer 输入与 Human 交互响应 SHALL NOT 显示预设任务的 icon 与 title

#### Scenario: 发送气泡统一浅青色并限制宽度
- **WHEN** 显示普通 Composer 输入、SDable 预设任务或 Human 交互响应
- **THEN** 三者 SHALL 使用同一主题适配的 SDable 浅青色输入表面，并保留在发送侧；内部文字 SHALL 左对齐，短内容 SHALL 自然收窄，长内容 SHALL 受同一阅读宽度上限约束
- **AND** 长文本、代码与答案 SHALL NOT 撑破阅读区域；明暗主题及用户字号变化 SHALL 保持可读
- **AND** 该输入表面规则 SHALL NOT 为 Assistant 正文、工具活动或能力输出引入新的底色或来源语义

#### Scenario: 预设正文在同一矩形内展开
- **WHEN** Human 展开或收起含完整任务的预设消息
- **THEN** 标题与正文 SHALL 保持同一容器的对齐和宽度规则，内容 SHALL 在标题下方展开，不拼接独立表面
- **AND** 标题整体 SHALL 可点击并通过轻微 hover/focus 反馈指示交互，SHALL 不显示 Chevron 或额外的展开/收起文案；按钮 SHALL 提供展开状态和键盘操作
- **AND** 展开动效 SHALL 尊重减少动态效果偏好；收起正文 SHALL 不被辅助技术读取或接受焦点，不重复渲染一份测量内容

### Requirement: Session 独立拥有普通消息队列
系统 SHALL 在 Session 内持久记录待发送消息及输入配置，统一处理普通对话与 Change 新意见。入队与后续派发 SHALL NOT 依据 Change 阶段、工具调用、导航或页面挂载。队列 SHALL 复用普通 Turn 准入；Change 的停止历史与创建阶段 SHALL NOT 阻止连接或普通消息，SHALL NOT 产生 Definition 确认、Accept 或恢复 Change 自动执行的授权。

本 Requirement 中普通正文与展示字段的保留范围 SHALL 遵守 Agent 正文所有权：实时与 Agent 实际重放可见，SHALL NOT 由 Core 保存完整正文。Core SHALL 仅保存来源锚点、必要治理事实及尚未结清的输入；明确结清后清理队列正文，已知同身份重试以原指纹校验。

#### Scenario: 空闲 Session 收到消息
- **WHEN** Session 没有活动 Turn、没有暂停保留的待发送消息且 Human 发送普通消息
- **THEN** 系统 SHALL 持久接纳并直接启动下一 Turn，不进入无消费者意见列表

#### Scenario: 运行中连续发送
- **WHEN** Session 有活动 Turn 且 Human 发送多条消息
- **THEN** 消息 SHALL 按接纳顺序显示于输入框上方，前一 Turn 正常结算后顺序自动启动后续 Turn
- **AND** 每条消息 SHALL 只派发一次，不受导航和同 Session 多个调用方影响

#### Scenario: 编辑或删除排队消息
- **WHEN** Human 编辑或删除尚未派发的消息
- **THEN** Session SHALL 使用版本检查持久移除目标消息并保持其余消息顺序；编辑 SHALL 在撤回成功后将原文与图片交给主 Composer，重新发送按新消息接纳；已开始派发的消息 SHALL 拒绝修改

#### Scenario: 暂停、失败与重启
- **WHEN** Human 暂停、Turn 失败或 Host 重启
- **THEN** 尚未派发消息 SHALL 保留，自动续发 SHALL 停止，只有 Human 明确继续才恢复；Human 新发送消息 SHALL 独立开始新的 Turn 或进入可调度队列，不恢复暂停旧消息、不被旧队列永久挡住
- **AND** 未知派发结果 SHALL 对账原 Turn 身份，不自动重放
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

#### Scenario: Turn 失败后继续队列

- **WHEN** 一个已派发 Turn 以 Failed 终态结算，且队列未被暂停
- **THEN** 统一 dispatcher SHALL 继续启动下一条 Pending 消息
- **AND** 该失败 Turn SHALL NOT 被重放；只有 Interrupted 或 Unknown/Uncertain 结果 SHALL 停止自动续发

#### Scenario: 派发准入失败与重试

- **WHEN** 队列头消息的派发或 Turn 准入失败，且该 Turn 尚未被建立
- **THEN** 消息 SHALL 保持 Pending；Host SHALL 按 10 秒退避重试，最多 3 次，其他 Session SHALL 继续派发
- **AND** 第 3 次失败后 Session 队列 SHALL 暂停并保留真实失败原因，Human 明确恢复后 SHALL 重置重试计数
- **AND** Turn 已建立后的执行失败 SHALL NOT 计入该重试计数，并按「Turn 失败后继续队列」处理

### Requirement: Agent Turn 提交具有稳定且可判冲突的身份

Renderer SHALL 在提交前分配唯一 canonical Turn ID，Host SHALL 在 Provider dispatch 前将该 ID、精确输入指纹、Human intent 与 Turn claim 原子持久化。Provider 与界面 SHALL NOT 创建可竞争的提交身份或自动重放 outcome unknown 的 Turn。

#### Scenario: IPC 响应丢失后重试同一提交

- **WHEN** 一个 Turn 已持久结算，但 Renderer 未收到响应并以相同 Turn ID 与相同输入再次提交
- **THEN** Core SHALL 返回既有 Turn、Session 与独立治理记录；Host SHALL 返回当前缓存或 Agent 实际重放的正文及明确历史状态
- **AND** Host SHALL NOT 再次调用 Provider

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
- **THEN** Renderer SHALL 分配新的 Turn ID 并建立新的 Turn
- **AND** 系统 SHALL 保留旧 unknown Turn 及其诊断；已观察正文仅在当前 Host 缓存或 Agent 能实际重放时可见，不得把新执行伪装成旧 Turn 的继续
