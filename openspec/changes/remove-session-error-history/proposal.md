## Why

错误应在发生的会话和操作处处理。独立错误历史视图没有生产流程职责。

## What Changes

- 删除会话错误历史视图、Host 注册和专用读取重试。
- 保留当前轮次错误提示、原诊断、关闭偏好及既有恢复动作。

## Impact

- Affected specs: agent-conversation-presentation, agent-tool-access
- Affected code: 桌面会话视图装配、轮次读取与对话
