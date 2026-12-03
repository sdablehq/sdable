## Why

托管在 Change 已由 Human 推进后仍保留旧失败和等待原因。原等待恢复规则使托管与 Change 成为当前阻塞判断的两个来源，历史错误也持续展示为当前问题。

## What Changes

- 当前状态由已提交的 Change、Coordinator、验收资格及原操作事实推导，人工临时工作结束后重新观察。
- 复用提交后通知、按身份合并唤醒和现有读取入口，禁止新增周期轮询、空闲扫描或界面刷新触发重复 Git 检查。
- 失败历史与当前适用诊断分开投影；同依据失败等待明确重试，未知效果按原操作对账。
- 相关 active delta 同步人工工作结束的规则，保留既有 worker 结算交接。

## Impact

- `change-orchestration` Current 及相关 active delta。
- Core 托管分组、Host 状态观察与验收调度、桌面托管投影。
- 本任务按外部工程工作执行，独立 CR 不等于 Human Accept。
