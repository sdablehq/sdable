## Sdable 输入与 ACP v1 的两层映射

发送顺序为 Sdable 输入 → ACP v1 通用语义 → Provider 原生入口。重开时沿 Provider 返回的数据 → ACP v1 通用语义 → Sdable 展示投影拆解。两条路径共用输入分类。历史读取只需要还原实际返回的可见输入及可核对的身份。

### 第一层：Sdable 与 ACP v1

| Sdable 结构 | 发送至通用 Agent 结构 | 从通用 Agent 结构拆解 |
| --- | --- | --- |
| `AgentInput.user_message` 和同次输入的图片 | `session/prompt.params.prompt` 的用户 `text`、`image` 块。用户主动附加的资源使用已支持的资源块。 | `user_message_chunk.content` 按协议消息边界归组为 `ReplayedMessage`。正文和实际返回的图片、附件进入同一输入对应的 Sdable 投影。 |
| `AgentInput.instructions` 和 `AgentInput.context` | 固定会话指令在协商后走会话生命周期的 `systemPrompt.append`。当轮指令和事实由第二层选择公开的原生入口。引用材料按能力提供资源引用、内嵌资源或 MCP 读取。 | 仅按公开结构识别原生补充内容。指令和运行上下文不进入用户展示字段，重开无需恢复它们。读取仍使用旧封装的历史时，在协议边界解包。 |
| Host 的 `AgentInputBinding` 和 `AgentInputDisplay` | 路由使用 Provider 的 `sessionId`。Core 的 Session、Turn、输入事件及来源留在 Sdable；采用公开定义的返回身份做关联。 | ACP 的可选 `messageId` 先用于消息归组。有精确关联时才从 Core 锚点补上来源，并按既有类型和预设语义生成 `SessionEvent`。未声明关联的普通消息由返回的正文和附件生成普通展示。 |

在 Sdable 层，`SessionEvent.kind` 确定消息角色，`content`、`images` 和已有 `parts` 提供展示内容。已核对的预设输入由现有投影生成显示标题和内容部分。界面读取这个投影，输入原文不参与类型判断。例如，用户键入 `continue` 时发送普通 `text` 块，重开后从普通用户消息恢复 `content = "continue"`。英文界面中键入 `继续` 走同一路径并显示 `继续`。Sdable 触发的预设按已核对的来源与类型展示，使用相同字样也不会改变普通输入的类型。

### 第二层：各 Provider 的公开原生入口

以下回读规则只采纳公开合约。文档允许交付当轮上下文、可以读回普通正文、可以绑定 Core 锚点是三个分别验证的条件。

| Provider | 从通用结构组装 | 拆回通用结构 |
| --- | --- | --- |
| Codex ACP | 正文和附件走标准 Prompt。固定指令走已协商的 `systemPrompt.append`，当轮补充走 `UserPromptSubmit.additionalContext`。 | 从历史用户块取回正文和附件。Hook 的 `turn_id` 可定位 Codex 原生 Turn。将同一次 ACP 派发精确关联到该 Turn 及其输入项，还需端到端验证。 |
| Claude Code ACP | 正文和附件走标准 Prompt。固定指令走公开的会话 append 扩展，当轮补充走公开配置的 `UserPromptSubmit.additionalContext`。 | 从历史用户块恢复可见输入。Hook 的 system reminder 无需回读。已公开的 SDK 用户 UUID 尚无 ACP v1 派发关联契约。 |
| OpenCode ACP | 受管补充帧、正文和图片使用同一个标准 Prompt；工作区规则沿用原生规则文件。 | 使用现有文本帧解码和 Core 锚点，从原生消息中恢复用户正文、附件与 Sdable 展示语义。 |
| Cursor 本地 ACP | 正文、已支持的图片和链接走标准 Prompt，工作区规则走本地规则文件，材料可经 MCP 按需读取。 | 按实际返回的标准用户块恢复普通输入。当前公开合约没有逐轮原生注入和精确派发关联，依赖这些能力的会话继续使用现有兼容模式。 |

