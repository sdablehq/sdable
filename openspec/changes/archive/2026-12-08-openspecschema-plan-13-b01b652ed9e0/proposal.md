## Why

项目选择、MCP 和 Host 各自以 schema 名分类，退役的 Sdable 名称可投影成官方工具。直接前序为空。

## What Changes

在 Core 解析 OpenSpecSchema，由 Settings 选择、MCP 工具发布和 Host 登记共用材料契约，Plan 版本保存精确绑定。

## Capabilities

### Modified Capabilities

- `change-definition/project-plans`

## Impact

OpenSpecSchema 是已解析修订的不可变值对象。Core 从 GovernanceResolution 核验 schema 名称、来源、版本、摘要及适用的治理模型，构造 SchemaBinding 和材料契约。Official 使用 proposal/design/tasks/specs，Sdable 在正式模型匹配时增加可选 contexts，External 复用 SchemaArtifact 描述 files 的路径与必需项。