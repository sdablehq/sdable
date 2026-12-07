# initiative/membership Specification

## Purpose

TBD - created by archiving change 3-aeb2f5c517ca. Update Purpose after archive.

## Requirements

### Requirement: 专项拥有项目内当前成员依赖图

专项 SHALL 按稳定身份读写标题、目标和当前成员图。每个 Change 至多属于一个活动专项。

#### Scenario: 编辑成员与图

- **WHEN** 用户增删成员、调整直接前序或更名
- **THEN** 提交完整有效修改；缺失端点、循环或写入冲突返回具体依据。移出成员只更新专项关系。

#### Scenario: 并发纳入

- **WHEN** 两个活动专项同时纳入同一 Change
- **THEN** 一个操作成功，另一操作返回现有专项；释放活动归属后可重新纳入。
