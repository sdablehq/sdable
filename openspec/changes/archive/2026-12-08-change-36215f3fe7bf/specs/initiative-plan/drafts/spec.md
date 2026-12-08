## MODIFIED Requirements

### Requirement: 专项草稿可声明和续作

系统 SHALL 按项目保存可重读的草稿身份、目标、固定基础提交、成员和候选版本。同一来源 Session 可同时关联多份活动草稿，每份草稿按其专项身份独立续作。

#### Scenario: 空草稿与续作

- **WHEN** 同一 Session 已创建草稿 A，又以独立请求创建空草稿 B，分别关联已有 Plan 或 Change 后重新打开
- **THEN** A 和 B 分别按各自身份读回其精确成员与候选版本；重放 B 的创建请求返回原 B。放弃 A 时仅 A 退出活动列表，B 仍可继续关联成员并按所见版本送审。
