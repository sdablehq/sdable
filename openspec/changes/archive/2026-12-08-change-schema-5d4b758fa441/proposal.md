## Why

Definition 修订在确定工作流前扫描 Context 文件。固定身份读取失败时，工具发布还可能按历史材料形态推断工作流。

## What Changes

Host 在修订、Ready 校验、Accept 预检和归档恢复时核验 Change 固定的 schema 身份，按该修订的材料契约读取和校验文件。 修订工具发布与提交校验使用同一份解析结果。工作区文件的读取范围由操作目标与材料契约共同决定。

## Capabilities

### Modified Capabilities

- `change-definition/revisions`
- `project-governance/context-relationships`

## Impact

变更涉及 Host 的修订工具、文档指纹采集、Ready 校验、Accept 预检、归档和恢复。