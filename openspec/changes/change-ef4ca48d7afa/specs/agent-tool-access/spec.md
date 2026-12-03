## MODIFIED Requirements

### Requirement: Host 统一承接有界交互请求
系统 SHALL 以同一个持久来源 Session 交互生命周期承接既有选择题、结构化表单和 URL 请求。请求 SHALL 在展示和提交返回前持久保存，交互结果 SHALL 在投递前保存为原交互的讨论记录，SHALL NOT 构成 Definition 确认、执行授权或 Accept。

#### Scenario: 既有选择题迁移
- **WHEN** Agent 调用 sdable_request_user_input
- **THEN** questions 与答案按 question id 的语义 SHALL 保持；提交 SHALL 立即返回持久 interactionId，answers/未答结果 SHALL 经有效工具或消息边界投递，使用统一持久交互生命周期和共享 Schema

#### Scenario: 表单返回结构化回答
- **WHEN** Agent 提交合法的有界平面 requestedSchema，Human 填写并提交
- **THEN** Host 校验字段类型、必填、枚举和边界并返回 action=accept 与 content
- **AND** 无效 schema 或回答 SHALL 被拒绝，失败回答不消耗待处理请求

#### Scenario: URL 交互保留外部边界
- **WHEN** Agent 请求 Human 查看一个 HTTPS 页面
- **THEN** UI 展示真实 URL 并由 Human 自行打开，Host 返回 accept、decline 或 cancel
- **AND** accept SHALL 仅表示 Human 回应，不证明登录、授权或远端操作已完成

#### Scenario: 取消与失效拒绝迟到结果
- **WHEN** Human ignore、Turn 停止或执行连接丢失
- **THEN** 普通异步问题的关闭、跳过与 Escape SHALL 仅收起本地面板，保留未答请求和重新打开入口，不提交答案或产生用户输入；持久异步问题 SHALL 在原 Turn 完成、失败、中断及 Host 重启后保留可答；原生等待请求 SHALL 在原 Turn 结束或取消时清理并拒绝迟到回应；原生权限随原执行过期，跨 Session 或冲突响应 SHALL 被拒绝，相同幂等响应 SHALL 返回既有结果

#### Scenario: 界面恢复与保存失败
- **WHEN** Human 切换 Session 或重新挂载界面，或回答持久化失败
- **THEN** 仍有效的待答请求与已接纳结果 SHALL 从 Host 恢复，持久问题失败提交可以重试，不重复业务动作；内存中已丢失的历史请求 SHALL 不伪称恢复

#### Scenario: 既有权限请求迁移
- **WHEN** ACP 或既有 Preview 操作需要 Human 决定本次许可
- **THEN** Host SHALL 通过原执行有界等待返回 accept、decline 或 cancel，并在执行结束时过期，不转 deferred blocker，并保留原执行方的准入检查
- **AND** 系统 SHALL 删除旧全局权限事件缓存和旧响应命令，不以通用表单创建权限

#### Scenario: 交互从输入区延伸
- **WHEN** 当前活动 Turn 存在一个或多个选择题、表单、URL 或操作许可请求
- **THEN** 界面 SHALL 在 Chat 底部共享交互区域逐条上下叠加且全部展开 modal，不提供仅处理；选择题 SHALL 使用包含选项、自定义输入和提交操作的一体面板，普通 Composer SHALL 保持挂载并保留草稿；SHALL NOT 打开全局模态遮罩；原生许可 SHALL 保留原执行作用域
- **AND** 聊天记录和 Session 导航 SHALL 保持可用，问题内容超出可用高度时 SHALL 在面板内滚动

#### Scenario: 回答后恢复输入草稿
- **WHEN** 请求回答成功、本地收起或原生等待请求过期
- **THEN** Composer SHALL 恢复原草稿与附件，不因面板切换重新初始化输入状态
- **AND** 保存失败 SHALL 保留面板及已填答案供重试，切换 Session SHALL NOT 自动回答
- **AND** 异步面板内 Escape SHALL 仅收起，不保存未答结果；原生面板取消 SHALL 回应原请求；焦点 SHALL 可离开面板，不捕获页面其他位置的 Escape

#### Scenario: 回答出现在同轮原始位置
- **WHEN** Human 回答进行中 Turn 的选择题、表单、URL 或操作许可请求，Agent 随后继续输出
- **THEN** Host SHALL 在持久回答记录上保存当时最后一个已观察 Provider Part 的展示锚点；Timeline SHALL 在该原交互锚点保存可点击查看的处理结果，并从该处继续展示同轮后续 Part；SHALL NOT 另生成独立回答气泡
- **AND** 重载历史 SHALL 复现相同次序；锚点对应的 Assistant Part 暂不可用时 SHALL 从同一持久交互详情保留结果读取，不生成无定位结果气泡，不得丢失答案或推断新 Turn

