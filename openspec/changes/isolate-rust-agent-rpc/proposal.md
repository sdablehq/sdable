## Why

当前 JSON-RPC 分类和写帧依附 Desktop 的 Turn 消息。对端使用与本地相同的编号时，错误归类会提前完成请求。

## What Changes

将逐行写入和消息分类移入 agent-transport。Host 保留协议方言、错误脱敏和业务事件。

## Proven

直接复用现有 [Rust 路由与逐行读取](../../../crates/agent-transport/src/lib.rs)，从 Host 提取分类和写入。对照 T3 的反向调用与协议帧回放，覆盖同号反向请求与错误响应。保留现有 serde_json 依赖，Host 负责协议错误脱敏。

参见[连接层源码对照](../../../docs/plans/agent-connection-sources.md)与[设置取舍](../../../docs/plans/agent-settings-replacement.md)。

## Impact

涉及 agent-collaboration/provider-protocol。连接基础层限定为 Rust，保留现有凭据存储与配置兼容性。不得引入上游 TypeScript 模块或额外的 Node 服务。
