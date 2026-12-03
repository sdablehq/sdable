# acceptance-evidence/candidate Specification

## Purpose

核对独立代码结论和适用 Gate，在当前执行的精确材料上封存可供阶段命令消费的 Candidate。

## Requirements

### Requirement: VerifyCandidate 记录完整的 Gate 结果

VerifyCandidate SHALL 记录本次 Gate 执行的启动，并以同一执行身份保存所属 Project、Change、Attempt、材料基础、配置基础和终态结果。

#### Scenario: Gate 成功

- **WHEN** Host 在当前托管 Worktree 中成功完成已配置的 Gate
- **THEN** 可按本次执行回读对应材料和配置上的成功结果。

#### Scenario: Gate 失败或中断

- **WHEN** 已受理的 Gate 执行未通过、进程无法启动或执行中断
- **THEN** 在该次执行的原材料与配置基础上保存失败或中断结果，回读时可取得该次失败的原因，或据以重新验证的中断原因。

### Requirement: Candidate Gate 仅服务于已声明保证

系统 SHALL 允许 Project 声明零个或一个 Candidate Gate。Gate 是存在 Requirement 时可用的证明机制；当当前 Requirement 集合为空时，系统 SHALL NOT 仅为形式完整运行 Gate 或要求 Gate 结果。配置和运行 Gate SHALL NOT 使 Service、Preview、截图或其他 Evidence Producer 成为所有 Change 的全局前置条件。

#### Scenario: Change 没有 Requirement

- **WHEN** 当前 Running Change 的 Requirement 集合为空
- **THEN** Candidate 资格 SHALL NOT 要求 Candidate Gate、Service、Preview、截图或 Evidence
- **AND** 系统 SHALL NOT 创建虚构的 Gate 或 Evidence 结果

#### Scenario: Change 具有 Requirement

- **WHEN** 当前 Running Change 具有一个或多个 Requirement 且 Project 配置了 Candidate Gate
- **THEN** Host SHALL 从 Project 与 Attempt 权威状态派生 Gate、托管 Workspace 和材料基础
- **AND** Gate 结果 SHALL 仅参与这些 Requirement 的当前基础证明流程

### Requirement: 封存精确材料及独立代码结论

Core SHALL 在实际 working Ready 请求及所属执行下核对 Project、Change、Attempt、冻结 Definition、材料、选中输入、完整消息与独立正式 Codebase 结果；独立代码审查须通过；有 Requirement 且配置 Gate 时，首次封存还须取得同一材料及配置上最近一次已记录的 Gate 结果，且该结果须为成功。满足这些封存条件时，即使某项 Requirement 尚未证明或已判定不满足，Core SHALL 允许封存，并固定该项原有的结论、理由和限制。

#### Scenario: 代码通过且逐项结论有缺口

- **WHEN** 独立代码审查及适用 Gate 通过，精确材料与请求仍适用，正式复核记录某项缺少证明或某项不满足承诺
- **THEN** 允许封存精确 Candidate，固定本次请求、消息、Review Session、规则身份、语义输入和正式结果。每项承诺的实际判断、依据和已知限制随原 Review 回读，未答交互保持原状态。

#### Scenario: 逐项通过但仍有未答交互

- **WHEN** 精确封存条件成立，各项 Requirement 均通过，仍有未答或未撤回的交互请求
- **THEN** 允许封存 Candidate；交互请求保留其原状态，继续由原请求的 owner 处理。

#### Scenario: 空 Requirement 集合

- **WHEN** 当前冻结 Requirement 集合为空
- **THEN** 仍需独立肯定的 Codebase 结论；不制造 Evidence，不启动仅用于证明的 Gate、Preview、Service 或截图。

#### Scenario: 已选材料或 Gate 不适用

- **WHEN** 缺少适用正式代码通过、当前材料变化或适用 Gate 未在精确配置和材料上成功
- **THEN** 拒绝封存并报告所属条件；原有 Evidence、Review、Gate 及旧 Candidate 可回读。

#### Scenario: 封存命令重放

- **WHEN** 同一有效请求重试封存
- **THEN** 相同命令及精确载荷回放原 Candidate，冲突载荷拒绝；封存和只读查看均不提交阶段决定。
