## Why

安装、认证、模型探测和实时连接具有不同的有效期。需要让用户能核对当前选择与实际启动的依据。

## What Changes

在 Rust 端为设置详情与启动共用选择来源和失效条件，在现有设置外壳提供验证和修复入口。

## Proven

复用现有连接分层、认证回读、模型发现与版本核对。参考 Orca 的就地修复、Zed 的来源区分及 T3 的实例状态。需要追加验证跨选择的探测乱序以及用户重启后的实际启动结果。

参见[连接层源码对照](../../../docs/plans/agent-connection-sources.md)与[设置取舍](../../../docs/plans/agent-settings-replacement.md)。

## Impact

涉及 agent-collaboration/connection-preparation。连接基础层限定为 Rust，保留现有凭据存储与配置兼容性。不得引入上游 TypeScript 模块或额外的 Node 服务。
