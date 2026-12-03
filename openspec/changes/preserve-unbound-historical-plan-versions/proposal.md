## Why

Project 53→54 把缺少历史准备绑定视为无法确定方案归属。真实 layout-53 可以保留 v31 起明确未知的准备绑定，同时仍通过 Session 的旧单一方案确定唯一归属，导致升级阻塞。

## What Changes

- 允许迁移唯一归属已知、准备绑定未知的历史版本，保留原确认资格、保存命令及回执。
- 继续阻断无法证明归属、已有绑定冲突或保存命令关联不一致的来源。沿用原升级步骤、事务、备份和恢复机制。

## Capabilities

### Modified Capabilities

- `storage-compatibility`：明确 Project 53→54 对历史版本的迁移和拒绝条件。

## Impact

Core 的 Project 53→54 转换与相邻迁移验证。使用真实失败快照的隔离副本验证，正式数据不参与验证。
