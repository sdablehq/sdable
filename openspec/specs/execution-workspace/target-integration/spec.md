# execution-workspace/target-integration Specification

## Purpose

定义目标基础变化时的隔离合并、实际写入前的材料复核及受控快进的后置核验。Accept 的调用方据此识别精确的 Git 效果以及尚未完成的责任，按原计划和回执决定是否继续。

## Requirements

### Requirement: 集成使用精确父提交和实际归档后的合并材料

Host Git SHALL 只在具体请求授权的隔离准备材料上机械合并和核验，并在每次实际写入前重新观察目标。业务级接纳、证据适用性及 Done 均由原业务 owner 决定。

#### Scenario: 准备精确合并

- **WHEN** Candidate 未包含新的目标父提交，调用方请求检查
- **THEN** Host SHALL 基于 Candidate、当前精确目标和实际归档输出准备最终合并材料；无适用 Definition 时不造空 Change。保留目标侧更改或返回真实冲突；错误保留原身份，可显式重试。准备不修改原 Workspace、目标或历史，不触发额外测试和 Agent。

#### Scenario: 准备中输入变化

- **WHEN** 隔离准备期间目标、Candidate 或原请求的依据改变
- **THEN** Host SHALL 按原 owner 复验。真实变化时拒绝使用结果并回收本次尚未被 Accept 引用的资源；本次准备自身占用不能单独使精确结果失效。

#### Scenario: 首次或恢复目标写入

- **WHEN** 原 Accept owner 请求集成或恢复尚未结算的效果
- **THEN** Host SHALL 对 frozen destinationRef、HEAD、clean、无冲突、精确父提交和可用材料重新检查。未变化路径核验 Candidate ancestry，变化路径只消费原请求已获准的准备结果。条件失败保留目标，不 stash、reset 或接纳脏内容。只通过受控 fast-forward 集成到本次精确提交。写入后仅当 HEAD 等于本次集成 commit、仍检出 frozen destinationRef、工作面干净且无冲突时，才返回已核验的 Git 效果。无法证明时保留未知或失败，按原回执对账；已结算效果不得重放。

### Requirement: 验收提交使用目标仓库的有效 Git 身份

Host 创建最终验收提交时 SHALL 使用 Git 在目标仓库解析的作者和提交者；普通集成与目标基础变化后的集成适用同一规则。Host SHALL 保留经复核的消息和唯一的 `Sdable-Accept` 验收标记，不额外署名或修改用户 Git 配置。

#### Scenario: 按仓库身份创建提交

- **WHEN** Git 能解析作者和提交者，包括两者分别配置或由 Git 自行推导的情况
- **THEN** 最终提交 SHALL 使用 Git 解析出的两组姓名与邮箱，无需用户或 Agent 向 Sdable 填写身份。

#### Scenario: Git 无法创建提交

- **WHEN** Git 无法启动或拒绝当前身份
- **THEN** Host SHALL 保留对应失败及诊断，目标分支不推进；原因消除后可按原请求显式重试。

#### Scenario: 已准备提交后身份配置变化

- **WHEN** 已有精确提交回执，进程重启或 Git 身份配置变化后恢复，包括历史 Sdable 署名回执
- **THEN** Host SHALL 按原回执和既有目标条件核验同一提交，只完成剩余效果；对象不符时保留失败，不得按新身份重建或重复推进。
