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
- **AND** 代码来源省略 `evidence.commit` 时 SHALL 使用接纳时的工作区；显式提供时 SHALL 使用该仓库的完整提交身份。明显不符合完整 OID 格式的值 SHALL 在读取仓库前被拒绝。若已有解析证明值为缩写，同样按输入拒绝处理。纯输入拒绝 SHALL 将 `evidence.commit` 及修正原因返回 Agent，保留调用记录、零新增 Evidence 或 Binding、零应用故障通知；改用有效完整提交后可按原权限重新提交。真实 Git 读取故障沿用原错误报告通道。
