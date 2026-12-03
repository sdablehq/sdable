## MODIFIED Requirements

### Requirement: Agent input preserves user and Harness source boundaries

Host SHALL 从既有 scoped AgentContextAssembly、Harness 指令和已接纳请求构造同一个 typed Agent input。Evidence review SHALL 在同一边界保留既有受限 POLICY 与 ReviewInput。instructions、context 和用户请求 SHALL 分离直到 Provider 映射。旧的扁平 compose_prompt 生产路径 SHALL 保持删除。Provider 映射 SHALL 复用现有 Host 的接纳、取消、失败和回放边界，SHALL NOT 创建第二运行时权威或持久保存普通正文。只有经过验收的连接器与运行时组合 SHALL 启用原生上下文映射。对已启用原生映射的连接，会话级指令 SHALL 走已证实的原生指令通道，需要于当前 Turn 生效的指令和事实 SHALL 走已证实的当轮通道。已启用原生映射的 Provider 用户消息 SHALL 只包含原有输入内容，其回放身份 SHALL 从确定的协议身份关联取得，SHALL NOT 作为原生用户正文或模型上下文交付。

#### Scenario: A normal or governed Turn is sent

- **WHEN** 已接纳的 Composer、Sdable 预设、委派或 Evidence review Turn 被派发
- **THEN** 输入 SHALL 保留分离的指令、上下文、请求和已有可见输入语义
- **AND** Host SHALL 先按 ACP v1 通用语义分类正文、附件、指令、上下文和身份，再经已准入的 Provider 映射编码；来源 SHALL NOT 从界面或正文推断
- **AND** 本 Change 的映射 SHALL 使用 ACP v1 及 Provider 公开文档明确规定的入口、字段和语义；实测 SHALL 验证该合约，SHALL NOT 为未公开的扩展字段或行为建立依赖

#### Scenario: A later Turn refreshes its context

- **WHEN** Session 接纳后续 Turn，包括 Provider 恢复后的新 Turn
- **THEN** Host SHALL 从当时权威事实重新组装该 Turn 的作用域上下文
- **AND** 共享进程配置 SHALL NOT 携带另一 Session 的动态上下文，历史读取 SHALL NOT 以当前上下文重建旧输入

#### Scenario: 原生映射分离指令、上下文和正文

- **WHEN** 已验收并启用原生上下文映射的 Provider 连接派发普通或治理 Turn
- **THEN** 模型 SHALL 在该 Turn 收到该作用域所需的指令和事实，Provider 用户消息 SHALL 只保存用户输入内容，Sdable SHALL 保留可见文本、图片、来源及预设展示语义
- **AND** Codex 建立原生会话时 SHALL 通过已协商的 `systemPrompt.append` 追加固定会话指令，恢复该会话时保持该值；当轮指令和事实 SHALL 通过原生 `UserPromptSubmit.additionalContext` 交付。Claude Code SHALL 使用 Agent SDK 的会话指令及原生 `UserPromptSubmit.additionalContext`
- **AND** Cursor 原生映射 SHALL 只面向本地运行路径

#### Scenario: 同一会话的下一轮需要更新指令

- **WHEN** 同一会话的新输入采用变化后的可编辑 Prompt、输出语言、适用能力或作用域事实
- **THEN** 模型 SHALL 在该轮第一条回答请求前得到更新的规则与事实，无需新建会话，也不依赖稍后的上下文压缩
- **AND** 这些当轮变化 SHALL NOT 更新 Codex 会话的固定 `systemPrompt.append`，先前入队的输入 SHALL 保留其原提交快照
- **AND** 当 Provider 在模型历史中保留较早的补充内容时，当前事实 SHALL 具有明确的 Turn 作用域，较早事实 SHALL NOT 继续授权或决定当前操作
- **AND** Host SHALL 保持受限 Evidence review 与执行授权边界，来自用户或材料的内容 SHALL NOT 因映射而获得系统指令权重，动态授权 SHALL 继续由既有原生权限和工具准入执行

#### Scenario: 已启用的原生上下文入口无法交付

- **WHEN** 已启用的原生映射不能确认当前 Provider 会话、需要关联的输入身份或必需的上下文交付
- **THEN** Host SHALL 按已有明确失败或派发结果未知语义处理，保留接纳事实并支持已有显式恢复路径
- **AND** 同一次派发 SHALL NOT 静默改用普通用户文本发送上下文，也不重复发送正文

#### Scenario: 受管连接验收同步指令 Hook

- **WHEN** 原生验收构建使用声明支持的受管 Codex 或 Claude Code ACP v1 连接验证 `UserPromptSubmit`
- **THEN** 已确认配置的同步 Hook SHALL 从当前派发取得 Sdable 指令，补充帧仍承载事实数据、回放身份和展示，用户正文和图片继续独立承载
- **AND** 关联 SHALL 核对同一 Provider 会话及已有兼容帧的结构化输入身份；关联冲突、已取消或重复回调 SHALL 不返回指令。派发后无法确认 Hook 响应 SHALL 沿既有结果未知语义处理，不重新发送正文
- **AND** 该验收路径 SHALL 复用已存在的原生验收入口，且独立于生产切换；Claude 的 Hook 输出 SHALL 遵循公开长度限制，Codex SHALL 保留公开的 Hook 信任边界

