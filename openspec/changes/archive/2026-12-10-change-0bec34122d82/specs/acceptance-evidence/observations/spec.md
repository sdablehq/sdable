## MODIFIED Requirements

### Requirement: Host 依权威材料验证并原子保存 Evidence 绑定

Host SHALL 在 submit_evidence 中创建观察及可选的初始 Binding，在 bind_evidence 中为已有观察建立所选用途。代码及终端原文 SHALL 由 Host 从所引用的来源提取并与实际范围一同保存。两种命令均使用权威身份及当前基础核对全部输入。Binding 保存观察、Requirement、适用理由、限制、来源、基础和接纳事实；无绑定的观察可单独读取。一次提交任一用途失配时拒绝整笔请求，不增加第三种组合命令。

#### Scenario: Host 接纳观察结果

- **WHEN** Host 在已绑定的 Running Attempt 中产生或接纳观察结果
- **THEN** 系统 SHALL 从当前权威状态派生所有 Evidence 和 Binding 权威字段
- **AND** 仅当 Binding 的 Evidence、Requirement 和材料基础与当前权威状态匹配时，该 Binding SHALL 被接纳

#### Scenario: 提交的身份与权威状态冲突

- **WHEN** 任何非派生的请求输入无法关联到当前 Project、Change、Attempt、Requirement 或材料基础
- **THEN** Evidence 或 Binding 接纳 SHALL 被拒绝
- **AND** 系统 SHALL NOT 通过静默改写或默认值隐藏冲突

#### Scenario: 一个 Evidence 支持多个 Requirement

- **WHEN** 一个已提交的 Evidence 观察结果关联到多个 Requirement
- **THEN** 系统 SHALL 仅存储一次 Evidence 载荷
- **AND** SHALL 为每个 Requirement 创建不同的 EvidenceBinding
- **AND** 每个 Binding SHALL 保留自身的适用性依据、限制、来源、材料基础和接纳状态

#### Scenario: Evidence 单独提交或稍后绑定

- **WHEN** 调用 `submit_evidence` 时没有提供 Binding
- **THEN** 系统 SHALL 持久化未绑定的 Evidence，且不得虚构 Requirement 关联
- **AND WHEN** `bind_evidence` 随后收到该 Evidence 的有效 Binding
- **THEN** 系统 SHALL 保留 Evidence 身份并仅创建所请求的 Binding

#### Scenario: Evidence 与 Binding 被原子提交

- **WHEN** `submit_evidence` 收到 Evidence 和多个 Binding
- **THEN** 系统 SHALL 在一个事务中持久化 Evidence 和所有 Binding
- **AND** 如果任何请求的 Binding 未通过权威或基础验证，系统 SHALL NOT 持久化该次 Evidence 提交或 Binding 集合中的任何内容

#### Scenario: 按引用保存代码与终端原文
- **WHEN** Agent 提交代码路径或本 Attempt 的终端日志引用，并选择全文或行范围
- **THEN** Host SHALL 从指定 commit、接纳时的工作区文件或登记日志中提取原文，持久保存实际来源、行号和内容。原文件随后改变或清理，仍可读取当时的片段。文本与图片沿用现有提交方式。
- **AND** 来源不可读、为空、范围无效或任一绑定失配时，整笔提交失败。修正后可重新提交。

### Requirement: 重试读取同一观察回执

Host SHALL 用原命令身份处理不确定回传，并保持独立观察或不同用途的来源。

#### Scenario: Capture 相同用途重试

- **WHEN** 授权续接会话按同一 Capture 与选中用途重新提交
- **THEN** 按原回执返回已提交图片与绑定；其他 Capture 或用途使用独立身份。

#### Scenario: Human 命令重试时原件已不可用

- **WHEN** 原接纳已提交，回传不确定，随后按同一命令、Capture、用途和摘要重试
- **THEN** 核对原 Human 接纳 Action 和 Evidence 回执后返回原观察，不再要求采集文件可用。同键更换截图、用途或摘要须返回冲突；首次提交在事务内核对该观察所依据的材料、Attempt、Candidate、Capture 与授权；任一实际依赖失效时拒绝写入，无关通知保持原资格。

#### Scenario: 内联提交重试或同键改变载荷

- **WHEN** 同一 Change 的内联 requestKey 再次到达
- **THEN** 相同意图重放首笔提交和实际来源，载荷或用途冲突则拒绝并保留首次事实。

#### Scenario: 原文件变化后重试
- **WHEN** 已提交的文件证据因回传丢失而以同一请求重试
- **THEN** Host SHALL 按原意图返回首次快照回执，即使工作树已清理。同键改变来源、范围、摘要或用途时报告冲突。

## ADDED Requirements

### Requirement: 在执行前取得本次验证的日志文件
Host SHALL 为当前 Running Attempt 登记并分配受管的日志文件。Agent 可将验证输出写入该文件，再按登记引用提交。

#### Scenario: 独立命令分别留存输出
- **WHEN** Agent 在两个命令执行前分别申请日志
- **THEN** Host SHALL 返回位于当前工作树受管暂存目录的两个独立路径及引用。同一分配请求重试取回原登记。命令失败时，已写入的日志仍可提交。

#### Scenario: 重启续用与收尾清理
- **WHEN** 有未完成的日志登记时 Host 重启，或该 Attempt 已收尾
- **THEN** Host SHALL 在原 Attempt 仍有效时恢复其登记，报告已缺失的文件；收尾时清理所属暂存物，已提交原文仍可回读。