#### Scenario: 普通会话拒绝工作流阻塞
- **WHEN** 未绑定 Change 的普通 Session 声明 deferred 工作流阻塞
- **THEN** Host SHALL 拒绝且不写入请求
- **AND** 未声明阻塞的选择题 SHALL 提供「跳过」和「发送」，跳过 SHALL 仅收起，发送 SHALL 自动投递到来源 Session 当前 Turn 或启动后续 Turn，无「保存 / 保存并继续」分叉

### Requirement: 通用用户输入工具向普通 Chat 提供选项交互

系统 SHALL 在所有普通 Chat 的 Session 工具集中提供 `sdable_request_user_input`，由 Agent 根据缺失信息、偏好或决策需要自行选择使用时机，SHALL NOT 限定在新增 Change、方案生成或预置业务场景。独立只读 Evidence Review SHALL 不获得该交互工具。工具 SHALL 接受 1–3 个问题，每题包含唯一 id、简短 header、question 和 2–3 个非空 label 选项；description 仅在选项名称不足以说明取舍时提供。UI SHALL 自动提供自定义回答。系统 SHALL 采用一套通用选项 输入区选择面板，简单/完整方案也使用该表单样式，SHALL 删除手动总结入口及场景专用消息解析或触发路径。

Host SessionController SHALL 从真实 Session 绑定稳定请求身份并持久保存后立即返回 interactionId，回答按问题 id 持久保存并在有效工具/消息边界投递；Agent SHALL 使用答案继续当前任务，SHALL NOT 要求 Human 再输入一遍。UI SHALL 只投影当前 Session 的 Host 请求，不以本地状态制造答案。用户提交前 SHALL 无默认答案，关闭和跳过 SHALL 不产生答案；工具 SHALL 不替代专用 Definition 确认、Human Accept 或执行权限。每个 Session SHALL 允许顺序或并发提出多个持久请求，不同 Session SHALL 相互隔离；普通异步 Modal SHALL 由来源 Session 的持久记录决定有效期，原 Turn 仅提供来源关联。

#### Scenario: Agent 在不同讨论场景发起选择

- **WHEN** Agent 在 Changes、Specs、Principles、Guide 或 Settings 普通 Chat 需要选项输入
- **THEN** 同一个工具 SHALL 接受合法问题，当前 Session 的 输入区选择面板 SHALL 展示选项与自定义回答
- **AND** 工具 SHALL 不要求 plan 类型、业务场景、Session ID 或 Turn ID 等可派生参数

#### Scenario: 自定义回答在选项列表原地输入

- **WHEN** Human 在通用选项面板中选择自定义回答
- **THEN** 该选项 SHALL 直接提供可聚焦的文字输入，无需先选择再转到下方输入框；聚焦或输入 SHALL 将当前题切换为自定义回答
- **AND** 切回预置选项 SHALL 返回该选项的 label，未提交的自定义草稿 SHALL 保留供再次编辑；空白自定义回答 SHALL 不可提交

#### Scenario: 简明选项不强制附属说明

- **WHEN** Agent 提供只有 label 的选项
- **THEN** 工具 SHALL 接受该请求，UI SHALL 只展示选项名称且不预留说明行
- **AND** Agent 提供非空 description 时 UI SHALL 展示该说明；两种选项 SHALL 使用相同的选择、回答和取消语义

#### Scenario: 回答后在同一工具调用继续

仅保留既有 Scenario 地址；回答按下述有效边界接收，不要求原 tool call 保持等待。

- **WHEN** Human 选择每题一个选项或自定义答案并提交
- **THEN** Host SHALL 先保存问题与答案为普通讨论历史，再在真实有效工具或消息边界投递按 question id 组织的答案并保留真实投递事实，不推断 Agent 消费
- **AND** 普通异步回答 SHALL 通过来源 Session 的统一消息输入发送：有可接收的当前 Turn 时 steering，否则进入统一队列启动后续 Turn；SHALL 不复活原 Turn、不附带 Composer 草稿或赋予治理授权；专用业务 blocker 仍沿所属接续准入

#### Scenario: 取消与停止

- **WHEN** Human 取消 输入区选择面板 或按 Escape
- **THEN** 系统 SHALL 仅收起普通异步问题并允许重新打开，不提交未答结果或默认答案
- **AND** Stop、断开导致 Turn 结算或 Turn 正常结束 SHALL 保留未答普通异步 Modal；原生权限 SHALL 随原执行过期，SHALL 不因无人回答而自动选择

