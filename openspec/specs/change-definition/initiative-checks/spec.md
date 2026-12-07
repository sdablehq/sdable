# change-definition/initiative-checks Specification

## Purpose

TBD - created by archiving change 3-aeb2f5c517ca. Update Purpose after archive.

## Requirements

### Requirement: 整组适用性绑定确切图和材料

系统 SHALL 对候选图执行最终分支合成并保存逐项依据、诊断和进度。

#### Scenario: 并行叶子

- **WHEN** 两个叶子各自通过且不存在共同后继
- **THEN** 检查最终组合，冲突返回节点和条款，通过才取得整组审阅资格。

#### Scenario: 重新打开或编辑

- **WHEN** 前序版本或目标基线改变
- **THEN** 匹配依据的结果可复用，失配项及受影响后继重新检查。
