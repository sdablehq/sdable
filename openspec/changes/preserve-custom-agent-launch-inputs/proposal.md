## Why

旧表单会裁剪参数、丢弃非法环境行，并在新增同一标识时替换已有配置。

## What Changes

沿用配置版本与 Rust 启动路径。修复已有设置表单对参数和环境的编解码，补充拒绝提交与子进程回归。

## Proven

对照 T3 的参数行和 Zed 的重复键场景，沿用 Sdable 的编辑控件、Host 配置版本与启动器。普通值继续逐行编辑，已包含空参数或换行的字段用 JSON 字符串数组往返，避免改变已有值。测试覆盖保存请求和独立 ACP 测试进程。

参见[连接层源码对照](../../../docs/plans/agent-connection-sources.md)与[设置取舍](../../../docs/plans/agent-settings-replacement.md)。

## Impact

涉及 agent-collaboration/connection-preparation。连接基础层限定为 Rust，保留现有凭据存储与配置兼容性。不得引入上游 TypeScript 模块或额外的 Node 服务。
