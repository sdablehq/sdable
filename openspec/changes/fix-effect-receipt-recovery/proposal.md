# 修正 Effect 回执导致的项目重启误拒绝

## Why

当前 Prepare 命令持久保存当时的 `Prepared` 响应，Effect 结算则更新独立的当前状态。启动恢复将两份记录的 state/result 相等当作当前格式条件，导致正常成功或失败结算后的项目被误报为退役协议，需要离线转换。

## What Changes

- 明确原命令响应与 Effect 当前状态的责任边界，保留幂等响应及当前结算事实。
- 启动恢复只保留真实退役协议的拒绝条件，移除历史响应与可变当前状态的相等要求。
- 在 Repository 邻近验证实际 Prepare、结算、提交失败重试和重启路径，保留真实退役 Effect 拒绝测试。

## Impact

仅修改 Core Authority 的启动准入与对应测试，不变更持久结构、版本、历史回执或转换链。Host 继续调用同一恢复入口并投影原错误。相关 active Change `consolidate-storage-and-unify-upgrades`、`remove-source-fingerprint-gates`、`align-evidence-review-contract` 的集合维护、版本与来源边界保持。

本次是外部手工治理开发；测试和 commit 不代表原生 App、真实 Agent、Human Accept、Current 推广或发布。
