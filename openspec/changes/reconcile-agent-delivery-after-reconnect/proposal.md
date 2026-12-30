## Why

重连后请求编号可能重用，用户需要辨别旧轮次的结果与新连接的状态。

## What Changes

对照上游断连及请求回收行为，验证并补齐 Rust 路由隔离和 Sdable 的结算边界。

## Proven

沿用每条连接独立的 Rust Routes 与现有 Turn 结算，参照 Orca 的投递、回执和恢复边界。测试先覆盖编号复用和旧连接退出，仅在发现状态串用时增加隔离机制。

参见[连接层源码对照](../../../docs/plans/agent-connection-sources.md)与[设置取舍](../../../docs/plans/agent-settings-replacement.md)。

## Impact

涉及 agent-collaboration/turn-settlement。连接基础层限定为 Rust，保留现有凭据存储与配置兼容性。不得引入上游 TypeScript 模块或额外的 Node 服务。
