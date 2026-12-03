# agent-collaboration/session-interactions Specification

## Purpose

规定持久问题与原执行临时请求各自的接受、回应与交付。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Host 统一承接有界交互请求

Host SHALL 将受支持的交互请求绑定到来源 Session、稳定请求身份、真实种类和业务引用，按种类保存、验证和交付回应。原生许可仅在原执行有效时回应。

#### Scenario: 既有选择题迁移

- **WHEN** Agent 调用 sdable_request_user_input
- **THEN** questions 与答案按 question id 的语义 SHALL 保持；提交 SHALL 立即返回持久 interactionId，answers/未答结果 SHALL 经有效工具或消息边界投递，使用统一持久交互生命周期和共享 Schema

#### Scenario: 表单返回结构化回答

- **WHEN** Agent 提交合法的有界平面 requestedSchema，Human 填写并提交
- **THEN** Host 校验字段类型、必填、枚举和边界并返回 action=accept 与 content
- **AND** 无效 schema 或回答 SHALL 被拒绝，失败回答不消耗待处理请求

#### Scenario: URL 交互保留外部边界

- **WHEN** Agent 请求 Human 查看一个 HTTPS 页面
- **THEN** 系统 SHALL 按原 URL 请求记录 accept/decline/cancel。accept 不能证明外部登录或操作已完成。

#### Scenario: 取消与失效拒绝迟到结果

- **WHEN** Human ignore、Turn 停止或执行连接丢失
- **THEN** 系统 SHALL 显式 ignore 保留未答事实；持久请求不随 Turn 或连接结束清除。原生许可过期后拒绝回答；相同决定返回原结果，跨 Session 或冲突拒绝。

#### Scenario: 界面恢复与保存失败

- **WHEN** Human 切换 Session 或重新挂载界面，或回答持久化失败
- **THEN** 系统 SHALL 按来源重读持久问题，保存失败仅重试原回答，不伪造已丢内存请求。

#### Scenario: 既有权限请求迁移

- **WHEN** ACP 或既有 Preview 操作需要 Human 决定本次许可
- **THEN** 系统 SHALL 将许可回应一次交回原执行有效请求，结束后拒绝迟到许可，不将其转换为 deferred。

#### Scenario: 回答出现在同轮原始位置

- **WHEN** Human 回答进行中 Turn 的选择题、表单、URL 或操作许可请求，Agent 随后继续输出
- **THEN** 系统 SHALL 在关联可验证时按原请求记录回答来源。持久问题保留答案，原生许可只归原执行 callback；Part 不可回读时不猜位置或派生新 Turn。

### Requirement: 交互响应验证穷尽已知种类与决定

已知交互种类 SHALL 有穷尽的回应验证。原生许可根据原请求提供的选项回应，表单内容按其原 schema 校验。

#### Scenario: 新交互种类不能继承默认接纳

- **WHEN** 开发者增加交互种类或回应决定而未补齐验证
- **THEN** Rust 编译 SHALL 拒绝非穷尽匹配
- **AND** 现有表单仅在 accept 时校验必填内容，其他无内容回应 SHALL 继续拒绝夹带表单内容

### Requirement: 通用用户输入工具向普通 Chat 提供选项交互

普通 Chat SHALL 提供通用 Questions 交互，独立证据审查不开放此入口。每次 1 至 3 个问题，问题 id 唯一，各含简短 header、实际 question 文本及 2 至 3 个具备非空 label 的选项，description 可选。Host 推导来源；提交立即返回已持久 interactionId。

#### Scenario: Agent 在不同讨论场景发起选择

- **WHEN** Agent 在 Changes、Specs、Principles、Guide 或 Settings 普通 Chat 需要选项输入
- **THEN** 系统 SHALL 对实际有资格的普通 Session 接纳相同合法输入，不要求调用者填写可推导的场景或 Session/Turn。

#### Scenario: 简明选项不强制附属说明

- **WHEN** Agent 提供只有 label 的选项
- **THEN** 系统 SHALL 接纳仅有 label 的合法选项；description 可选，不改变回答与取消契约。

