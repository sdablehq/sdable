## Why

目标分支持续接收 Change 时，已保存的 Draft Definition 可能不再适用于启动所选的精确 commit。当前启动已执行 OpenSpec 校验，却把明确的内容冲突作为通用启动故障报告。Human 无法从启动检查或托管任务直接区分需要修订方案和校验器无法得出结论。

## What Changes

- 在 Draft 首次启动的既有预检中提供 OpenSpec 检查，人工和托管共用同一结论。
- 明确区分通过、不适用、需要修订和检查失败。需要修订时保留 Draft 和具体 issues，沿用现有 Definition 修订和重新启动入口。
- 托管从原启动结算投影该检查，沿用现有工作组、阻塞组、补位和防重规则。

## Capabilities

### Modified Capabilities

- `managed-execution`：Draft 首次启动的 OpenSpec 检查和结果回读。
- `change-orchestration`：投影启动检查并按原容量规则结算。

## Impact

受影响的是 Desktop Host 首次启动、持久启动回执、托管结算和桌面检查展示。Running 后的 Resume、WorkRound、Definition 确认和 Accept 不改变。
