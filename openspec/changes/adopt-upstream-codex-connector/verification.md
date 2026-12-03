# Codex ACP 2.6.0 原包验收记录

2026-11-11，macOS。运行公共 Registry 的 [Codex ACP 2.6.0 归档](https://registry.npmjs.org/@agentclientprotocol/codex-acp/-/codex-acp-2.6.0.tgz)，407,881 B；归档字节实算 SHA-512 与 Registry SRI 一致：`sha512-/PBsd0H6URy4bhXhAeXqwb7RqctbXfNceRihAh6nDmn5HJ873uzoHvHxF45YmeWfgOKKRrNRLZjYsket2a7EsQ==`。ACP 初始化实际返回 `@agentclientprotocol/codex-acp` / `2.6.0`。用 `CODEX_PATH` 分别启动随包解析的公开 Codex CLI `0.166.0` 和安装的 Codex App 内置后端 `0.167.0-alpha.3.2`。

边界：独立 ACP 客户端、真实后端和模型、临时 Git 工作区与合成 stdio MCP 工具。脚本选择协议选项，并以工具侧 nonce 日志核对实际执行；这些决策没有经过 Sdable UI，也不代表 Human Accept。可在本工作树 `.runtime/upstream-codex-2.6.0/` 回查 `live.py`、`pack.json`、各次 `result.json` 与 ACP 帧；原始日志不入库。复跑流程：固定归档及后端；ACP 1 initialize；在 `read-only` 下以同一工具的不同 nonce 分别测试 `cancel`、`allow_once` 和批准后的业务失败；关闭后在独立进程对原 ID 分别发送 `session/resume` + 显式续聊、`session/load`。

## MCP 审批与恢复

- **App 和 CLI 均实测动作闭环。** App 使用 `CODEX_CONFIG` 加载合成 MCP 并显式配置审批策略；CLI 初轮在同一配置入口未看到工具，切换到隔离项目 `.codex/config.toml` 并显式配置 `default_tools_approval_mode = "prompt"` 后触发审批。两者都在 Sdable Request Approval 对应的 `read-only` 模式下收到 `cancel` 和 `allow_once`；取消后 0 次执行，正常批准后执行 1 次，批准的失败样本也执行 1 次并返回 `failed`。未观察传输结果未知时的恢复。App 默认 Auto review 首次由 Guardian 审批，无客户端权限帧，不能用它证明 Human 审批。
- **标准 ACP 注册下的原生策略对照。** 使用与 Host 同形状的 `session/new.mcpServers` stdio 登记，保留 `read-only` 和客户端 elicitation 能力，不加项目级审批策略。两个后端均注册工具，三个调用各执行一次，收到 0 个原生审批请求，因此无法作出拒绝。原包将该 stdio 登记转为 `command`、`args`、`env`，不携带工具审批策略；显式策略的对照组能产生审批。样本记录了该合成工具在这条配置路径下的实际执行。真实 Sdable 工具以所选模式的实际策略和业务准入为判据。
- **审批请求与前序工具事件。** 在两个后端，审批帧与前序 `tool_call` 使用同一 ID；前序事件可提供工具、服务器和参数。原包的[关联审批分支](https://github.com/agentclientprotocol/codex-acp/blob/v2.6.0/src/tool-calls/reporters/ElicitationReporter.ts)只发 `toolCallId`、`kind`、`status`，没有上游审批正文或 schema；本样本的终态有 `completed`/`failed`，但失败工具的 `rawOutput.result` 没有独立 `isError`。须用真实 Sdable 工具证明既有 Host 能提供足够的决策信息并正确结算。可在既有 Turn 路由按精确 ID 使用已收到的调用信息；无可靠关联时不猜测。ACP 将审批请求中的工具信息定义为部分更新。是否保留足够信息，以实际操作和范围能否被准确呈现为准。
- **原 ID 可续聊。** 两个后端均在新 ACP 进程用原 Session ID 恢复，无 `session/new`，在原 ID 上发下一 Turn 得到此前会话标记。App 有立即重开返回 `thread_active_writer` 的实测，等待后显式重试原 ID 成功，也有首次成功样本。CLI 项目配置样本首次成功；这不能证明从不会冲突。单独用 `session/load` 重读 MCP 会话时，两后端回放三个工具终态、保持原 ID，未重新执行工具。仍需验证现有派生包产生的 Sdable 持久绑定及断连恢复。

## 首版完整回放

每个角色单独使用一个真实 Provider Session；同一进程以 Worker → Reviewer 交替发送，上一角色的回执作为下一次输入的一部分。材料为合成文本，每 Turn 约 17 KB；读历史时重启 ACP。比较原始输入与回放正文，四个角色样本逐条一致，响应标记齐全且有序。历史请求不发 Prompt，未增加 MCP 执行。

| 后端 / 角色 | Turn | `session/load` 耗时 | 更新 | ACP 更新字节 | 进程树峰值 RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| CLI / Worker | 4 | 1.20 s | 12 | 96,969 | 467 MiB |
| CLI / Reviewer | 4 | 1.99 s | 12 | 126,357 | 468 MiB |
| App / Worker | 8 | 3.06 s | 19 | 195,951 | 774 MiB |
| App / Reviewer | 8 | 0.79 s | 20 | 169,932 | 480 MiB |

耗时是发送 `session/load` 至收到成功响应；不含前端渲染。RSS 是以约 90 ms 采样的 ACP 进程及子进程绝对值，含后端基线，不能当作回放新增内存。上表四次角色加载未碰到写锁。另有 App MCP 会话样本成功读取耗时 1.03 s，计入首次写锁和等待共 3.87 s。样本不代表真实治理任务分布、最大会话、附件密集历史或最坏情况。

**首版判断：** Worker / Reviewer 交替后，每次打开只读取一个角色的会话；当前证据支持 Queue + 完整回放作为首版候选，精确分页不设为本次切换门槛。上线仍需用实际 Sdable 角色样本验证 UI 首次可读、峰值与失败恢复，以及真实 Sdable 工具对所选原生策略与业务准入规则的执行。初轮探针时的产品目录仍只认可 `@sdable/codex-acp`，现有原生 Queue 用例要求正式目录状态为 ready。没有绕过这一门禁；本轮没有声称原生 Host、正式 Queue 或发布已通过。

## 以 Zed 的外部 Agent 实现校准

- **制品与接线。** Zed 从 ACP Registry 安装 Codex 与 Claude，在 ACP v1 的建会、读取与续聊请求中转发 MCP server 配置。外部 Agent 的原生审批依其自身策略。Sdable 可继续固定已验收的上游制品；合成工具在标准 MCP 注册下直接执行，是原生策略的对照样本。是否出现回归，要对照同一权限模式及真实工具的约定效果。[Zed External Agents](https://zed.dev/docs/ai/external-agents#configuration-boundaries) · [Zed ACP v1 请求构造](https://github.com/zed-industries/zed/blob/main/crates/agent_servers/src/acp/v1.rs#L1141-L1164)
- **审批呈现。** ACP v1 的 `session/request_permission` 将 `toolCall` 定义为部分更新。Zed 在原线程中按调用 ID 合并该更新，再挂接同一调用的授权请求。Sdable 可以在既有 Turn 路由按同一身份使用上游已发出的工具、参数和状态，保留原生选项。现有 Host Reader 已按 Session 和调用 ID 记录 Sdable 工具身份，但权限展示在读取该关联之前就从请求自身取材。集成时应验证已有路由能否将同一调用的可展示信息送到这一消费点。验收比较用户能否辨明实际操作和范围，以及 `completed` / `failed` 与真实执行是否一致。审批正文必须重复发送或 `rawOutput` 必须带 `isError` 都没有独立的验收价值，除非发现它们承载无法由现有事件证明的产品语义。[ACP Tool Calls](https://agentclientprotocol.com/protocol/v1/tool-calls#requesting-permission) · [Zed 授权关联](https://github.com/zed-industries/zed/blob/main/crates/acp_thread/src/acp_thread.rs#L6454-L6469)
- **治理准入。** Current 的「工具语义和范围桥接保留客户端原生审批」允许原生策略直接执行合法调用，并要求明确归因越界拒绝。`agent-tool-access` 还规定 Reviewer 的已发布结果工具可由 Host 按本轮 TurnSurface 回应 Provider，现有代码记录 `satisfiedPublished`。这一分支和 Human 逐次审批分别验收。用真实 Sdable MCP 工具分别验证可执行调用和越界请求，以业务回读确认实际写入或零写入。Definition 确认与 Accept 仍由 Human 在既有治理入口决定，Provider 批准只影响其原生操作。已有探针只覆盖原生策略及合成执行，未覆盖这条产品链。
- **Queue、历史与续聊。** Zed 的外部 Agent 在生成结束后消费队列，ACP v1 客户端分别按能力使用 `session/load` 和 `session/resume`。首版用 Queue、原 Session ID 与标准完整回放作为共同基线。Sdable 另需用真实 Worker/Reviewer 验证已有持久队列、治理身份及历史成本。[Zed Queueing Messages](https://zed.dev/docs/ai/agent-panel#queueing-messages) · [Zed ACP v1 会话读取](https://github.com/zed-industries/zed/blob/main/crates/agent_servers/src/acp/v1.rs#L1392-L1489) · [ACP Session Setup](https://agentclientprotocol.com/protocol/v1/session-setup)

## Sdable 集成验证

- 生产 npm Registry 操作从隔离 Registry 回读目录数据包，并安装 `@agentclientprotocol/codex-acp@2.6.0` 与 `@agentclientprotocol/claude-agent-acp@0.79.0`。两个归档 SRI 与声明一致。所有平台的锁定来源仍受验证，归档下载只跳过不适用本机的可选平台。证据为隔离工作树的 `.runtime/exact-installed/result.json`。
- 实际 Codex App 和 CLI 分别经派生包创建临时会话。随后真实 Rust Host 启动 2.6.0，续聊相同 Provider Session ID，复述旧会话标记，经生产 MCP Bridge 执行一次测试工具。Host 用 `session/load` 回放原历史并保留执行计数。首轮暴露 Codex 适配策略关闭了标准回放，启用后两后端均通过。证据为 `.runtime/host-live-retry.log` 和 `.runtime/host-live-cli.log`。
- 两后端分别用带原生显式审批策略的隔离 MCP 工具走真实 Host。请求只带 ID 时，Host 从原调用更新还原工具和参数。脚本以 Provider 原选项拒绝后零执行、允许后一次执行。证据为 `.runtime/host-permissions-app.log` 和 `.runtime/host-permissions-cli.log`。这覆盖真实 ACP 和 Host 审批响应，Reviewer 定向 Host 测试已验证结果持久化、当前 Turn 的单次审批关联及越界不执行；上游原包的 Reviewer 实际调用另行验证。
- 原包实时及回放事件都保留 `rawOutput.result._meta` 中的 MCP 回执，Host 沿既有持久归因 owner 解析其调用身份。旧派生协议不再作为候选能力声明。
- OpenSpec strict、Current Scenario 映射、发布框架检查均通过。定向 Node 测试通过 21 项，覆盖 Registry、目录与发布。首次宽范围 Host 测试存在既有失败，最终定向验证保留其实际结果。最终重跑的 31 项失败在换包前的缓存构建中逐项复现，见 `.runtime/host-regression-{baseline,candidate}.log`。另有三项安装材料断言在换包前后均失败，见 `.runtime/baseline-cached-tests.log`。
- 原生 App 的生产入口确认已安装 Codex 2.6.0，连接、认证、模型目录均就绪。使用连接声明的 `gpt-6-sol`，两条输入在首轮运行时进入 Pending，三轮依序正常结算且真实输出匹配。默认调试栈在旧 `send_agent_message` 拒绝处发生 Tokio 栈溢出，见 `.runtime/native-queue-gpt6-sol.log`。复跑保持原断言，使用 `RUST_MIN_STACK=16777216`，并在重启后经正常工作区入口触发模型发现。FIFO、两种旧发送入口拒绝、取消重启和待发时停止 Host 两个场景均通过。两种重启都保留 Suspended，显式恢复后恰好一次完成。证据为 `.runtime/native-queue-final.log` 及其 `result.json`。本项覆盖原生 Tauri IPC 和真实 Codex，未测默认栈崩溃根因、UI 交互或任意崩溃模式。
- 隔离真实 CLI 和 App 后端的 Reviewer 各七个场景均通过结构断言，正式提交经真实 MCP Bridge 返回绑定回执并从项目 SQLite 回读。另有受控 Host 单次允许与越界零执行证据。语义复核、原生 App Ready 流程和 Human 治理确认独立于这些证据。证据为 `.runtime/host-reviewer-live-upstream.log` 和 `.runtime/host-reviewer-live-upstream-app.log`。
- 公开 npm 的目录 stable 查询返回 404，本轮的目录回读发生于隔离 Registry。
