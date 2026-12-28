## Why

Codex 启动探测完成后会释放临时连接。此时用户可以发送，Composer 却提示「尚未就绪」并要求连接。共用提示栏缺少说明文字时，操作也会挤在左侧。

## What Changes

沿用现有发送准入与按需连接。参考 Orca 的[空闲会话读取测试](https://github.com/stablyai/orca/blob/43e6a6e9ccddb2cee0b6af616342ecb47bed9435/src/main/native-chat/agent-session-wire/host/structured-agent-session-open-chat.performance.test.ts#L207-L224)与[发送时启动流程](https://github.com/stablyai/orca/blob/43e6a6e9ccddb2cee0b6af616342ecb47bed9435/src/main/native-chat/agent-session-wire/delivery/structured-agent-session-delivery-loop.ts#L189-L212)。按工程原则归为 Proven。提示栏布局遵循 Sdable 输入框宽度和按钮规范。

## Impact

桌面 Composer 的提示和交互面板共用一个外观和布局，保留各自内容与操作。Agent 设置仍显示实际连接状态。保留原有启动探测、消息队列、认证、模型与发送校验，不增加自动连接或重发。
