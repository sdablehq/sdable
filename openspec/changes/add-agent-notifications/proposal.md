# 让 Agent 在原会话中获知相关变化

## Why

用户让 Agent 在独立工作区改动时，另一段工作可能已经合入同一目标分支。Agent 需要知道原来的判断依据发生了变化。独立 Observer 也会在主 Agent 工作期间完成一批记录，等待主 Agent 复核。用户希望继续当前任务，无须转述这些变化或额外发一条消息。

## What Changes

- 新建面向 Agent 的主动通知能力。业务方指定哪个会话需要知道什么变化、最早何时有用。运行时选择当前连接可以使用的投递方式。
- 第一个适配器使用受管 Codex 和 Claude Code 的工具完成 Hook。无合适机会时沿用下一自然回合的补充上下文。未来可以按连接替换为原生 MCP Events。
- 第一个场景迁入 Observer 的辅助复核，保留下一自然回合的约定。第二个场景在独立 Workspace 的目标分支前进时，尽早告知正在工作的 Agent。
- 不伪造用户消息、不自动启动回合、不用 Steering 重写正在回答的问题。通知不授予写入或合入权限。

## Capabilities

### New Capabilities

- `agent-collaboration/agent-notifications` 负责按会话、时机与连接能力交付变化，支持可替换的投递方式。
- `execution-workspace/session-workspaces` 负责普通项目会话创建、复用和查询独立工作区的 MCP 工具。
- `execution-workspace/target-notifications` 负责识别仍有关联的工作区及其实际合入目标的变化。

- `agent-collaboration/direct-work` 承接尚未推广到 Current 的 [按 Spec 影响分流](../route-change-discussion-by-spec-impact/specs/change-definition/spec.md) 两条直接修改承诺。归档时以此处的完整条款为准。具备工作区工具时，在独立工作区内实施，提交、合入等待用户指示。

### Modified Capabilities

无。Observer 复用 [观察不干扰对话](../capture-project-ideas/specs/project-ideas/spec.md) 的辅助复核场景。

## Impact

影响桌面 Host 的回合材料组装、Observer 复核交付、工作区 MCP 与受管 ACP 适配器。复用现有托管 Git 和工作树核验。缺少有效绑定时不推测归属。界面展示、合入工具、清理及 Spec 影响分流方式的调整另行设计。
