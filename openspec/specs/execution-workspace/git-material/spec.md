# execution-workspace/git-material Specification

## Purpose

定义 Git 展示观察、精确材料及可处理前置结果，并向业务调用方提供可靠的材料依据。业务调用方据此区分可重用的展示结果、能够用于写入的精确依据以及需要保留现场的失败。

## Requirements

### Requirement: Git 观察与材料读取保留一致性边界

展示观察 SHALL 禁用可选写入，按真实仓库、工作区和依据有界复用带时间与来源的快照；成功写入、身份变化、存储关闭或时限届满使其失效。观察失败保留错误，并行读取不承诺跨命令原子性。准入、恢复、提交、封存、同步和集成 SHALL 按 Working 或 SettledMaterial 的实际准入重新读取并核验精确材料。展示快照、文件监听和内存 revision 不能替代它；读取期间发生变化应重新观察或拒绝。

#### Scenario: 后台状态读取与变更并行

- **WHEN** UI 或 Host 业务调用方在另一个操作执行期间读取状态或差异
- **THEN** 观察 SHALL 不因可选 index 刷新争夺写锁，并返回可识别其依据的实际结果
- **AND** 后续写入 SHALL 重新核验，不直接使用旧显示作为当前授权依据

#### Scenario: 材料读取期间工作区改变

- **WHEN** 封存或提交所需的 HEAD、index、所选文件或操作状态在读取过程中发生相关变化
- **THEN** 公共能力 SHALL 返回仍可证明一致的精确材料，或明确要求重新观察
- **AND** SHALL NOT 将混合观察交给消费者冒充同一已结算材料

#### Scenario: 重复展示读取复用最近快照

- **WHEN** 项目 Git 检查或 Draft Git 上下文在刷新窗口内重复读取同一仓库、工作区和观察依据
- **THEN** 系统 SHALL 复用最近已完成的展示快照，并返回其观察时间、依据和来源身份
- **AND** 复用 SHALL NOT 为每次读取启动新的 Git 观察进程，也 SHALL NOT 把快照呈现为当前精确材料

#### Scenario: 展示快照过期或发生写操作

- **WHEN** 展示快照超过刷新窗口，或同一仓库在本实例内完成一次写操作，或相关承诺的身份发生变化
- **THEN** 下一次读取 SHALL 重新观察并替换该快照
- **AND** 旧快照 SHALL NOT 继续返回；过期结果 SHALL 明确标识其观察时间而非伪装为当前状态

#### Scenario: 精确材料请求不得复用展示快照

- **WHEN** 提交、封存、同步、合入或恢复请求所需材料
- **THEN** 公共能力 SHALL 重新读取并核验精确材料，SHALL NOT 返回展示快照作为成功依据
- **AND** 读取期间材料变化 SHALL 按既有规则拒绝或重新观察，不得混合不同时刻的事实

### Requirement: Git 执行与调用方按材料依据交接

Git 调用方 SHALL 在其业务存储锁内只取得本次请求所需的有界事实和材料依据，并在进入 Git 执行前释放该存储锁。Git owner SHALL 在该锁之外完成真实观察、变更与后置核验，并 SHALL NOT 在其仓库写队列或 Git 等待中读取业务 Store、调用数据模块回调、等待 Human 或 Agent 解决内容冲突。等待内容处理时 SHALL 按既有规则释放仓库写入占用，同时保留原操作现场和结果责任。

Git 返回后，原业务 owner SHALL 重新取得其存储边界，并按原 revision、Definition／Attempt／Turn 身份、材料依据和命令身份逐项核验。核验成立时 SHALL 由原业务 owner 提交业务结果与回执；核验不成立时 SHALL 明确拒绝或按既有规则重新观察，SHALL NOT 将不同时刻的 Git 事实与业务事实拼成成功结果，SHALL NOT 由 Git owner 代替业务提交。Git owner SHALL 只返回已核验的 Git 操作事实，不决定准入、Ready、Accept 或生命周期。

#### Scenario: 评审或验收请求 Git 材料

- **WHEN** 评审、验收或同步入口需要基于当前 Git 材料执行操作
- **THEN** 调用方 SHALL 在短暂读取后释放业务存储锁，并把 owned 事实与材料依据交给 Git owner
- **AND** Git owner SHALL 在无业务 Store 锁的情况下完成观察、变更和后置核验
- **AND** 原业务 owner SHALL 在 Git 完成后重新核验 revision、身份、材料依据与命令身份，再提交结果

#### Scenario: 材料依据在 Git 期间变化

- **WHEN** 原业务 owner 重验时发现 revision、Definition、Attempt、Turn、工作区材料或命令身份已变化
- **THEN** 系统 SHALL 以结构化拒绝返回实际变化，SHALL NOT 提交业务结果或回执
- **AND** 已发生的 Git 效果 SHALL 保留实际现场，按既有恢复或重新观察规则处理，SHALL NOT 伪装为未执行或被自动重放

#### Scenario: Git 完成但业务提交尚未发生

- **WHEN** Git 操作已核验完成而原业务仍待重验或提交
- **THEN** 公共能力 SHALL 返回可识别的 Git 事实，原业务 owner SHALL 保留剩余结算责任
- **AND** 系统 SHALL NOT 把该中间结果当作 Ready、Accept、封存或生命周期已完成

### Requirement: Git 探测与前置结果不携带故障身份

Host SHALL 在写入前区分可处理的现场、请求违规及环境或内部故障。已识别状态以既有成功信封 {code, data, message} 返回类别和实际依据，可处理类别包括依据变化、能力不支持、路径或工作区占用；dirty 和 conflict 携带 tracked、untracked、conflict 路径与计数、观察时间、依据和可读 message，不创建 errorId、incident 或故障历史；请求违规沿常规拒绝，权限、Git、I/O、超时、解析或未分类的故障保留稳定身份。Git owner 声明类别，调用方按领域语义解释；未知类别默认不通过并保留诊断，不能依据文本、数字码或字段位置猜测。探测不授权写入或自动修复。

#### Scenario: 探测完成但发现前置状态

- **WHEN** 探测实际完成并观察到脏工作区、冲突或未完成操作
- **THEN** 结果 SHALL 使用既有成功结果码和 `{code, data, message}` 信封，`data.kind` 标明实际状态并携带可映射事实
- **AND** SHALL NOT 使用非零故障码、errorId 或 incident 表达该现场，也 SHALL NOT 使用 `msg` 字段
- **AND** 观察到脏工作区时 SHALL 提供实际路径、观察时间与依据，保持现场。

#### Scenario: Git 环境不可用

- **WHEN** 探测无法启动 Git、缺少权限、发生 I/O 失败、超时或输出无法可靠解析
- **THEN** 公共能力 SHALL 返回带稳定身份的故障，而不是可识别前置结果
- **AND** SHALL NOT 把该故障伪装为干净、无冲突、无操作或普通不通过

#### Scenario: 依赖前置结果的写操作

- **WHEN** 写操作在产生效果前收到脏工作区、冲突或未完成操作等前置结果
- **THEN** 原业务 owner SHALL 按自身合约返回业务结果、拒绝或刷新提示，SHALL NOT 自动修复或丢弃现场
- **AND** 前置结果 SHALL NOT 被当作写入已完成或已获授权

#### Scenario: 上层遇到未知结果类别

- **WHEN** 消费者收到尚未映射的结果类别
- **THEN** 消费者 SHALL 默认按不通过处理并保留诊断，SHALL NOT 默认成功
- **AND** SHALL NOT 依据文本或数字码猜测该类别