#### Scenario: 无效回答与失败恢复

- **WHEN** 回答缺失、属于另一 Session、含未知 question id 或持久化失败
- **THEN** Host SHALL 拒绝且不返回成功答案；仍有效的请求 SHALL 保留，UI SHALL 保留选择及错误供重试
- **AND** 相同身份相同答案重试 SHALL 返回既有结果且不重复发送，不同冲突答案 SHALL 拒绝

#### Scenario: Session 切换与界面恢复

- **WHEN** Human 切换 Session 或重载界面
- **THEN** UI SHALL 从 Host 重新读取该 Session 的待回答请求，不串用其他 Session 的问题或异步回调
- **AND** Host 重启后既有 Turn SHALL 沿既有中断恢复处理，已接纳答案 SHALL 可回读，未答持久问题 SHALL 可重新回答，已过期原生等待 SHALL 不恢复；SHALL 不恢复已消失的工具等待或推断答案

### Requirement: 持久交互由稳定身份和真实来源会话拥有

通用输入、选择、确认和 deferred blocker SHALL 使用统一交互 Schema、校验及持久记录。每条记录 SHALL 有稳定 interactionId、Host 从真实调用者上下文派生的 sourceSessionId、类型、内容、必要业务对象引用和处理结果。普通异步问题及其结果 SHALL 归来源 Session 持久记录拥有，不依赖原 Turn 存活；原生等待请求由原执行拥有；receipt 创建者不得冒充实际提出者。Change 聚合与各 Session SHALL 读取同一记录，多 Session 可独立提出并逐条处理。

#### Scenario: 多来源交互独立保存

- **WHEN** 两个 Session 连续或并发提出多个交互
- **THEN** 每条 SHALL 在返回和展示前持久保存，稳定来源 SHALL 为实际调用 Session；读取 Change 或任一 Session SHALL 不复制或覆盖记录

#### Scenario: 提交立即返回且可重复提交

- **WHEN** Agent 顺序提交多个问题或重试同一提交
- **THEN** 合法提交 SHALL 立即返回持久身份，让 Agent 独立工作、自行解决或结束 Turn，不等待 Human 或依赖 Provider 并行 toolcall；幂等重试 SHALL 不新增交互；Host SHALL 优先复用既有 tool call/command 身份，SHALL NOT 要求 Agent 重填可推导身份

#### Scenario: 回答校验与并发冲突

- **WHEN** Human 提交无效回答、重复相同回答或不同并发回答
- **THEN** 统一 Schema SHALL 拒绝无效回答并保留可重试请求；同一有效提交 SHALL 幂等，不同冲突 SHALL 拒绝且不覆盖首个 Human 结果

#### Scenario: ignore 与撤回保留不同事实

- **WHEN** Human ignore 或 Agent 撤回自己尚未处理的请求
- **THEN** 普通异步问题 ignore SHALL 仅收起 UI 且保留可答；专用业务 ignore SHALL 保留原事实语义；撤回 SHALL 只允许真实提出者且未处理请求，均不得伪造 No、答案或覆盖 Human 答案

#### Scenario: 持久结果投递与消费分开

- **WHEN** 保存回答与 Turn 结束并发或连接断开
- **THEN** Host SHALL 保留入库、在真实有效工具或消息边界投递、Agent 消费的各自事实；恢复 SHALL 不丢失或重复交付，不把入库或投递冒称已消费；无法证明已使用时 SHALL 保持消费未知，不新增 Agent ack 工作流

#### Scenario: 原生权限随执行过期

- **WHEN** 原生权限请求的原执行结束或取消
- **THEN** 权限 SHALL 过期且仅保留历史，不转换为可稍后补授权的 blocker；普通持久异步 Modal SHALL 保留可答；工作流 blocker 仍按所属合约处理

#### Scenario: 请求产生时固定原生来源

- **WHEN** 一次真实 Sdable 调用建立持久交互并取得可验证的原生工具关联
- **THEN** Host SHALL 在交互建立边界保存原请求关联或同一调用的待绑定事实；原生关联晚到时 SHALL 仅沿该调用的精确身份完成绑定，不改变已固定来源
- **AND** 调用去重身份与 Provider 工具身份 SHALL 明确区分，Agent SHALL 不重复填写这些可推导值；回答或重启 SHALL 不依赖原 Turn 仍运行来重新寻找位置

