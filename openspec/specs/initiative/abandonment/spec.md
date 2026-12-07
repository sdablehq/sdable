# initiative/abandonment Specification

## Purpose

TBD - created by archiving change 3-aeb2f5c517ca. Update Purpose after archive.

## Requirements

### Requirement: 专项按明确选择放弃与清理

专项 SHALL 保留放弃事实、当时的图及来源，返回已确认清理清单的逐项结果。

#### Scenario: 仅放弃

- **WHEN** 用户放弃专项
- **THEN** 专项退出活动集合并释放归属，各 Change 保留原阶段。

#### Scenario: 放弃并删除未开工 Change

- **WHEN** 用户确认候选清单，部分成员随后开工或清理失败
- **THEN** 先放弃专项，仅对确认范围中仍为 Draft 且首次启动未受理的符合资格者执行既有 Delete；已启动者保留，逐项记录结果，重试沿用原请求。
