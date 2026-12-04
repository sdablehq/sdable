# execution-workspace/git-operations Specification

## Purpose

定义受托 Git 命令在真实仓库上的整笔协调、取消、冲突处理和效果回读。不同工作树的请求按同一真实仓库协调，调用方通过原请求核对结果并继续所属业务。

## Requirements

### Requirement: 第一方 Git 请求经公共入口执行并由业务方判定完成

Host SHALL 从应用交付的绝对路径启动 Git，统一执行第一方观察与变更。业务调用方只提交有限操作并保留准入及结果提交责任。Host 核验认证范围、仓库、工作区、目标及原操作依据，拒绝任意命令、参数与元数据写入。调用方通过此入口处理 Git 写入和锁。Core 决定生命周期及 Definition、Evidence、Ready 和 Human Accept。Host 执行独立于 Codex、用户 Agent 配置和 Git 外层 sandbox；Agent、项目代码的 Git、文件工具及子进程沿用原生权限。

#### Scenario: 多个业务模块请求 Git 操作

- **WHEN** Project、Workspace、Definition、执行、材料封存或 Accept 模块请求其已获准的 Git 操作
- **THEN** Host SHALL 经同一公共能力核验范围、执行操作并返回结果
- **AND** 各业务模块 SHALL 保留自己的准入与结果提交责任，不另设 Git 执行旁路

#### Scenario: 请求试图扩展到任意执行

- **WHEN** 调用请求任意命令、任意 Git 配置覆盖、未授权仓库或不适用的目标
- **THEN** Host SHALL 在产生 Git 变更前拒绝并说明实际边界
- **AND** SHALL NOT 将原参数转发给 shell 或借公共能力提升项目代码的执行权限

#### Scenario: 使用应用交付的 Git 接入项目

- **WHEN** 机器未提供可供 Host 调用的系统 Git，Human 确认接管一个已有仓库或需要初始化的有效目录
- **THEN** Host SHALL 使用随包 Git 完成识别或初始化、注册和打开，并在重开时使用同一项目身份

#### Scenario: 受管 Git 不可用后重试

- **WHEN** 受管 Git 缺失或无法执行
- **THEN** 依赖操作 SHALL 返回受管 Git 的原始原因，系统 Git 不参与执行
- **AND** 恢复有效交付后，重试 SHALL 从同一来源的实际登记及仓库状态继续

#### Scenario: 读取部分克隆中缺失的材料

- **WHEN** Host 读取本地缺少 blob 的已提交材料
- **THEN** 读取 SHALL 失败，远端传输调用数为零，本地对象库保持原样
- **AND** 显式补齐该对象后，再次读取 SHALL 返回对应提交的内容

#### Scenario: 外部 Git 在 Host 工作树提交

- **WHEN** Host 创建独立任务分支及 worktree，用户或 Agent 使用自己的 Git 在该目录暂存并提交
- **THEN** Host SHALL 识别该提交，按预期旧 OID 核验引用，完成授权的验收与清理；两个 Git 均能读到最终引用及 worktree 列表
- **AND** 目标引用已被外部更新时 SHALL 拒绝过期旧值并保留外部提交

### Requirement: 有限 Git 操作由所属异步入口等待完整结果

Host SHALL 为完整有限 Git 操作提供异步执行入口。异步业务调用方 SHALL 通过该入口等待原操作的全部结果，不得在异步调度线程内直接调用同步 Git 能力，也不得仅为单条 Git 子命令另行包装异步任务。Git owner SHALL 将完整操作连同 owned 输入、操作租约、取消与截止时间责任交给既有受监督阻塞工作；该责任 SHALL 保留到实际结果返回和必要结算完成。同步 Git 算法 MAY 保持同步，但同步入口 SHALL 仅存在于明确命名并说明阻塞契约的适配边界；替换后的通用同步入口 SHALL NOT 继续对异步调用方可达。

#### Scenario: 异步调用方等待完整 Git 操作

- **WHEN** 异步业务入口请求一次包含多个命令和后置核验的完整 Git 操作
- **THEN** Git owner SHALL 在既有受监督阻塞工作内执行整笔操作，调用方 SHALL 异步等待其实际结果
- **AND** 等待期间 SHALL NOT 占用异步调度线程；原操作租约、期限、取消和结果回执 SHALL 覆盖完整工作
- **AND** 系统 SHALL NOT 将多个子命令拆成彼此独立、可交错或可遗漏后置核验的异步任务

