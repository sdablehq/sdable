# 部分展示条款推广 Current

2026-10-09，用户要求推广已合入 init 的紧凑会话呈现。以下完整展示 Requirement 已收敛到 Current，并从本 Change delta 移除，避免后续归档覆盖已成立的 Scenario：

- [会话呈现](../../specs/agent-conversation-presentation/spec.md)的「恢复对话合并可定位治理事实且不重复绘制」：3 个 Scenario。
- [子会话](../../specs/agent-subagents/spec.md)的「子详情仅供查看并保留父交互现场」：采用 decouple-subagent-summaries 的完整 7 个 Scenario，保留本 Change 原有 4 个 Scenario，并承载精确 Turn 及只读历史重取。

Provider 历史所有权、持久化、输入结清、连接恢复等其他 Requirement 继续 active。本次不对它们整体推广或重写历史证据。原 coverage 保留历史映射，具体 Current 合并、Catalog 与验证结果见统一推广记录。真实 Agent／原生测试由用户继续，尚无完成结论。

## 2026-10-17 Session 公共提交基线继承

用户授权将 `unify-session-message-submission` 的两个完整 Requirement 推广 Current。本 Change 的消息来源与队列条款继承公共提交边界及 3 个新 Scenario；普通正文由 Agent 持有、Core 只保留未决输入和治理锚点的自身差量保持 Proposed。既有 Scenario 不删除，未将本 Change 整体推广。实现提交为 `4ba27a5c790fd1aae68e033ac458676edbca7791`，实际证据与限制见推广记录。

## 2026-11-11 正文与重新进入的边界

导航场景引用既有 Agent 正文权威和进程内展示缓存。已打开会话的窗口焦点及可见性变化只消费现有缓存和实时更新，不启动 ACP 历史读取。重新打开或切换到已有会话仍执行 agent-conversation 的有界最新页读取。重开、浏览器进程重启、前台恢复与实时更新的三个浏览器回归通过，覆盖受控 IPC。

[Zed 的打开路径](https://github.com/zed-industries/zed/blob/main/crates/agent_ui/src/agent_panel.rs#L4217-L4266) 对已显示或保留在内存的会话直接复用视图。Sdable 保留自己的有界重新进入读取，并将它与窗口重新聚焦分开。普通正文仍只来自 ACP，其他历史读取差量仍待对账。
