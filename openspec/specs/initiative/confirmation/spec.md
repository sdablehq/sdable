# initiative/confirmation Specification

## Purpose

TBD - created by archiving change 3-aeb2f5c517ca. Update Purpose after archive.

## Requirements

### Requirement: 专项按确切确认一次交付

系统 SHALL 在同一提交根据 Human 确认的完整版本创建或修订专项及其成员，保存映射。

#### Scenario: 确认与重放

- **WHEN** 一次确认包含新 Plan 与已有 Change
- **THEN** 回读同一专项、全部新 Draft、已有成员和来源；重放按原命令结算。

#### Scenario: 旧单项入口

- **WHEN** 已入组待审的成员被独立确认
- **THEN** 导航至专项；单项先被接纳时组建返回成员冲突；放弃待审方案后按各成员自身资格恢复。
