## Context

项目选择、MCP 和 Host 各自以 schema 名分类，退役的 Sdable 名称可投影成官方工具。直接前序为空。

## Decisions

OpenSpecSchema 是已解析修订的不可变值对象。Core 从 GovernanceResolution 核验 schema 名称、来源、版本、摘要及适用的治理模型，构造 SchemaBinding 和材料契约。Official 使用 proposal/design/tasks/specs，Sdable 在正式模型匹配时增加可选 contexts，External 复用 SchemaArtifact 描述 files 的路径与必需项。

Project 持有默认选择。MCP 投影材料契约，Host 以同一契约校验；Plan 版本沿用现有 SchemaBinding、原文和指纹。编辑比较精确绑定，已接纳请求回读原回执。移除入口中等价的名称分类。

## 场景迁移

原「Project 保留可供确认的方案版本」拆为版本生命周期（6 个场景）、schema 发布与登记（4 个）、Sdable Context 与专项前序（3 个）。

- 「单独提出创建新 Context」「在同一方案提出新域和首份行为」「仅声明变化」合并为「按版本登记 Context 声明」。
- 「旧能力路径通过 strict 后试归档失败」「声明或对端缺失」合并为「试归档后的 Context 归属与引用校验」。
- 「读取和重放已有方案」「回读切换前的版本」合并为「按登记版本回读和重放」。
- 原其余九项按原场景名迁移。「按工作流提交完整材料」承接工具发布与首次提交使用同一材料契约；新增「退役的项目选择」。