#### Scenario: 同步边界只由明确适配器进入

- **WHEN** 同步 Agent 协议、独立进程或其他已持有同步运行资源的 owner 需要 Git 结果
- **THEN** 该调用 SHALL 仅通过明确命名的同步适配边界进入，并保留原调用身份、阻塞契约、资源所有权与失败结果
- **AND** 异步业务入口 SHALL NOT 因该适配边界获得隐式同步调用路径或第二套执行位置

### Requirement: 完整 Git 写操作按真实仓库协调

Host SHALL 按 Git 实际共享的仓库身份协调经 Host 内部能力执行的写操作。同一仓库的多个工作区、路径别名和 Project 引用 SHALL 使用同一协调范围；不同仓库 SHALL 保持独立。一次逻辑写操作 SHALL 从取得执行资格后的重新观察开始，覆盖其必要命令和后置核验，不得只互斥单条子命令。

排队 SHALL 有界且可取消。等待者 SHALL 不持有业务 Store 锁，不阻断控制请求和可并行的只读观察。取得资格后 SHALL 重新核验原请求依据。等待 Agent 或 Human 处理内容冲突时 SHALL 释放仓库写入占用，保留真实操作现场。原进程仍可能写入或结果尚不能确定时 SHALL 保留对应资源责任，不因外层等待结束放行冲突写入。

原生 Git 锁与预期旧引用校验 SHALL 继续生效。Host SHALL 不把本实例的协调解释为已控制 Agent 原生 Git、外部终端、IDE 或其他进程。会覆盖工作区文件的操作 SHALL 同时核验并协调已知文件写入者；无法满足必要写入条件时 SHALL 保留材料并返回受阻结果。

#### Scenario: 同仓库工作区同时变更

- **WHEN** 两个 Host 业务调用方通过不同工作区或路径别名请求同一仓库的 Git 变更
- **THEN** 两次完整逻辑写操作 SHALL 按同一仓库协调，不交错执行各自的修改步骤
- **AND** 后执行者 SHALL 重新检查 HEAD、操作现场和本次所需材料，依据变化时明确拒绝或返回需重新观察

#### Scenario: 独立仓库和只读观察继续工作

- **WHEN** 一个仓库正在执行变更，另一个仓库请求操作，或调用方仅请求允许并行的观察
- **THEN** 独立工作 SHALL 不因前一仓库占用而被全局串行化
- **AND** 并行观察 SHALL 不被作为无需复核的后续写入依据

#### Scenario: 外部写入改变了预期基础

- **WHEN** 未受本实例调度的进程持有原生锁或改变了本次操作预期的引用或文件
- **THEN** Host SHALL 保留 Git 原生拒绝或材料变化结果，不覆盖新事实
- **AND** SHALL NOT 通过删除未知锁、放宽旧引用校验或盲目重复写入制造成功

#### Scenario: 工作区仍有文件写入者

- **WHEN** 同步、恢复或清理会覆盖文件，而同一范围的已知写入者尚未收束或材料检查已不适用
- **THEN** Host SHALL 通过已有执行 owner 协调该次文件修改，无法确认时返回具体受阻结果
- **AND** 仓库写队列 SHALL NOT 被视为已锁住编辑器、已取得独占 Session 身份或已授权丢弃修改

### Requirement: 未完成 Git 操作按现场继续并释放内容等待

公共能力 SHALL 观察并区分受支持的 rebase、merge、cherry-pick、revert、am、bisect 和 sequencer 现场，保留 Git 作为操作状态权威。开始新变更前 SHALL 核对已有现场和绑定归属。无可信归属、元数据不可读取或不支持自动处理的现场 SHALL 明确拒绝相应变更并保留原件。

Host SHALL 让 Agent 读取冲突并编辑允许范围内的文件。Provider 的实际 continue、abort、quit 由调用方明确选择。Host SHALL 区分恢复原材料与仅结束操作记录的效果。普通失败、重试、再次同步或材料封存 SHALL NOT 自动中止、退出、重置或清理既有操作。

#### Scenario: 同步因内容冲突暂停

