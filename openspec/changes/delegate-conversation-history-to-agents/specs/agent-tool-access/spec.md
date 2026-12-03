## ADDED Requirements

### Requirement: 治理交互响应先持久后交付
经过现有 schema 校验的交互请求与 Human 响应 SHALL 独立保存 Session、Turn、requestId、种类、精确响应和可证明的展示锚点。重复身份的不同内容 SHALL 被拒绝，持久成功才向原 Provider 请求交付。旧格式化历史 SHALL 只作历史决策，SHALL NOT 被重放为有效许可。

#### Scenario: 保存失败或过期响应
- **WHEN** 响应落盘失败、来源 Turn 已停止或 requestId 被其他内容复用
- **THEN** Host SHALL 拒绝交付并保留原失败语义
- **AND** Agent 历史缺失时已保存回答 SHALL 仍可独立读取，不猜测其插入位置

## MODIFIED Requirements

### Requirement: Host 能力目录由当前执行入口派生
系统 SHALL 从当前 Turn 实际注册的工具生成能力目录，包含能力身份、说明、输入 schema、执行影响与 ACP/MCP 映射。已有领域工具 SHALL 保持原 handler 和准入边界。目录 SHALL NOT 推断未注册能力或以 Provider 名称替代协商；ACP SHALL 保持唯一主连接协议。工具发现 SHALL 与执行准入分离：读取目录不调用业务 handler，恢复期间的执行禁令 SHALL NOT 隐藏当前已注册目录。MCP tools/list SHALL 读取所属 Session 的当前目录，不以进程初始化快照成为第二目录权威。

#### Scenario: Agent 读取当前能力
- **WHEN** 普通 Chat Agent 调用能力目录工具
- **THEN** 返回当前 Turn 已准入工具的契约与映射，不暴露另一个 Session 的工具
- **AND** 同一工具 SHALL 不重复注册，目录不扩大任何权限

#### Scenario: 恢复期间发现当前工具且不执行
- **WHEN** Host 通过 ACP new、load 或 resume 提供当前 MCP 服务配置，Agent 连接并发现工具
- **THEN** MCP tools/list SHALL 返回该 Session 当前已注册的工具；无已注册工具时返回空目录，不读取其他 Session 的工具
- **AND** load 或 resume 结束前的执行请求 SHALL 被拒绝，不触发业务 handler、Action 或审批；目录可见不授予执行权限

#### Scenario: 恢复完成后使用同一目录继续
- **WHEN** 已绑定会话在 Host 重启后通过 ACP 恢复，并在恢复期间发现了 MCP 工具
- **THEN** 恢复完成后的 Turn SHALL 能按现有准入调用当前工具，保持原 Provider Session 与工作区身份
- **AND** SHALL NOT 依赖工具名称变化、额外刷新、替代会话或重新派发历史工具来恢复能力；失败恢复仍不得执行工具

#### Scenario: 目录读取不依赖初始化快照
- **WHEN** 同一 MCP 连接在初始化后再次收到 tools/list，或工具注册已更新
- **THEN** Host SHALL 按请求读取最新目录；名称相同的工具 SHALL 返回当前说明、schema 与执行影响，移除的工具 SHALL 不再出现
- **AND** 工具面变化 SHALL 继续使用标准 tools/list_changed 通知，对已移除或未知工具的调用 SHALL 保持失败关闭

#### Scenario: 两个发现入口表达同一效果
- **WHEN** Agent 对同一当前工具分别读取能力目录与 MCP tools/list
- **THEN** 两个入口 SHALL 表达相同的只读、破坏性、幂等性和开放世界语义
- **AND** 工具面变化 SHALL 沿既有目录更新机制生效，不维护第二份效果或权限目录

#### Scenario: 按名称读取所需工具契约
- **WHEN** Agent 在同一能力目录工具中提交 1–16 个不重复的精确工具名
- **THEN** 系统 SHALL 只返回当前 Turn 中这些工具的完整契约，不同时附带全部目录详情
- **AND** 未注册、越范围、重复或超限的名称 SHALL 明确拒绝；名称过期时 SHALL 引导重新读取当前目录，不扩大准入

#### Scenario: 已获得契约的 Agent 直接调用
- **WHEN** Agent 已通过原生工具发现得到所需工具的当前完整契约
- **THEN** 系统 SHALL 不要求为了调用该工具而额外读取同一能力目录
- **AND** 调用时的实际绑定、领域资格及参数校验 SHALL 保持生效

#### Scenario: 组解析结果与实际工具入口一致

- **WHEN** 同一会话的组及成员已经完成适用性解析并建立当前 Turn 的工具入口
- **THEN** 能力目录与 MCP tools/list SHALL 只反映实际注册成功的同一工具集合，各工具保留原始身份、输入、效果和调用边界
- **AND** 被排除、未归组或注册失败的工具 SHALL NOT 因目录补全而获得执行入口；会话视图 SHALL 消费所属会话的视图装配结果，不从当前工具列表是否为空推断历史阅读资格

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