#### Scenario: 回答经有效交付边界继续

- **WHEN** Human 选择每题一个选项或自定义答案并提交
- **THEN** 系统 SHALL 先按 question id 保存问题和答案，按真实有效边界单独记录已观测到的交付；不推断消费或专用确认。

#### Scenario: 取消与停止

- **WHEN** Human 取消 输入区选择面板 或按 Escape
- **THEN** 系统 SHALL 保留无答事实，不伪造同意；Stop、断连或 Turn 结束保留持久问题，原生许可仅在原执行有效。

#### Scenario: 无效回答与失败恢复

- **WHEN** 回答缺失、属于另一 Session、含未知 question id 或持久化失败
- **THEN** Host SHALL 拒绝且不返回成功答案；仍有效的请求 SHALL 保留
- **AND** 相同身份相同答案重试 SHALL 返回既有结果且不重复发送，不同冲突答案 SHALL 拒绝

#### Scenario: Session 切换与界面恢复

- **WHEN** Human 切换 Session 或重载界面
- **THEN** 系统 SHALL 按原 Session 回读问题和答案，重启不复活已丢的内存等待，不推断回答。

### Requirement: 交互说明区分提交与后续回答

交互说明 SHALL 区分提交后立即取得持久身份与后续回答、实际交付，不让 Agent 等待原提问调用承载答案。

#### Scenario: 普通交互说明与持久提交一致

- **WHEN** Agent 读取选择题、表单、URL 工具及共享 Session 指令
- **THEN** 说明 SHALL 明确提交立即返回持久身份、回答经后续有效边界送达，不声称同一 tool call 持续等待或自动获得答案
- **AND** 回答、取消与未答 SHALL 保持各自含义，不要求 Human 在聊天重复回答

### Requirement: 持久回答按来源和交付观察恢复

通用交互投递范围排除 Definition 修订的材料决定。适用交互的答案 SHALL 按来源 Session、interactionId、原问题与真实结果提供；重复附带已保存材料不得重复执行业务，观察失败不能覆盖主结果。

#### Scenario: Human 回答使用任务所需投影

- **WHEN** 新 Turn、恢复输入或有效工具结果需要提供已处理交互
- **THEN** Agent SHALL 得到稳定 interactionId、交互类型、理解答案所需的原问题或请求内容，以及原始结果；无关项目副本、存储修订、创建序号和接续审计记录 SHALL 不作为整份领域对象重复注入
- **AND** 同一输入已经直接承载的本次接续问答 SHALL 不再以第二份完整正文重复出现；其他仍适用的已处理回答 SHALL 保持可读，不因精简而丢失

#### Scenario: 工具结果不持续附带已观察投递的旧回答

- **WHEN** 该 Session 的回答已在真实边界被观察投递，随后普通工具继续返回结果
- **THEN** 工具结果 SHALL 不再无条件附加这批旧回答；新保存且尚未观察投递的回答 SHALL 仍经下一有效边界提供
- **AND** 后续 Turn 或恢复输入 SHALL 仍可读取已保存答案；投递失败、记录失败或结果未知 SHALL 保留原事实与可重试读取，不推断 Agent 已消费，不新增 Agent ack

#### Scenario: 并发与失败不丢失交互结果

- **WHEN** 回答保存、Turn 结算和多个工具返回并发，或投递后的观察记录保存失败
- **THEN** Host SHALL 仅依据原持久身份与真实传输结果记录投递，未知状态 SHALL 保持未知；已组装的并发载荷或安全恢复可能包含同一逻辑答案，但 SHALL NOT 重做回答处理或重复派发接续
- **AND** 问题正文和完整结果 SHALL 从同一来源校验；回答附带处理失败 SHALL 保留原工具已完成的业务结果及原错误身份

#### Scenario: 修订决定只从材料读取

- **WHEN** Human 对精确 Definition 修订作出采纳、拒绝或忽略决定，包括重复提交或结果未知后核对
- **THEN** Host SHALL 按原材料回读决定；该操作 SHALL NOT 新建通用交互回答回执或聊天锚点。材料读取 SHALL 依据原权限返回当前有效 Definition 或指定提案的可读结果。
- **AND** 同一来源 Session 的动态工具返回、新 Turn 和恢复输入 SHALL 排除该种决定，包括历史上登记为 Answered 或 Ignored 的修订。与它同时存在的普通回答 SHALL 依原规则交付。

