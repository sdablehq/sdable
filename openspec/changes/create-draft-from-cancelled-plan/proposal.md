## Why

Cancelled 保留了方案。Human 需要用其中的内容开始一个新的草稿，同时保留原记录以供查阅和移除。

## What Changes

- 在 Cancelled 详情提供「用此方案新建草稿」。
- 复制保留的方案内容，通过一次 Authority 事务创建具有新身份和创建时间的 Draft。
- 使用原创建命令回执处理重试。

## Capabilities

### Modified Capabilities

- `change-definition`：从保留的方案创建 Draft。
- `authority-persistence`：按明确创建命令区分这条路径的重试与新操作。
- `workspace-navigation-presentation`：从 Cancelled 详情发起并打开新草稿。

## Impact

涉及 Core 创建事务、Desktop Host 命令与 Cancelled 详情操作。原 Change 及其记录继续保留。