- **WHEN** Git 变更需要等待处理内容冲突，包括受管同步产生冲突
- **THEN** Host SHALL 返回同一工作区的具体冲突和可用后续操作，保留原 Goal 与材料，并释放等待内容处理时的仓库写入占用
- **AND** 可并行的只读和状态查询 SHALL 保持可用，其他工作区可继续请求合格的 Git 操作，当前 Agent 可在原权限内编辑
- **AND** 等待或处理冲突期间不持有业务 Store 锁；继续同一现场前重新读取材料和业务依据。

#### Scenario: 解决后继续同一操作

- **WHEN** Agent 已按 Provider 原生权限解决并继续同一操作
- **THEN** Host 后续读取 SHALL 核对同一现场的实际结果
- **AND** 只有实际操作结束且后置条件成立时 SHALL 返回完成；仍有冲突或待继续阶段 SHALL 原样呈现

#### Scenario: 明确中止或退出操作现场

- **WHEN** Agent 按明确授权和 Provider 原生权限对同一现场执行 abort 或 quit
- **THEN** Host 后续读取 SHALL 重新观察材料和操作状态
- **AND** SHALL NOT 把退出操作记录解释为回滚，也 SHALL NOT 把一般重试解释为丢弃当前解决内容的授权

#### Scenario: 已有现场尚未继续

- **WHEN** 再次请求同步或提交时仍存在已暂存解决内容但尚未结束的操作
- **THEN** 公共能力 SHALL 返回待继续状态并保留现场，不开启覆盖它的新操作
- **AND** 仅本次操作刚创建、无材料修改且已有合约允许回收的半启动现场 MAY 在核验后按有界恢复规则处理

### Requirement: Git 结果以实际后置条件结算并可恢复

公共能力 SHALL 区分执行成功、内容冲突、依据变化、权限或环境失败、取消以及效果未确认。进程退出码、输出中的成功字样或干净的简略状态 SHALL 不单独证明操作成功。每个操作 SHALL 核验其需要的 HEAD、引用、index、文件、工作区注册关系和未完成操作状态。

失败 SHALL 由 Git 所属错误边界产生稳定身份并保留原诊断，响应、既有回执和进度 SHALL 投影同一错误。次生处理失败 SHALL 附加而不覆盖主错误。既有 Accept/WorkspaceRecovery 在重启或通信中断后 SHALL 依据 Git 事实与其原业务命令或步骤回执核对已发生效果；一次性 Ready 同步 SHALL 不新增持久执行事实或恢复入口，原请求按既有中断规则失败，显式继续重新读取材料；没有成功回执 SHALL NOT 证明没有执行，也 SHALL NOT 触发自动重放 Agent、Accept 或 Git 变更。

#### Scenario: 退出成功但操作元数据仍未结束

- **WHEN** Git 命令退出成功，但本次要求结束的操作元数据仍存在，或其他必要后置条件不成立
- **THEN** Host SHALL 返回未完成或对应失败以及实际现场，不报告完整成功
- **AND** 材料封存 SHALL 继续拒绝该现场，清理 SHALL 不靠删除元数据绕过核验

#### Scenario: 权限失败伴随部分效果

- **WHEN** Git 在写入共享引用、index 或收尾时失败，且部分材料可能已改变
- **THEN** Host SHALL 保留原权限诊断并重新观察可取得的实际事实，明确已知效果和未知范围
- **AND** SHALL NOT 把该失败重分类为普通内容冲突，或自动扩张 Agent 权限后重试

#### Scenario: Host 在效果与回执之间重启

- **WHEN** Host 重启时原 Accept/WorkspaceRecovery Git 效果可能已完成而既有回执尚未结算
- **THEN** Git owner SHALL 按原请求读取实际后置条件，向回执 owner 返回已完成、待处理或未确认结果
- **AND** 无法证明的部分 SHALL 保留明确恢复入口；已完成提交或集成 SHALL 不被重复执行，业务生命周期继续由 Core 决定

#### Scenario: 取消后子进程尚未结束

- **WHEN** 调用等待已取消，但原 Git 执行单元仍在收束或无法确认是否结束
- **THEN** Git owner SHALL 保留冲突写入限制，直到原进程 owner 确认实际回收
- **AND** 后续查询 SHALL 只读实际操作现场，不恢复一次性 Ready 同步、不创建替代执行者或把取消回执当作资源已释放

