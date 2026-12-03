## Why

托管启动的后台 worker 仍在返回启动结果时，驱动可能对同一操作按 Action 回执结算。两条路径提交不同结果时，Core 正确拒绝重写终态；成功启动仍可能触发 40502 并暂停托管。Prepare Accept 和 Accept 也共用这个 worker 与驱动的交接边界。

## What Changes

- 后台 worker 持有原操作时，由该 worker 结算；驱动继续观察其他任务。
- worker 退出后，驱动按原 ID 回读，保留已结算结果，仅对仍未结算的操作继续原有对账。

## Impact

- 受影响能力：`change-orchestration` 的原操作对账和已提交事实观察。
- 受影响实现：Desktop Host 托管驱动和受监督 worker 的结算交接。
