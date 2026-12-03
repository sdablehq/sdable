# 修复输入图片的预览与消息展示

## Why

图片已通过现有附件适配器发送给 Agent，但 Composer 使用的 assistant-ui 0.15.4 `unstable_Thumb` 只显示扩展名。Host 实时输入事件只接收正文，回放又把图片块拼进 Markdown 字符串；用户消息默认文本 renderer 无法显示图片。发送成功不能证明 Human 能检查已发送内容。

## What Changes

- Composer 直接从现有附件 runtime 的 File 或已完成 image content 预览图片，正确释放 object URL。
- Host 在实时、队列引导及 Provider 回放的同一输入事件上投影真实图片源，正文保持原文，不把图片字节混入文本。
- Codex Provider 在回放边界将原生内嵌图片字段及完整内嵌图片标记保留为 ACP 类型，覆盖正常读取与既有 event-message fallback。
- 用户消息沿现有 assistant-ui 图片 renderer 显示图片；不可加载的图片提供局部不可用状态，同一失败不因刷新反复加载或产生全局错误。
- 保留提交准入、未接纳恢复、队列编辑及 Provider 历史身份边界。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-input-presentation`：草稿图片预览与失败恢复。
- `agent-conversation`：真实图片随原输入事件投影，Provider 未返回的内容不伪造。
- `agent-conversation-presentation`：用户输入图片显示与有界失败。

## Impact

外部工具按 manual-governed 流程施工。`SessionEvent` 的图片是 Host 进程内历史及 IPC 展示数据；Core 仍只持久化现有输入锚点，队列沿用已有 images 字段，不建立正文或附件存储，不修改数据库结构及版本。相关 active Changes `delegate-conversation-history-to-agents`、`build-test-workbench`、`surface-agent-initialization` 保持各自接纳、队列、连接责任。未推广 Current、未确认 Human Accept、未发布。
