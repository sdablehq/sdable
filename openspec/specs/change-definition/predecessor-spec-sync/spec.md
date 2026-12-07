# change-definition/predecessor-spec-sync Specification

## Purpose

TBD - created by archiving change 2-spec-84f75aea390d. Update Purpose after archive.

## Requirements

### Requirement: 隔离同步生成确切祖先的累计基线

系统 SHALL 按固定前序和工作流在隔离空间应用 Context 与行为差量，提供完整回读和可复现依据。

#### Scenario: 链式前序

- **WHEN** A 创建域和 R，B 修改 R，C 只声明 B
- **THEN** C 的基线含已验证的域声明与 B 修改后的完整 R。

#### Scenario: 分支与重复祖先

- **WHEN** B、C 依赖 A，D 依赖 B、C
- **THEN** 分支只消费自己的祖先。合流按共同基线整合，共同祖先只计一次。

### Requirement: 同步冲突定位原始材料

系统 SHALL 以确定的失败位置结束冲突分支并保留可重放依据。

#### Scenario: 并行顺序影响结果

- **WHEN** 两支对同一 Requirement 或 Context 的修改无法唯一合成
- **THEN** 返回两支身份、版本、冲突目标和阶段；不会输出可供后继使用的成功基线。

#### Scenario: 依据放回原工作区重放

- **WHEN** 在同一固定输入上重新执行
- **THEN** 得到相同完整 Spec 或等价结构化诊断，目标分支保持原提交。
