## 原生映射接入前探查

- 2026-11-17，在临时工作区直接启动本机 OpenCode 2.2.5 和 Cursor CLI 的 ACP。OpenCode 声明图片和 `embeddedContext`，没有声明会话 `systemPrompt`。Cursor 声明图片，`embeddedContext` 为 false，会话能力只列出 `list`。
- OpenCode 2.2.5 使用隔离的本地模拟模型，普通文本和 assistant-only 文本使用不同合成标记。模型共收到两个请求，第一个只含正文标记，第二个同时含上下文和正文标记，ACP 返回带合成回答的 `end_turn`。新 ACP 进程的 `session/load` 在用户消息中只回传正文标记及 Provider 消息 ID。派发过程中未观察到对应用户消息 ID，也没有在恢复中读回 assistant-only 标记。本结果证明该版本的上下文入口和原生消息隔离；未证明 Sdable Turn 绑定或完整产品交付。
- 检查本地保存的 Claude Code ACP 0.79.0 发布包，确认 `systemPrompt` preset、SDK `options.settings` 转发和连接器生成用户输入 UUID 的实现。用同版本连接器、Claude Code 2.1.318 及本地模拟模型，在同一会话发送两次相同正文，改变 `UserPromptSubmit` 上下文。两轮主回答请求均含固定 append 和当轮标记，第二轮同时保留第一轮标记。新 ACP 进程重开后返回两条相同正文和不同 UUID，用户消息不含 Hook 标记。活动 SDK user 事件携带 UUID，本探针未逐一核对 UUID 相等，也未覆盖图片、取消和故障恢复。
- 核对 Codex ACP 2.6.0 和 Codex 0.166.0 的上游发布文档及对应 Hook 源码。未执行 Codex 的新投递路径，也未启动 Cursor Agent SDK。

2026-11-17 补充 ACP v1 文档尽调，按当前目录核对 Codex ACP 2.6.0 和 Claude Code ACP 0.106.0，并对照本机 OpenCode 2.2.5、Cursor CLI 2026.09.02 的既有探针。上游版本化文档确认 Codex Hook 传入及信任契约、Claude 会话 Hook 入口。OpenCode 的 assistant-only 投递已有文档及探针支持。Cursor 的会话启动补充由通用 Hook 文档描述，尚无它在当前 ACP 路径上的保证。四家的文档上限、身份缺口和引用见 [design.md](design.md#acp-v1-原生上下文尽调)。本次尽调未运行新的 Provider 派发或改变运行路径。

## 已执行

- 2026-11-17，启动本机真实 OpenCode 2.2.5 ACP v1，使用隔离临时目录和本地合成模型发送 assistant-only 块、仅含回放信息的兼容帧及普通正文。模型请求包含正文和补充，发送返回 `end_turn`。重新启动连接器并加载同一原生会话，用户消息带 Provider `messageId`，无补充标记，帧内指令和上下文为空，按兼容字节边界提取的正文与发送一致。该探针直接调用连接器，覆盖的是成功派发和原生冷重开。
- 独立 CR 找到 OpenCode 2.2.5 先持久接纳 synthetic context 后接纳正文。版本化会话契约明确中断保留待处理输入，因此该成功探针不足以证明失败后隔离。已撤回实验性的生产切换。Sdable Host 重开、界面、图片、预设与真实失败恢复未通过该探针验证。 [OpenCode 2.2.5 派发流程](https://raw.githubusercontent.com/anomalyco/opencode/v2.2.5/packages/cli/src/acp/turn.ts) · [OpenCode 2.2.5 会话契约](https://raw.githubusercontent.com/anomalyco/opencode/v2.2.5/specs/v2/session.md)

- 四个受影响 Change 的 OpenSpec strict 校验通过。当前 Scenario 解析和声明式映射测试通过。源码行数检查通过。
- TypeScript 覆盖 12 个项目、1465 个维护源码。共享聊天、历史、队列和 Scenario 定向 Vitest 共 132/132。生产聊天浏览器夹具定向 4/4，覆盖首轮单一等待、终态无刷新、当前 Session 停止、Enter 默认 Steering 和侧栏滞后。
- Rust Host 受影响测试 83 通过、1 失败、3 个真实 Agent 用例默认忽略。新分块、旧帧、原生时间、协商和队列失败恢复检查通过。
- Codex CLI 和 App 内置后端通过独立 ACP 安全引导和取消。真实 Rust Host 的 Codex CLI 和 App Steering 与历史发布用例均通过。CLI 默认模型 gpt-6.1-sol 被测试账户拒绝，临时启动参数选择已发布的 gpt-6-sol 后通过，未修改账户配置。Claude Code 真实 Host 注入、读取实际回答和空闲保护用例通过。
- Codex、Claude Code 和 Cursor 的真实双文本块回放通过。OpenCode 真实进程与合成本地模型双块送达、重开回放通过。已配置 OpenCode 账号的推理请求返回认证错误。

## 基线与范围

- `ProjectEntryChatContent.idle.browser.vitest.test.tsx` 的空白会话预热用例在原提交和本次广测都观察到 `prepare_changes_draft_transport`。本次广测 150 通过、1 失败。
- 原提交与本次扩展测试均出现两项 establishment 夹具缺少 `get_application_configuration`，以及两项 Catalog 测试引用已删除的 `connectors/codex/scripts/build-codex-acp.ts`。
- Rust `reopened_authority_work_and_session_owners_reassemble_original_operation_without_replay` 在修改前二进制和本次测试都于重开后读不到执行记录，失败发生在第二次派发前。
- 原生命令登记检查仍报告原提交已有的七个无调用注册。当前修改的命令调用没有新增失败。
- 独立 ACP、Rust Host 和 Chromium 分别执行。当前结果未覆盖重新打包的 Sdable 安装版界面。

## 乐观输入的写入反馈（2026-11-19）

- OpenSpec strict 校验和桌面应用 TypeScript 检查通过。Scenario coverage 矩阵按 Current 生成，本次 Proposed 场景的对应测试记录在 coverage.md。
- 最终串行运行共享聊天、时间线窗口、项目聊天入口、队列状态和项目会话动作六个 Vitest 文件，126/126 通过。Chromium 对明暗主题实际计算的气泡底色、接纳后仍灰、正式序号或同身份正文后变色、同轮两次 Steering 分别确认、普通与预设首条跨建会保持原节点及预设展开状态做了验证。
- 回放已有真实 Codex Host 的实时及冷读会话材料，两次均以相同用户消息 ID 清除对应的待写入反馈，首条正式序号为 0。本次未新启 Provider 会话或运行原生安装包。
- 较早的扩展测试曾间歇报出旧接续正文和较早 Part 尾部尚未显示；这两条用例的断言保留，最终串行运行均通过。
