# 统一 Agent 历史读取契约与原生锚点适配

状态：Proposed，2026-11-05。Run 实现与受控验证已开始；不安装或发布连接器、不推广 Current，也不推断 Definition 确认、Human Accept 或 Release。

## Why

当前 `list_agent_events` 把全部 Provider 送入原生范围读取入口；`native_history.rs` 在 Provider 不是 Codex 时直接返回 Unsupported。其页面请求和身份解析还绑定 Codex 的 Turn/item 结构。Claude Code、OpenCode、Cursor 即使有自己的历史读取能力，也无法通过这个入口。对官方 `claude-agent-acp` 的源码与本机制品探测进一步确认：当前官方版本可用 `session/load` 完整回放，但尚无消息分页扩展；SDK 的 `limit/offset` 仍先读取并解析完整 SessionStore，不能作为有界分页交付。

已确认的产品方向是 Agent 持有普通正文、Sdable 只在 Host 内存投影。Codex 使用分页读取；Claude Code 在官方分页契约交付前使用明确完整回放，交付后优先分页；OpenCode 与 Cursor 明确使用完整历史回放；界面继续有界展示。公共契约必须由共同语义提炼，各 Provider 分别映射自己的真实锚点，不能把某一家结构改名后当作通用结构。

## What Changes

- 在既有 ACP 连接与唯一历史入口下区分分页读取、完整回放、仅可恢复上下文和不可读取；Host 依据当前连接声明、已实现的协议契约及本 Change 的适配策略确定实际可用操作，不按厂商名推断能力。
- Codex 使用公共契约下的原生分页。Claude Code 在官方连接器声明并经验证的分页契约可用时优先使用分页；当前官方交付只声明标准 `session/load`，因此使用其明确完整回放，不把 SDK slice 冒充分页。OpenCode、Cursor 使用标准 ACP 完整回放。完整回放是协商阶段选定的独立模式，不是分页错误后的降级；任一路径失败均保留原范围、原身份和实际原因，不切换读取模式。
- 公共分页契约表达原会话、请求范围、消息顺序、完整性和续读边界；原生消息、Turn、item 与工具身份由所属连接器验证和映射。消息分页不自动授予精确 Turn 刷新。
- 保留一个 HistoryCache、读取租约、错误链和展示窗口。完整回放只进入 Host 内存，收到成功响应且验证完成后发布；前端仍按同一缓存代次取得有界页面。
- 替换现有 Codex 专用的公共范围页面契约，删除其旧生产/消费入口；Codex 原生调用保留在其适配器中。旧连接器缺少新契约时明确不可用，不兼容读取、不静默回退。
- Claude 当前经官方连接器的明确 `session/load` 完整回放纳入，不把 SDK 的内存切片冒称分页；分页沿现有官方上游连接器交付边界推进，在真实有界 I/O 和稳定锚点交付前仅保持分页未接通。本 Change 不自行新增派生包或让 Host 直连 SDK。

## Capabilities

### New Capabilities

无。只扩展现有会话与连接能力，不新增历史服务、持久消息库或另一套会话生命周期。

### Modified Capabilities

- `agent-conversation`：新增公共历史分页契约；完整修改「原生对话事实沿同一身份传递」「原生历史按请求范围读取」「对话替换不保留旧运行旁路」，保留原 Scenario 并补充多 Provider 模式与失败场景。
- `agent-connection`：新增历史读取模式的能力协商与连接失效边界，继承 ACP 唯一连接、原会话恢复、冷恢复权限与闲置资源责任。

## Impact

- 后续实现 owner：Host 历史命令、runtime/Provider 适配、HistoryCache 与现有历史展示调用方；Codex 连接器；Claude 官方上游连接器的分页接口扩展与实际制品验证，以及当前完整回放路径的真实 Agent 验证；既有 Catalog 和 native/live 验证入口。
- 不改变普通正文所有权，不引入正文持久化、跨 Agent 历史迁移、背景自动重试或第二消息存储。现有治理锚点与 Core 顺序不由原生页面重新解释。
- `delegate-conversation-history-to-agents` 继续拥有正文/治理事实划分，其重叠读取条款同步引用本契约；`bind-codex-connector-to-sdable-release` 继续拥有目录、安装与发布，本提案不改变 Claude 使用上游原包的约束。
- `stream-session-updates-incrementally`、`fix-session-read-revision-race` 与 `fix-input-image-presentation` 的实时、已读和图片语义保持。子会话、治理材料和精确 Turn 调用方使用同一能力结果，不因整会话可读而补造精确定位。
- 已有 Current 的「缺少原生分页不回退全量」被本 delta 精确修改为「已选分页不降级；明确完整回放可用」。Current 本轮保持不动；实施及收口按 [tasks](tasks.md) 顺序完成。

设计与来源见 [design](design.md)，逐 Scenario 计划见 [coverage](coverage.md)，实际文档校验与未验证范围见 [verification](verification.md)。