### Requirement: Host Git 聚合与 Agent 原生 Git 具有明确边界

Host SHALL 保留第一方 Git identity、观察、材料、worktree、同步、集成、精确清理和真实 common-dir 协调。Agent SHALL 使用 Provider 的原生 Git，不经专属 Sdable Git 工具、Session GitEffect/GitControl 或自动 Git 续 Turn。Host SHALL NOT 承诺阻止 Agent 修改共享 refs；外部变更 SHALL 以原生锁、预期 OID、材料复检与后置核验处理。旧 Core Git IO SHALL 不复活。

#### Scenario: Agent 原生 Git 与 Host 共存

- **WHEN** Agent 原生 Git 与 Host 业务操作访问同一 common-dir
- **THEN** Host SHALL 保持自己的整笔协调并检查实际锁、预期引用与材料，不覆盖外部新事实
- **AND** 独立仓库与可并行观察 SHALL 继续工作，Host SHALL 不宣称原生 Agent 已进入自己的写队列

#### Scenario: 非 Agent 执行与关闭不选择 Codex

- **WHEN** Workspace 准备、Gate、startupService、Service 或 native release 经原业务入口执行，当前 Codex 选择缺失或变化
- **THEN** Host Git SHALL 独立于所选 Codex 和用户 Agent 配置供这些 owner 调用，返回实际 Git 结果
- **AND** 失败 SHALL 保留实际责任与主次错误，不伪装成 Agent 连接失败

### Requirement: Git 写入仲裁可观察且区分持久占用

Host SHALL 按实际 common dir 在操作预算内协调写入。短暂 lease 有界排队且可取消，获得资格后重新核验。持久 receipt 应标明原 owner 与恢复或放弃入口。返回占用者、操作与步骤、范围、持有时间、等待期限和队列位置；无法解析的事实保持未知。占用不阻塞独立仓库及只读请求，不代替原生锁、预期 OID、补偿或清理期限，且不控制外部 Git。

#### Scenario: 短暂 lease 竞争时排队

- **WHEN** 一个 Host 写操作请求遇到另一 owner 的短暂 lease，操作预算仍有余量
- **THEN** 请求 SHALL 进入同一 common dir 的有界队列并等待，不立即返回通用失败
- **AND** 等待期间 SHALL 不持有业务 Store 锁，其他仓库、只读观察和可取消的等待 SHALL 继续工作
- **AND** 取得资格后 SHALL 重新观察材料与目标，再执行原有完整写操作

#### Scenario: 等待超时或取消

- **WHEN** 排队到达操作截止时间、调用方取消或停止
- **THEN** 系统 SHALL 结算该等待且 SHALL NOT 执行 Git 效果
- **AND** 结果 SHALL 返回结构化 busy 状态，包含实际占用者、操作、范围、已持有时间、队列位置与适用的截止原因
- **AND** 已启动但未确认结束的原操作 SHALL 保留实际状态和 owner
- **AND** 后续合格请求可继续获得资格。

#### Scenario: 持久 receipt 占用

- **WHEN** 占用来自跨进程保留的持久 receipt，而非当前短暂执行
- **THEN** 结果 SHALL 标明其为持久占用、原 owner 与可用的恢复或放弃入口
- **AND** SHALL NOT 让等待者无限排队，也 SHALL NOT 删除 receipt、自动重放效果或把占用伪装成普通超时

#### Scenario: 占用者业务身份可读

- **WHEN** Host 向 UI 或调用方返回等待、busy 或恢复结果
- **THEN** 结果 SHALL 在可用时包含 Project、Change 与操作/步骤身份，并明确哪些事实未知
- **AND** 未能解析占用者时 SHALL 报告未知，供呈现方投影。

#### Scenario: 原生 Git 与既有边界不被扩大

- **WHEN** Agent、外部终端或 IDE 使用原生 Git，或清理处于既有排队/总期限
- **THEN** Host SHALL 继续依靠原生锁、预期引用、材料复检和后置核验处理，不宣称已控制外部进程
- **AND** 既有清理 120 秒排队上限与 10 分钟总期限 SHALL 保持不变
