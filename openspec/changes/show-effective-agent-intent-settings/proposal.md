## Why

用户需要从用途配置直接判断哪个连接将被使用，特别是默认顺序和显式选择产生不同结果时。

## What Changes

复用 Core 资格判断，显示生效项、被跳过项及原因，提供回到具体连接的入口。

## Proven

复用 Sdable 既有用途选择、资格和会话绑定。T3 的实例禁用会清理部分偏好，Sdable 仍需解释失效的显式引用。用同一配置比较预览、派发和修复后的选择。

参见[连接层源码对照](../../../docs/plans/agent-connection-sources.md)与[设置取舍](../../../docs/plans/agent-settings-replacement.md)。

## Impact

涉及 agent-collaboration/intent-selection。连接基础层限定为 Rust，保留现有凭据存储与配置兼容性。不得引入上游 TypeScript 模块或额外的 Node 服务。
