## Why

Session Rail 蓝点曾依赖历史已读写入和未读计数。分页与项目缓存的覆盖范围不同，导致打开会话后蓝点可能持续存在。

## What Changes

- 将 Session Rail 蓝点替换为当前桌面界面内的后台完成待查看状态。
- 当前会话进入前台即清除，重启清空。
- 保留独立的运行、错误与人工待办指示。

## Capabilities

### Modified Capabilities

- `workspace-navigation-presentation`

## Impact

桌面 Session Rail、现有 Turn 更新订阅、会话前台选择及其 Scenario coverage。
