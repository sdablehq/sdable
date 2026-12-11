## Why
Sdable 要在同一页面操作不同 Agent。会话操作具有共同含义，执行入口有两种形态：ACP 连接使用协议请求和协商能力，官方 SDK 使用客户端、原生执行句柄与事件流。现行契约把本地 Agent 的正式接入限定为 ACP。
## What Changes
把 Provider 实例的正式执行路径扩为 ACP 或官方 SDK。Host 按注册项建立绑定，以同一组业务操作驱动两种运行时。保留现有 ACP 握手、会话身份及失败恢复承诺。Cursor 的具体 SDK 映射由其成员方案交付。