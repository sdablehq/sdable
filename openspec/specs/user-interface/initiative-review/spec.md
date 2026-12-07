# user-interface/initiative-review Specification

## Purpose

TBD - created by archiving change 4-session-plan-08a6d6c2d1ef. Update Purpose after archive.

## Requirements

### Requirement: 专项提案按精确版本整体审阅

聊天 SHALL 为成功登记的专项方案显示专属 pill、viewButton 和 viewBox，呈现目标、依赖与成员详情。

#### Scenario: 展开成员并确认

- **WHEN** Human 从来源 Session 打开组方案或其历史版本
- **THEN** 打开对应版本，成员可展开阅读；确认动作绑定可确认的整组版本，已成组的旧单项入口定位该专项方案。

#### Scenario: 打开既有专项或独立 Plan

- **WHEN** 用户分别选择专项、专项方案和普通 Plan
- **THEN** 各入口导航至对应身份、阅读面与动作，重启后仍可回读原记录。
