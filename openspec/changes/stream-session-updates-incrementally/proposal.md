# 按事件与内容增量更新 Session

## Why

运行中的长 Session 同时承受无变化的 Turn 状态轮询、整 Turn 正文推送和历史展示重复转换。折叠详情仍挂载 Markdown/工具内容，耗时计时也触发整个 Thread 更新，工作量随已有内容增长。

## What Changes

- Host 在 Core Turn 成功提交后推送带原 revision 的状态；前端先订阅再读取快照，并在重新可见或显式恢复时补读，删除持续轮询。
- Host 历史缓存生成稳定消息/Part 身份的增量，只发送变化 Part 和追加文字；页面快照携带进程内消息版本，重复、旧增量无效，缺口通过已有历史读取恢复。
- 前端复用未变化消息和 Part 的展示结果、稳定消息转换入口；计时独立更新，折叠过程和工具详情按需挂载。
- 保留 Provider-neutral ACP、Agent 正文所有权、Core 生命周期与持久错误身份。没有存储版本或 Agent 输入协议变化。

## Capabilities

### Modified Capabilities

- `agent-conversation`：事件通知、增量接收和快照恢复。
- `agent-conversation-presentation`：有界渲染影响及可恢复披露。

## Impact

修改 Host SessionController 提交/历史投影、Tauri 消息载荷、前端 Session/Thread 投影及邻近测试。既有 `delegate-conversation-history-to-agents`、`fix-session-read-revision-race` 的 Proposed 约束继续有效。本次是用户授权的外部工程施工，不创建 SDable Draft，不推断 Definition 确认、Ready、Human Accept 或发布。
