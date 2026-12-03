## Why

聊天流把 Provider 已验证的公开推理摘要整段作为加粗斜体正文呈现。短状态标题持续堆叠，长正文在推理结束后仍占据阅读空间。

## What Changes

- 复用原位活动组封面展示当前公开摘要标题。后续活动、摘要完成或轮次终态撤下过期标题。
- 公开摘要正文进入共享活动详情。仅标题的摘要结束后不产生独立行。
- 保留 Markdown、长正文范围读取、原始 Part 身份、答复复制边界及 Steering 的既有顺序。

## Capabilities

### Modified Capabilities

- `agent-activity-presentation`：状态文案来源、结构化摘要及详情展开条件。
- `agent-conversation-presentation`：摘要活动与整轮过程及分段的关系。

## Impact

仅调整共享聊天投影。以 Codex Desktop 26.1111.21308 的状态标题与折叠方式为参考，通过 Sdable 既有状态与明细组件实现。相关 active Change 中重叠的条款引用此差量的公共投影规则。Current 保留既有基线，工程验证不表示 Human Accept。
