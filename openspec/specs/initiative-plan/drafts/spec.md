# initiative-plan/drafts Specification

## Purpose

TBD - created by archiving change 1-5330be9a220c. Update Purpose after archive.

## Requirements

### Requirement: 专项草稿可声明和续作

系统 SHALL 按项目保存可重读的草稿身份、目标、固定基础提交、成员和候选版本。

#### Scenario: 空草稿与续作

- **WHEN** 创建空草稿后关联已有 Plan 或 Change 并重新打开
- **THEN** 读取同一草稿及其精确成员；放弃后退出活动列表并释放当前草稿占用。

### Requirement: 草稿提供成员的确切前序材料

系统 SHALL 根据组内直接引用返回固定基线和目标可达的祖先版本。

#### Scenario: 查询尚待加入的 C

- **WHEN** 请求携带草稿 ID 和 B，B 已依赖 A
- **THEN** 依据当前草稿提供 A、B 及各自版本和关系，供本次预演；C 在提交成功时加入。

#### Scenario: 关系无效

- **WHEN** 目标缺失、跨库或出现环
- **THEN** 拒绝本次变动，指出成员或边，原图可重读。
