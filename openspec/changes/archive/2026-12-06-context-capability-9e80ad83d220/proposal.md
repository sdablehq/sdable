## Why

Sdable 的方案流程缺少创建一级 Context 的入口。需要划出新职责边界时，Agent 无法提出这个域，也无法让同次新增的 Capability 归属它并交给 Human 一起审阅。

## What Changes

- `change-definition/project-plans` 支持单独提出新 Context，也支持同次提交该域下的 Capability。审阅页展示本次新增的域、声明原文及所属能力的 Spec 差量。
- `change-lifecycle/acceptance` 将已审阅的新域及其适用的行为归档结果发布到同一目标提交。

## Impact

方案工具、版本存储、审阅界面与 Host 材料物化共用同一份声明。归属和跨域引用沿用 `project-governance/context-relationships`。