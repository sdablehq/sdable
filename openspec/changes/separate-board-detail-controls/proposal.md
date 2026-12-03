# 区分 Board 与详情操作

## Why

Board 用来推进单个 Change，详情负责 Change 的其他阶段操作。将两处动作分开，并减少为已移除的项目级 Stop All 发起的读取。

## What Changes

- 接过 Sdable Change `change:7bf372bfafed` 的操作分区、Board 与 Header 动作差异及 Running Play 恢复边界。
- Board 的 Running 卡片只显示 Coordinator Play/Stop。详情保留当前 Change 的组合停止。
- Board 页头不提供项目级 Stop All，也不读取它的展示资格。

## Impact

影响 `change-workspace-presentation`、`workspace-navigation-presentation` 与 `managed-execution` 的操作入口和实际读取范围。
