## Decisions

Core 复用既有 AgentInput，随提交确定用户正文、附件和适用指令。Host 沿用现有会话身份、权限与派发流程。公共层按内容来源组织一次提交，具体交付手段由 Provider 决定。Provider 从原生历史还原可见消息，界面按角色和顺序展示。

| Provider | 发送 | 回放 |
| --- | --- | --- |
| Codex | 正文及附件走普通 prompt，固定指令走 systemPrompt.append，当轮上下文走 UserPromptSubmit.additionalContext。 | 读取原生用户内容块。 |
| Claude Code | 正文及附件走普通 prompt，固定指令沿用 SDK 会话指令，当轮上下文走 UserPromptSubmit.additionalContext。 | 读取原生用户内容块。 |
| OpenCode | 同一 session/prompt 内，正文用普通 text，内置指令用 annotations.audience 为 ["assistant"] 的独立 text，附件按原生格式发送。 | 读取原生可见历史。 |
| Cursor | 在同一 prompt 的首个文本块中用 <sdable>…</sdable> 包裹转义后的内置上下文，后续块保留用户正文及附件。 | 即使原生历史合并文本块，也按原提交的正文边界剥离自有包和块间分隔；保留用户自己输入的同名标签和换行。 |

OpenCode 交付契约见 [官方 Prompt content 文档](https://opencode.ai/docs/cli/acp/#prompt-content)。