#### Scenario: A Provider has no verified native context channel

- **WHEN** 当前 Provider 为 OpenCode，或其他 ACP Provider 尚未验收或没有实现原生上下文映射
- **THEN** Host SHALL 在标准 `session/prompt.params.prompt` 中先发送独立的版本化 Sdable 补充文本块，再发送独立的用户正文文本块及原有 ACP 图片块；空正文图片输入不发送空文本块
- **AND** SHALL NOT 从 Provider 名称推断原生指令角色隔离或 metadata 往返能力
- **AND** OpenCode 的当轮补充、正文和图片 SHALL 在同一个 `session/prompt` 中交付，沿既有文本帧解码及 Core 锚点恢复展示

### Requirement: Agent-owned input replay is bound to accepted Core facts

Host SHALL 将 Provider 历史解码为通用消息内容后再生成 Sdable 展示投影。恢复已接纳的 Sdable 输入身份时，原生映射 SHALL 使用派发时获得、恢复时可取得的原生输入身份及所属 Provider 会话，核对读取 Session、已接纳 Turn 和输入事件锚点及其归属。文本兼容映射 SHALL 使用版本化补充文本块和明确的 UTF-8 正文边界；可证明被连接器改写的保留字面量使用可逆编码。旧版合并输入沿同一历史解码入口读取。关联后的来源 SHALL 从 Core 锚点取得，来源或类型与持久事实冲突时 SHALL 明确失败。Provider 输入身份 SHALL 用于精确重组与关联，不替代 Core 身份，也不授予治理权威。未声明任何 Sdable 关联的普通用户消息 SHALL 可直接投影实际返回的可见内容。

结构合法、身份匹配的输入 SHALL NOT 因 JSON 字段顺序、空白、等价转义、隐藏指令或上下文变化，以及存量 bindingDigest 值而被拒绝。发送 SHALL 不再生成回放绑定摘要；读取 SHALL 不复算摘要、不要求规范化字节相等，也不依赖 Core 提交指纹。既有历史携带的冗余摘要字段 SHALL 在同一解码路径中忽略，不重写 Provider 历史或建立旧校验回退。

Core 的提交去重与冲突判定 SHALL 继续使用既有输入指纹。回放 SHALL NOT 接纳 Turn、执行工具、确认 Definition、授予权限或改变持久事实。身份关联 SHALL NOT 被表述为正文与发送时逐字节相同的证明。普通正文 SHALL 继续由原 Provider 持有，Host 只生成进程内展示投影。

#### Scenario: 原生输入跨重开恢复

- **WHEN** Host 重开同一 Provider 会话并恢复原生输入所关联的 Sdable Turn、输入事件或预设展示
- **THEN** Host SHALL 使用已记录的精确原生身份核对 Core 锚点，恢复该输入的正文、图片、来源及预设展示语义
- **AND** 关联缺失、重复或冲突 SHALL 走既有历史不可用或未证实输入路径，不能按正文相似度、顺序、未公开行为或当前上下文补造关联

#### Scenario: 普通原生输入按 Sdable 结构展示

- **WHEN** 用户提交普通正文或图片，或 Host 读到未声明 Sdable 关联的普通原生用户消息
- **THEN** 实时与历史展示 SHALL 读取 Sdable `SessionEvent` 的类型、正文、图片及已有展示部分；历史 SHALL 展示 Provider 实际返回的可见内容，无需还原发送时的隐藏上下文
- **AND** 正文 SHALL 保留原文，界面语言、预设同名词或形似控制字段的正文 SHALL NOT 改变消息类型、来源或展示范围

#### Scenario: Framed input survives restart and chunked replay

- **WHEN** 新 Host 读取原 Agent 历史，其中包含一个或多个分块返回的完整输入封装
- **THEN** Host SHALL 按协议提供的消息边界重组并核对 Core 身份，恢复该消息的可见请求、来源与类型
- **AND** Harness 指令和运行上下文 SHALL NOT 作为用户撰写正文展示，读取 SHALL NOT 派发新 Turn

#### Scenario: User text contains transport-looking content

- **WHEN** 已封装的用户请求含首尾空白、JSON、XML、分隔符、Unicode 或另一段外观相同的输入封装
- **THEN** 发送与恢复 SHALL 保留该用户请求的完整内容
- **AND** 外层封装 SHALL 只解包一次，内层用户正文 SHALL NOT 递归解释为协议

#### Scenario: Multiple Sessions or consecutive inputs are replayed

