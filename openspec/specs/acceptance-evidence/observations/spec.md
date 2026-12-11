# acceptance-evidence/observations Specification

## Purpose

保存观察及其真实来源，按实际选定的用途绑定当前材料，支持原件核对、原子提交和回执重放。采集时的验证基础、实际提交来源和各 Requirement 的理由与限制分别保留。

## Requirements

### Requirement: 观察与用途分别记录身份和来源

系统 SHALL 为独立观察分配 Evidence ID，按内容摘要核验和去重原件。每个选定的 Requirement 分别绑定 Evidence、适用依据、限制、来源和材料基础。Host 从授权范围派生 Project、Change、Attempt 和提交会话。

#### Scenario: 相同字节来自不同观察

- **WHEN** 两个 Capture 或两次独立提交具有相同内容
- **THEN** 保留各自观察身份、时间和来源，只存一份相同图片资源。

#### Scenario: 提交会话与采集 Turn 不同

- **WHEN** 后续已授权会话提交已有 Capture，或无 Agent 会话的 Human 提交
- **THEN** 记录实际提交来源与原采集 Turn；未知的观察会话保持未知。

#### Scenario: Human 接纳多个选定用途

- **WHEN** Human 明确接纳当前 Capture 并选中多个 Requirement
- **THEN** 仅为选中用途保存逐项 Binding、基础和 Human 来源，其他用途保持原状态。Binding 的接纳不产生阶段决定。

#### Scenario: 历史绑定与接纳

- **WHEN** 读取历史 Requirement 绑定或旧 Human 接纳
- **THEN** 按原 Evidence 和对应 Binding 保留身份、来源和已有接纳事实，不按 hash 合并或提高历史资格。

#### Scenario: Agent 报告与可信观察

- **WHEN** 单独 Agent 报告、未经复核的提议或不适用的 Binding 被读取
- **THEN** 保留真实来源、限制和缺口。Host 观察、Human 接纳或正式复核支持的材料只对当前选中用途具备资格；最终 R 结论取自适用正式复核。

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

### Requirement: 提交 Capture 前核对采集基础与不可变原件

Human 和 Agent SHALL 仅从本次 Attempt 登记的 Capture 接纳观察，读取原件后核对采集时的验证基础和图片摘要，再保存证据及选中用途。

#### Scenario: Agent 引用原始采集

- **WHEN** 提交已登记且基础与摘要相符的 Capture
- **THEN** 原子接纳图片及关联事实，保留 Capture ID、图片 Evidence ID、窗口状态与采集基础；Agent 来源保持提议。

#### Scenario: Human 接纳前原件或材料已经变化

- **WHEN** Human 选择截图后同一 Attempt 的验证基础已经变化，或实际字节与登记摘要不符
- **THEN** 在保存证据原件和绑定前拒绝，返回具体原因；重新采集匹配的原件后可重新提交。

#### Scenario: 登记不可用

- **WHEN** 引用不属于当前 Attempt、缺少采集基础或摘要、原件缺失
- **THEN** 返回实际失败，保留原记录，不从当前材料补录采集基础。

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

### Requirement: 已持久化图片引用具有一致读取语义
证据加载 SHALL 识别既有 `sdable-image-v1:<digest>:<absolute path>` 图片引用，以引用摘要校验记录 contentHash，不对引用字符串冒充图片原文计算摘要。使用图片时 SHALL 在 Host 授权的 evidence.resources 目录内解析资源并验证原文哈希，供 Human 展示、Agent 上下文及独立复核共同使用。与 complete-managed-change-loop 集成后，内嵌图片 SHALL 仅经其显式可恢复启动升级转换为资源引用；普通读取 SHALL NOT 兼容回退、迁移记录或更改既有摘要。

#### Scenario: 引用记录重启加载
- **WHEN** 证据库包含有效图片引用
- **THEN** 加载 SHALL 成功且原始记录和哈希不变

#### Scenario: 图片消费者读取同一原文
- **WHEN** Human、Agent 或独立复核读取图片引用
- **THEN** 三者 SHALL 获取同一经验证的图片原文

#### Scenario: 引用无效或原文不可用
- **WHEN** 引用摘要错误、路径越界、文件缺失或内容损坏
- **THEN** 对应加载或读取 SHALL 明确失败，不跳过校验或伪造空图片

### Requirement: 证明结果和所属执行在同一次提交中成立

Core SHALL 在 Project 数据库同一事务内验证并保存 Evidence 与 Binding、正式 Review 或 Gate 结果及各自关联的执行回执。外部原件和执行效果按原 owner 的回执对账。

#### Scenario: 执行身份与基础一致

- **WHEN** 接纳 Evidence、收到原授权 reviewer 的完整结果或 VerifyCandidate 结算
- **THEN** 校验 Project、Change、Attempt、材料、配置、当前 revision 和对应执行，关联事实与 Action 同时可读。

#### Scenario: 载荷与身份冲突或事务中断

- **WHEN** 请求身份错配、迟到、同键改载荷，或联合写入中途失败
- **THEN** 整笔拒绝或回滚并保留原事实；合法重试相同载荷回放原结果，恢复不重跑已执行的 Agent 或 Gate。

### Requirement: 在执行前取得本次验证的日志文件
Host SHALL 为当前 Running Attempt 登记并分配受管的日志文件。Agent 可将验证输出写入该文件，再按登记引用提交。

#### Scenario: 独立命令分别留存输出
- **WHEN** Agent 在两个命令执行前分别申请日志
- **THEN** Host SHALL 返回位于当前工作树受管暂存目录的两个独立路径及引用。同一分配请求重试取回原登记。命令失败时，已写入的日志仍可提交。

#### Scenario: 重启续用与收尾清理
- **WHEN** 有未完成的日志登记时 Host 重启，或该 Attempt 已收尾
- **THEN** Host SHALL 在原 Attempt 仍有效时恢复其登记，报告已缺失的文件；收尾时清理所属暂存物，已提交原文仍可回读。
