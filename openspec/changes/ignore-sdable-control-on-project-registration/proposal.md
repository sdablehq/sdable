## Why

首次接入会在源码根生成本机控制目录。目录内已有规则只覆盖运行材料和工作树，控制文件仍可能出现在 Git 的普通添加范围内。

## What Changes

- 在 Human 同意后的首次注册流程中，为目标仓库建立根目录 `/.sdable/` 的本地排除规则。
- 保留已有排除规则、项目源码和 Git 索引。接入失败沿既有边界报告并允许重试。

## Capabilities

### Modified Capabilities

- `project-management`：首次接入的本机控制目录忽略规则。

## Impact

Host 注册流程与 Git owner。公开源码快照仍须独立检查已跟踪文件。