### Requirement: 持久交互由稳定身份和真实来源会话拥有

持久交互 SHALL 由真实 sourceSessionId 和稳定 interactionId 持有，保存处理与投递独立，Turn 仅是实际接收者或审计关联。重复同决定应保持幂等，冲突或越权应拒绝。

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
- **THEN** 系统 SHALL 只有明确的 ignore 或来源 Session 对其未处理请求的 withdraw 才更新相应记录，不伪造否定答案。

#### Scenario: 持久结果投递与消费分开

- **WHEN** 保存回答与 Turn 结束并发或连接断开
- **THEN** 系统 SHALL 分别保留保存、可证明交付和消费事实，未知效果不盲重放业务处理或继续命令，不另建投递确认。

#### Scenario: 原生权限随执行过期

- **WHEN** 原生权限请求的原执行结束或取消
- **THEN** 权限 SHALL 过期且仅保留历史，不转换为可稍后补授权的 blocker；其他持久问题 SHALL 不因 Turn 终态丢失

#### Scenario: 请求产生时固定原生来源

- **WHEN** 一次真实 Sdable 调用建立持久交互并取得可验证的原生工具关联
- **THEN** Host SHALL 在交互建立边界保存原请求关联或同一调用的待绑定事实；原生关联晚到时 SHALL 仅沿该调用的精确身份完成绑定，不改变已固定来源
- **AND** 调用去重身份与 Provider 工具身份 SHALL 明确区分，Agent SHALL 不重复填写这些可推导值；回答或重启 SHALL 不依赖原 Turn 仍运行来重新寻找位置

### Requirement: 交互结果保存与继续投递分离

持久交互的处理、入队和实际交付 SHALL 独立核对，不得由通用处理推定业务确认。原生回调只属于原执行。

#### Scenario: 不同表面保存同一选择

- **WHEN** Human 在聊天、modal 或 blocker 中提交同一合法回答
- **THEN** 系统 SHALL 按同一身份保存合法回答，可沿已有锚点读取；入队和交付另记。

#### Scenario: 忽略或取消选择

- **WHEN** Human 忽略选择题或取消表单、URL 交互
- **THEN** 系统 SHALL 仅据有效 ignore/cancel 保存相应决定，不虚构答案、同意或新的 Human 消息。

#### Scenario: 保存成功而继续失败

- **WHEN** 回答已保存但继续输入未成功入队或派发
- **THEN** 系统 SHALL 保留原结果和实际错误，明确重试仅作用于原继续身份，不重放业务处理
- **AND** 结果未知 SHALL 先对账，不因点击重试而重复发送；不同冲突输入 SHALL 拒绝

#### Scenario: 专用确认与原生权限

- **WHEN** 处理 Definition、业务 blocker 或原生许可
- **THEN** 系统 SHALL 保持 Definition、Accept 和业务 blocker 的专有校验；过期原生许可不得通过队列补发。

### Requirement: 原生临时交互复用原请求响应边界

原生临时交互 SHALL 经实际协商能力和原请求身份一次性回应，不另建持久用户消息作为替代。

#### Scenario: Codex 原生结构化提问

- **WHEN** 已验证的 Codex 连接器以协商的 ACP elicitation 请求结构化回答并提供来源工具身份
- **THEN** 系统 SHALL 有真实协商和原请求时将有效选择、拒绝或取消一次回送原生请求；无效输入可更正，过期不重放，无自动答案或新增 Human Turn。

#### Scenario: 原生问答与持久治理请求有不同生命周期

- **WHEN** 原生临时请求结束，或一个独立的 Sdable 持久问题跨 Turn 等待处理
- **THEN** Host SHALL 在原生临时请求结束时按原执行身份结算；独立持久问题保留原身份及待处理状态，不能随原生请求或 Turn 结束被清除。