- **WHEN** 回放包含多个有身份的输入，或一个输入声明另一 Session、未知 Turn、错误事件归属或重复的已消费 Turn
- **THEN** 只有与读取范围及 Core 锚点相符且无歧义的输入 SHALL 被关联，SHALL NOT 按消息位置补造 Core 身份
- **AND** 外来、缺失或冲突的声明 SHALL 沿既有失败路径保留诊断，不发布错误关联的替换历史

#### Scenario: Old and framed inputs are adjacent without an assistant reply

- **WHEN** 未封装和已封装用户输入连续出现，中间没有 Assistant 回复
- **THEN** Host SHALL 优先沿 ACP 已提供的不同消息 ID 分离它们，同一消息内的内容 SHALL 保持归组
- **AND** ID 缺失时 SHALL 只使用实际可证明的消息或完整外层帧边界，不从普通正文标记子串推断边界
- **AND** 普通正文中的标记引用 SHALL 保持原文，已建立正文边界内的用户数据 SHALL 不被重新搜索

#### Scenario: A predefined or image-only input is replayed

- **WHEN** 已关联输入具有预设标题，或输入正文为空且包含图片
- **THEN** 投影 SHALL 保留其 Core 来源、已核对类型及已有展示语义，同一协议消息中已返回的图片内容或链接 SHALL 留在同一输入事件
- **AND** SHALL NOT 仅因正文为空丢弃输入，不把图片内容拆成新的用户输入，也不伪造 Provider 未返回的图片数据

#### Scenario: 格式与隐藏上下文变化不阻断阅读

- **WHEN** 帧的可见请求与 Core 身份保持有效，而隐藏指令、上下文、合法 JSON 表达或冗余摘要字段与发送时不同
- **THEN** 历史 SHALL 成功显示 Provider 实际返回的可见请求，不产生摘要或规范化字节差异错误
- **AND** 提交指纹与持久准入事实 SHALL 保持不变，展示 SHALL NOT 声称已证明全文未被改变

### Requirement: Unverifiable historical input is not silently reinterpreted

Host SHALL 区分未声明外层封装的普通历史与真正声明但无效的输入封装。识别 SHALL 仅从已观察消息或内容块起点的顶层版本声明开始；普通正文、代码块和嵌套对象中的标记 SHALL NOT 被扫描为拒绝或截取依据。文本兼容映射只有已声明的外层身份和完整正文边界才能关联 Core Turn。原生模式 SHALL 按确切 Provider 身份识别正文，无需将其内容解释为外层封装。未知正文 SHALL 保持原文，未知的旧上下文边界 SHALL NOT 被猜测恢复。

真正声明的外层封装若不能完成结构解析、版本不支持或与 Core 身份冲突，Host SHALL 沿现有历史不可用与显式重试路径报告实际失败，保留原会话身份和治理事实。SHALL NOT 将无效封装直接当作用户正文展示，不修改原 Provider 历史，也不发布错误关联的替换快照。

#### Scenario: An old flattened or ordinary external message is loaded

- **WHEN** 读取没有外层版本化输入来源的旧消息或外部普通消息，包括正文、代码块或嵌套对象中引用 SDable 输入标记
- **THEN** 原文 SHALL 保持，不因标记子串而截断、删除或使整批历史失败
- **AND** 这种展示 SHALL NOT 被表述为已经恢复未知的原始用户与上下文边界

#### Scenario: A claimed frame is damaged or cannot be verified

- **WHEN** 真正声明的外层封装语法损坏、版本不支持、必需结构或 Core 身份缺失，或身份、来源、类型相互冲突
- **THEN** 历史读取 SHALL 返回对应阶段的明确诊断，不发布错误关联的替换快照，也不把完整内部输入当作用户正文
- **AND** 已有治理事实、此前可读内容及显式重试 SHALL 沿现有规则保留；单纯摘要差异或合法 JSON 字节变化 SHALL NOT 属于此拒绝条件

## ADDED Requirements

### Requirement: Agent 原生时间按当前传输与身份投影

Host SHALL 只消费当前 Provider 连接明确交付且可关联的原生时间。ACP v1 `stopReason` SHALL 用于原有终态映射；`usage`、Session 更新时间和接收时钟 SHALL NOT 被当作 Provider Turn 耗时或完成时刻。

#### Scenario: 受支持的原生时间进入共享投影

- **WHEN** 已协商的 Codex 连接提供经验证的原生 Turn 身份及时间，或 Claude Code 的已登记连接器转发当前请求关联的 SDK `result.duration_ms`
- **THEN** Host SHALL 沿原有观察入口传递实际可证明字段；只收到时长时 SHALL NOT 创建原生完成时刻或 Turn 身份

#### Scenario: 当前 ACP 连接不提供原生时间

- **WHEN** 上游 Codex ACP、Cursor、OpenCode 或 Custom 的实际连接没有提供已验证的 Turn 时间映射
- **THEN** Host SHALL 保持原生时间未知；界面 SHALL 依 agent-conversation-presentation 的已关联 Core 时间契约显示 Sdable 用时与结算时刻
- **AND** SHALL NOT 通过后台服务、私有数据文件、另开一条 Provider 会话或估计原生字段补齐
