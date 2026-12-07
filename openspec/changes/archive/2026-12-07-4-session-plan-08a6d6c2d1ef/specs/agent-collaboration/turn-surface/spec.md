## ADDED Requirements

### Requirement: 专项工具以草稿和直接前序决定本次 Plan 创建依据

系统 SHALL 在获准的 initiative SessionFeature 发布声明、关联、整组送审，并在 sdable_create_definition_plan 接受可选 initiativePlanId 和 dependsOn。

#### Scenario: 独立与专项根节点

- **WHEN** create_plan 省略专项字段，或提供草稿且直接前序为空
- **THEN** 前者沿用现行独立登记，后者在草稿固定提交校验并向该草稿写入成员。

#### Scenario: 依赖已提交成员

- **WHEN** B 的 review 携带草稿和 A 的身份，B 修改 A 新增的 R
- **THEN** Host 当场预演，通过后在同次提交写入 B 版本、归属与边，返回确切依据；失败保留原草稿并返回可修正诊断。

#### Scenario: 继续已有工作

- **WHEN** Agent 从来源会话恢复草稿，关联已有 Plan 或 Change，显式送审
- **THEN** 回读已提交成员，关联时只需已有引用与前序；整图校验通过后返回唯一可审阅版本。