### Requirement: 交互结果保存与继续投递分离
系统 SHALL 分开记录持久回答、入队和实际投递事实，但普通异步 Modal SHALL 仅提供一次发送操作，Host 自动发送已保存答案；SHALL NOT 让 Human 在「保存」与「保存并继续」间选择。当前可接收 Turn SHALL 通过既有 steering 投递精确问题身份和答案；空闲来源 Session SHALL 经统一队列启动后续 Turn；来源原 Turn SHALL 不被复活。原生同步问题、审批及 MCP elicitation SHALL 一次性回应仍有效原请求，不转普通消息。Definition、Human Accept 和 WorkRound blocker 保留所属准入，通用回答不产生这些业务决定。
#### Scenario: 不同表面保存同一选择
- **WHEN** Human 在聊天、modal 或 blocker 中提交同一合法回答
- **THEN** Host SHALL 保存同一交互结果，原锚点可读取，重复提交不重复处理；普通异步提交 SHALL 自动发布同一幂等接续身份，不要求再次确认继续
- **AND** 原生 Modal 回答 SHALL 仍只返回原 callback；持久回答 SHALL 按当前 Session 运行状态选路

#### Scenario: 忽略或取消选择
- **WHEN** Human 忽略选择题或取消表单、URL 交互
- **THEN** 普通异步问题关闭、跳过或 Escape SHALL 只收起本地 UI，未答请求可重新打开；原生取消和明确表单 decline/cancel SHALL 保留所属协议结果，不制造默认同意
- **AND** 已提交结果 SHALL 可回读；本地收起 SHALL 不生成处理结果

#### Scenario: 保存成功而继续失败
- **WHEN** 回答已保存但继续输入未成功入队或派发
- **THEN** 系统 SHALL 保留原结果和实际错误，明确重试仅作用于原继续身份，不重放业务处理
- **AND** 结果未知 SHALL 先对账，不因点击重试而重复发送；不同冲突输入 SHALL 拒绝
- **AND** 普通异步答案保存 SHALL 在同一事务留下稳定接续身份；若在入队前进程退出，重载 SHALL 提供仅重试发送入口，不重复保存业务结果或误报已投递

#### Scenario: 专用确认与原生权限
- **WHEN** 处理 Definition、业务 blocker 或原生许可
- **THEN** 系统 SHALL 继续执行所属业务校验及专用确认；原生许可随执行失效，不转为可延迟补授权的通用队列输入


#### Scenario: 后续 Turn 回答旧问题
- **WHEN** 原 Turn 已完成或中断，来源 Session 已开始另一 Turn，Human 回答旧持久问题
- **THEN** Host SHALL 将稳定问题身份及精确答案发送到当前可接收 Turn，或在不能 steering 时保持队列可恢复；不得返回原工具或原 Turn
- **AND** 未确认投递 SHALL 不冒称已送达，不确定投递 SHALL 不自动重发；重复点击不新增输入

#### Scenario: 运行状态与回答投递竞争
- **WHEN** 回答入队后当前 Turn 结束、连接不支持 steering 或投递回执丢失
- **THEN** 既有队列 SHALL 保留已保存答案及确定或不确定的投递事实，沿其恢复规则处理；不得静默丢失答案、伪造成功或重复启动

### Requirement: 原生临时交互复用原请求响应边界
系统 SHALL 仅在 Provider 与 Client 已协商并实现支持时承接原生结构化输入或 URL 请求，使用其原 Session、请求及工具关联回应。原生临时请求 SHALL 由原生回调拥有有效期，SHALL NOT 被转换成另一条可重复提交的普通消息或持久权限。请求尚未具备可验证位置时 SHALL 保留所属请求入口，不以最新 Part 猜测。Sdable 持久问题、Definition 确认、Accept 和正式审查 SHALL 继续由各自治理 owner 持有，不因原生问题回答取得授权。

#### Scenario: Codex 原生结构化提问
- **WHEN** 已验证的 Codex 连接器以协商的 ACP elicitation 请求结构化回答并提供来源工具身份
- **THEN** Client SHALL 展示实际问题并将有效回答、拒绝或取消一次性返回原请求，保留原生关联，不自动选择预选答案或另起 Human Turn
- **AND** 无效输入 SHALL 保留可纠正的界面；请求过期或取消 SHALL 不回放回答或升级为可迟答的原生权限

#### Scenario: 原生问答与持久治理请求有不同生命周期
- **WHEN** 原生临时请求结束，或一个独立的 Sdable 持久问题跨 Turn 等待处理
- **THEN** 两者 SHALL 各自遵循原有效期和投递契约，不把原生请求的终止删除为持久问题，也不让持久回答重新激活已过期原生回调
- **AND** 同一原生请求 SHALL 不生成第二个可操作副本；未验证 Provider SHALL 不声明原生交互支持