本次变更中，OpenCode 保留现有的 ACP v1 文本兼容映射。原生用户记录继续包含补充帧，Sdable 重开后按既有结构投影可见输入。调研发现 OpenCode 2.2.5 的 assistant-only 块先将补充内容作为持久 synthetic input 接纳，再单独接纳正文。取消活动执行不会删除待处理输入，因此两次接纳之间失败或中断时，后续轮仍可能消费遗留的补充内容。 [OpenCode ACP Prompt content](https://opencode.ai/docs/cli/acp/#prompt-content) · [2.2.5 派发流程](https://raw.githubusercontent.com/anomalyco/opencode/v2.2.5/packages/cli/src/acp/turn.ts) · [2.2.5 会话契约](https://raw.githubusercontent.com/anomalyco/opencode/v2.2.5/specs/v2/session.md)

## ACP v1 原生上下文尽调

会话意图由创建入口决定。Core 的 `assemble_agent_input` 根据该意图、当轮输出语言、Prompt 快照、阶段及作用域生成指令；Host 再加入工具能力和交互结果。用户保存意图 Prompt 或切换应用语言后，原会话的新输入按当次提交取值，已经入队的输入保留原快照。Codex 的 `systemPrompt.append` 只承载会话期间固定的指令。建会时传入，恢复同一会话时保持创建时的值。可编辑 Prompt、输出语言和运行事实走当轮交付，所以这些交互不依赖更新已有会话的 `append` 或等候压缩。工作区、沙箱、权限及工具准入继续使用各自的原生参数和 Host 约束。

本次尽调范围为 ACP v1 的普通发送及重开。通用正文与用户附件放在 `session/prompt.prompt`。文本引用优先使用 `resource_link`，只有声明 `embeddedContext` 的连接才发内嵌 `resource`。会话 `systemPrompt.append` 也需要对端声明。必要的逐轮事实依各家的已公开入口交付，材料正文可按需经现有受限 MCP 工具读取。MCP 读取发生在模型调用工具之后，不能证明模型在首个回答请求前收到该事实。沙箱、执行授权和 Core 回放身份由各自协议或原 owner 处理。 [`session/prompt`](https://agentclientprotocol.com/protocol/v1/prompt-turn) · [ACP 内容](https://agentclientprotocol.com/protocol/v1/content) · [会话指令](https://agentclientprotocol.com/protocol/v1/session-setup#system-prompt)

| Provider | 官方文档支持的上限 | 保留的缺口 |
| --- | --- | --- |
| Codex ACP 2.6.0 | `systemPrompt.append` 追加固定 developer instructions。同步 `UserPromptSubmit.additionalContext` 交付当前轮的可信 developer context，Hook 输入有原生 `turn_id`；上游同时明确了 `CODEX_CONFIG.hooks` 与 Hook 审核和信任流程。 | Hook 的 `turn_id` 可用于定位原生 Turn，Codex App Server 文档也描述历史 item，这些合约需要同一已接纳派发的精确对应。ACP v1 单独没有该关联的回执。真实后端的新发送、原生用户消息与重开尚未联合验证。 [固定指令](https://github.com/agentclientprotocol/codex-acp/blob/v2.6.0/readme-dev.md#client-system-prompts) · [Hook 信任](https://github.com/agentclientprotocol/codex-acp/blob/v2.6.0/docs/air-extensions.md#hook-trust) · [逐轮 Hook](https://learn.chatgpt.com/docs/hooks#userpromptsubmit) · [原生历史](https://learn.chatgpt.com/docs/app-server#list-thread-items) |
| Claude Code ACP 0.106.0 | 上游发行的说明及其链接示例记录 `session/new._meta.systemPrompt.append`。版本化连接器文档还明确允许任意客户端在 `session/new/load._meta.claudeCode.options.settings.hooks` 装配该会话的 Hook。原生 `SessionStart.additionalContext` 可提供启动和恢复上下文，`UserPromptSubmit.additionalContext` 在提交时提供 system reminder，界面无对应聊天条目。 | SDK 文档描述用户消息 UUID 和结果归属字段，尚缺将该次 ACP v1 提交与恢复消息 ID 精确关联的连接器文档合约。历史 0.79.0 探针只证明普通文本、两轮更新和回放呈现，不能充当当前 0.106.0 的普通派发证据。 [连接器变更日志](https://github.com/agentclientprotocol/claude-agent-acp/blob/v0.106.0/CHANGELOG.md) · [append 用法](https://github.com/agentclientprotocol/claude-agent-acp/pull/91) · [0.106.0 会话 Hook](https://github.com/agentclientprotocol/claude-agent-acp/blob/v0.106.0/docs/air-extensions.md#session-hooks) · [Claude Hook](https://code.claude.com/docs/en/hooks#userpromptsubmit-decision-control) · [SDK 用户 UUID](https://code.claude.com/docs/en/agent-sdk/typescript#user_message_uuid) |
| OpenCode 2.2.5 ACP | 固定项目规则走原生 `AGENTS.md` 或 OpenCode 配置的 `instructions` 文件。按轮发送 `annotations.audience: ["assistant"]` 的 ACP 文本块，官方明确将其从原生用户消息中分离送给模型。图片及受支持的引用材料也有明确入口。 | ACP 能力清单未提供会话 `systemPrompt`。官方未把 assistant-only 块描述成系统角色或可回读的元数据。实测模型收到该块，冷读用户消息只含正文并带消息 ID，派发未返回对应的用户消息 ID。 [ACP 能力和 Prompt](https://opencode.ai/docs/cli/acp/#prompt-content) · [项目指令](https://opencode.ai/docs/instructions) |
| Cursor 本地 CLI ACP | 原生项目规则可用 `.cursor/rules`、`AGENTS.md` 或 `CLAUDE.md`。ACP 可放用户正文、可访问的链接及已声明的图片；项目或用户配置的 MCP 可供按需取材。官方 Hook 文档的 `sessionStart.additional_context` 是启动补充、非阻塞，`beforeSubmitPrompt` 文档只列通过、阻止和阻止提示。 | 本机 2026.09.02 的 ACP 握手未声明 `systemPrompt` 或 `embeddedContext`。查到的 CLI ACP 文档没有承诺 `sessionStart` 对该接口的适用性或首答同步交付，也没有公开的逐轮注入或派发身份关联契约。Cursor Agent SDK 的 `instructions.md` 属于另一套接口。 [本地 CLI 规则](https://cursor.com/docs/cli/using#rules) · [Cursor ACP](https://prod.cursor.com/docs/cli/acp#mcp-servers) · [启动 Hook](https://cursor.com/docs/hooks#sessionstart) · [提交 Hook](https://cursor.com/docs/hooks#beforesubmitprompt) |

ACP v1 的普通 `PromptResponse` 提供 `stopReason`；回放块的 `messageId` 是可选字段，用于归组收到的块。任意 `_meta` 扩展值、注解或附件没有通用的端到端持久回放保证。发布文档必须同时覆盖所用字段、作用域与行为。源码、试验或某版本恰好回传的字段只能补充证据。外部 Agent 缺少公开的精确关联时，不能靠相同正文、相邻位置或猜测私有字段重建 Core 输入身份。 [v1 完成语义](https://agentclientprotocol.com/protocol/v1/prompt-turn#4-check-for-completion) · [v1 ContentChunk](https://agentclientprotocol.com/protocol/v1/schema#contentchunk) · [扩展约定](https://agentclientprotocol.com/protocol/v1/extensibility#the-_meta-field)

Cursor 的通用 `postToolUse.additional_context` 只能在工具结果后补充。本次未找到将它用于本地 ACP 首答前交付的公开合约。Claude SDK 的 `user_message_uuid` 属于 SDK 结果，连接器变更日志记录了内部归属用途，未将其定义为 ACP v1 提交回执。 [Cursor 工具后 Hook](https://cursor.com/docs/hooks#posttooluse) · [Claude SDK 结果 UUID](https://code.claude.com/docs/en/agent-sdk/typescript#user_message_uuid) · [Claude 连接器发布记录](https://github.com/agentclientprotocol/claude-agent-acp/blob/v0.106.0/CHANGELOG.md)

Claude Code 的 Hook 文档规定，每个 `additionalContext` 字符串超过 10,000 字符时会改为文件路径和至多 2,000 字符预览，模型不会被要求读取该文件。首个回答请求所需的指令与事实必须完整送达，文件预览不能作为交付成功的依据。 [Claude Code Hook 输出限制](https://code.claude.com/docs/en/hooks#add-context-for-claude)

第一步只在启用 `native-acceptance-test-support` 的构建验证同步指令 Hook。以 `SDABLE_ACP_INSTRUCTIONS_ACCEPTANCE=1` 启动该构建。受管桥只在锁定连接器和对应会话已就绪时把指令移出兼容帧，经 `UserPromptSubmit.additionalContext` 交付。数据、展示和回放身份仍由原帧承载。两条验收路径把可交付指令限制在 10,000 个 UTF-16 代码单元以内，超限在派发前使用现有兼容映射。

- Codex 验收使用隔离的 `CODEX_HOME`。用同一构建的受管桥及参数 `codex --validate-turn-instructions <connector-entry>` 完成 ACP v1 初始化，再调用 `_codex/hooks/list`。审阅并通过 `_codex/hooks/trust` 信任该应用的同步提交 Hook 后，同路径同环境的 Host 才可验证该入口。桥在建会和恢复前核对信任，缺失时验收明确失败。Codex 的命令启动失败或无效输出可能让请求继续执行。真实验收使用无副作用的请求，检查首答请求及 Hook 启动失败和超时。 [Codex Hook 信任](https://github.com/agentclientprotocol/codex-acp/blob/v2.6.0/docs/air-extensions.md#hook-trust) · [Codex 提交 Hook 失败语义](https://github.com/openai/codex/blob/rust-v0.167.2/codex-rs/hooks/src/events/user_prompt_submit.rs)
- Claude 通过 `session/new` 和 `session/load` 的会话级 Hook 配置交付指令，要求 Claude Code 2.1.295 或以上，并对受管命令启用 `onFailure: "block"`。真实验收仍需证明该会话实际运行 Hook，且首答消费了指令。 [Claude 会话 Hook](https://github.com/agentclientprotocol/claude-agent-acp/blob/v0.106.0/docs/air-extensions.md#session-hooks) · [Claude Hook 失败策略](https://code.claude.com/docs/en/hooks#block-the-action-when-a-hook-fails)

指令验收使用普通 Prompt。验收模式关闭 Steering，因为 Codex 的中途追加会在同一原生 Turn 触发独立的提交 Hook。桥仅接受与当前结构化输入身份匹配的一次 Hook 响应；派发后无法确认时，Host 使用既有的结果未知处理。 [Codex 同轮提交 Hook 证据](https://github.com/openai/codex/blob/rust-v0.167.2/codex-rs/core/tests/suite/hooks.rs#L2766-L2807)

计划采用原生映射的 Provider 独立验证并切换。验收覆盖固定包与后端、正常和失败派发、原生历史和 Host 重开。旧帧用于读取存量历史，并继续用于 OpenCode 等采用兼容映射的连接。Custom ACP 按实际声明和已公开的扩展合约确定能力，缺少合约时沿用现行标准文本模式。

## 现行 ACP 输入和原生时间

当前生产入口对 Codex、Claude Code、Cursor、OpenCode 和 Custom ACP 使用同一 `session/prompt.params.prompt`。首块为标准 `type: text`，其 `text` 只携带 Sdable 当轮指令、作用域上下文与回放身份。次块也是 `type: text`，其 `text` 是用户正文。图片继续各用一个 `type: image`。图片输入正文为空时省略空文本块。

`session/new.systemPrompt` 需要 Provider 声明，属于会话级指令。Sdable 现有指令和上下文会随 Turn、意图、权限和当前材料更新，继续按轮发送。`_meta` 是扩展数据，探测未观察到自定义字段随正文回放。ACP 的 `resource` 需要 `embeddedContext`，Cursor 未声明。Codex 和 Claude Code 会在内部将文本 resource 转成链接及文本上下文；该格式不能充当跨 Agent 回放标识。

| Agent 和实测连接 | 输入与回放 | 原生时间事实 |
| --- | --- | --- |
| Codex ACP 2.6.0 | 两个文本块经同一历史 messageId 原样返回。App 后端用合成码确认模型读取了补充文本。连接声明 `embeddedContext` 和 `systemPrompt`。 | 当前 ACP 响应无 Turn 时间。Codex app-server 的 `turn/started`、`turn/completed` 是另一协议。已协商的旧原生观察仍能读取 `sdable.dev/native-facts.turn.{startedAtMs,completedAtMs,durationMs}`。 |
| Claude Code ACP 0.79.0 | 两块以同一 messageId 分开返回，模型读到补充内容。连接声明 `embeddedContext`。 | `_meta.claudeCode.emitRawSDKMessages` 请求已验证的 `_claude/sdkMessage`。实测 `result.duration_ms` 可用，使用请求、Session 和结果 UUID 核对。SDK 的 `duration_api_ms` 和结果 UUID 分别是 API 时间和结果身份。 |
| Cursor CLI ACP | 两块以换行合并为一个历史文本，未给 messageId。真实模型读到补充内容，原会话重开通过。连接未声明 `embeddedContext`。 | ACP 实测仅有输出与 `stopReason`，无 Turn 时间。Cursor Agent SDK 的事件时间 `at` 属于其 SDK 事件流。 |
| OpenCode 2.2.5 ACP | 两块以换行合并为同一 messageId 的历史文本。真实 OpenCode 进程对接隔离本地合成模型，验证两块均到达模型入口并成功重开。连接声明 `embeddedContext`。 | ACP 无已验证 Turn 时间；OpenCode 原生 Assistant 消息的 `time.created`、`time.completed` 记录消息生命周期。默认账号的模型请求返回认证错误。 |
| Custom ACP | 使用必需的标准文本块。受控测试覆盖有无 messageId、分块和历史身份验证。 | 未协商原生观察时使用 Sdable 投影。 |

补充块的版本、已接纳身份和用户块 UTF-8 字节数用于确定边界。Host 复用现有 Core 用户锚点校验。OpenCode 和 Cursor 的合并换行在正文边界处处理。Claude 会改写的 CLI 标记、换行开头及只含空白的输入采用可逆字面编码。旧合并文本仍可由同一历史解码器读取。正文继续由 Provider 持有。

原生时间与 Sdable 时间分别使用原有观察者和 Core 接纳、结算时刻。精确原生事实优先。只有关联 Core Turn 和输出时才补充终态时刻，来源在界面标明。

## 停止和 Steering

当前页面以选中 Session 的已观察 Turn 决定停止资格，Turn 未读到时使用本页提交或该 Session 的活动投影。Composer 和停止命令共用该判定。

Codex ACP 2.6.0 的初始化在顶层 `_meta.steering.supported` 声明能力。CLI 和 App 内置后端均实测上游 `_session/steering` 接受请求参数 `_meta.steering.idleBehavior = promptRequired`。运行中返回 `injected`，空闲返回 `promptRequired`，原运行请求接受 `session/cancel` 后返回 `cancelled`。Host 仍核对实际受管包身份、版本、当前 ACP 连接和当前 Turn。UI 继续通过同一 Enter／点击发送入口消费 Host 可用性。

## 来源

- [ACP 内容块](https://agentclientprotocol.com/protocol/v1/content) · [ACP Prompt Turn](https://agentclientprotocol.com/protocol/v1/prompt-turn) · [ACP System Prompt](https://agentclientprotocol.com/protocol/v1/session-setup#system-prompt)
- [Codex ACP 2.6.0](https://github.com/agentclientprotocol/codex-acp/releases/tag/v2.6.0) · [Codex app-server](https://developers.openai.com/codex/app-server)
- [Claude Code SDK result](https://code.claude.com/docs/en/agent-sdk/typescript#sdkresultmessage) · [Claude Code ACP 0.79.0](https://www.npmjs.com/package/@agentclientprotocol/claude-agent-acp/v/0.79.0)
- [Cursor ACP](https://cursor.com/docs/cli/acp) · [Cursor Agent SDK 事件](https://cursor.com/docs/agent-sdk/reference/sessions)
- [OpenCode ACP](https://opencode.ai/docs/cli/acp) · [OpenCode 2.2.5 输入](https://github.com/anomalyco/opencode/blob/v2.2.5/packages/cli/src/acp/prompt.ts) · [OpenCode 2.2.5 回放](https://github.com/anomalyco/opencode/blob/v2.2.5/packages/cli/src/acp/replay.ts)
