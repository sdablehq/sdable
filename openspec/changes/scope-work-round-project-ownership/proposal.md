## Why

项目库 owner 已确定整个 WorkRound 域的项目归属。逐行项目身份与索引前缀重复了这个归属。

## What Changes

- 移除轮次、提交、交接、播放状态和 blocker 的冗余项目列。
- 保留库内身份、唯一约束、轮次排序以及 worker/reviewer 定位索引。
- 已登记的离线迁移仍验证各自的准确来源布局。

## Impact

- Affected specs: storage-compatibility
- Affected code: WorkRound SQLite storage and read projections
