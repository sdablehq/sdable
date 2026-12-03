# service-runtime/owned-runtime Specification

## Purpose

定义 Host 对 Attempt 私有运行目录、进程代次、停止回执和资源使用权的管理。观察、局部提交、失败补偿和显式重试遵循已登记的运行归属。

## Requirements

### Requirement: Attempt 资源按观测时的进程归属与代次统计

Host SHALL 消费既有资源 owner 登记的身份与运行代次，以有界系统采样向界面提供该 Project、Attempt 的 CPU、进程 RSS、实际观测峰值和进程明细。受管范围 SHALL 包含可核实的 Tilt 会话及其子进程、Service 主进程组及辅助进程组；SHALL NOT 仅以 Tilt 父子关系推断全部归属。重叠入口 SHALL 只计入同一进程一次。共享、未知与容器内部指标 SHALL 与宿主机归属统计区分，不重复相加；RSS 合计 SHALL NOT 宣称为独占物理内存。

观测 SHALL 为只读，不改变资源 owner 的启停、清理和恢复权威。

#### Scenario: 采样不可用

- **WHEN** 某项资源无法可靠采集或归属
- **THEN** 界面 SHALL 标记不可用或共享，而不是零占用
- **AND** 仍能可靠采集的部分 MAY 展示为明确标注的局部观测，并保留原结构化诊断；全部不可用 SHALL 返回采样失败
- **AND** 系统采样失败 SHALL 保留 Project、Attempt、失败阶段和源码位置，以及可得的采样命令、退出码、终止信号、有界标准错误与截断标记；这些事实 SHALL 随同一错误身份通过命令响应到达共享复制诊断，SHALL NOT 仅返回通用摘要或把终止信号猜作 App 退出原因

#### Scenario: Host 崩溃后归属未知

- **WHEN** 持久化 owner 回执存在但当前 Host 没有对应受管 Tilt 会话
- **THEN** 系统 SHALL 阻止自动启动替代实例，并保留人工检查所需的配置路径；SHALL NOT 宣称原会话已经清理
- **AND** 资源观测 SHALL 继续核查同一 Project、Attempt 的持久 Service 与辅助 owner；无法核实的部分 SHALL 明确不可用，不猜测归属

#### Scenario: 已登记进程脱离 Tilt 父子链

- **WHEN** 属于该 Attempt 的已登记 Service 或辅助进程不再位于 Tilt 的 PPID 子树
- **THEN** Host SHALL 按该 owner 的可核实进程组身份将实际 CPU 和 RSS 纳入观测

#### Scenario: 多入口与多 Attempt 归属

- **WHEN** 同一进程被多个受管入口发现，或者多个 Attempt 同时存在资源
- **THEN** 每个 Attempt SHALL 只汇总其核实归属的资源，同一进程在单次汇总中 SHALL 仅计一次

#### Scenario: 进程身份重用

- **WHEN** 系统快照中的 PID 已不符合 owner 记录的进程启动身份
- **THEN** Host SHALL 拒绝将该进程归入原资源，保留不可用诊断；SHALL NOT 仅凭 PID 计入其他进程

#### Scenario: 采样期间运行代次改变

- **WHEN** 采样读取与发布之间相关 owner 或 Tilt 会话切换运行代次
- **THEN** Host SHALL 拒绝发布旧代观测或将旧峰值写入新运行，后续采样 SHALL 可从新代 owner 正常取得结果

#### Scenario: 有界快照与真实时间

- **WHEN** 一次轮询汇总多个 owner 或复用短期缓存
- **THEN** Host SHALL 复用同一有界进程快照并返回该快照的真实采样时间；缓存命中 SHALL NOT 被包装为新的系统采样

### Requirement: Attempt 进程终态结合停止意图解释

退出码 SHALL 结合停止意图解释。

#### Scenario: 停止与清理

- **WHEN** Human 停止 Attempt
- **THEN** Host SHALL 确认资源释放；主动终止不等同应用失败，清理失败 SHALL 保留诊断
- **AND** 未完成清理而仍可核实存活的已登记资源 SHALL 继续参与观测；确认无可采样受管资源后 SHALL 返回无采样，不伪造零值

### Requirement: Bundle 运行可对账并保护资源

Host SHALL 保留运行身份和未完成状态；Bundle SHALL 提供按身份查询、停止与恢复。未知启动结果 SHALL 先对账，不能重复创建资源。

#### Scenario: Host 或 Bundle 重启

- **WHEN** 运行结果未知
- **THEN** SHALL 使用原 Bundle 和运行记录核对资源代次，返回运行、停止或无法确认的明确结果

#### Scenario: 清理失败或版本仍被引用

- **WHEN** 清理失败或 Bundle 仍被运行引用
- **THEN** SHALL 保留日志、运行目录和所需版本，拒绝破坏性卸载

### Requirement: 显式重试核查并回收遗留 Attempt 编排

Attempt 编排拥有其 Tilt 进程、运行目录和所有权回执。Host 失去进程内 Session 后，显式启动或停止 SHALL 根据既有回执与真实进程核查归属；只有旧 Host 已退出且进程身份、运行目录和 Attempt 一致时，才可停止遗留编排并调用 Provider 清理。清理确认后 SHALL 释放旧占用并允许新运行；失败 SHALL 保留回执及诊断。

#### Scenario: 宿主退出而 Tilt 仍存活

- **WHEN** Human 明确再次运行且旧 Tilt 已成为孤儿进程
- **THEN** Host SHALL 确认精确进程及 Attempt 身份，停止旧编排和 Service，完成清理后创建新运行
- **AND** 核查、清理及新启动 SHALL 出现在启动依赖记录中

#### Scenario: 另一宿主仍持有运行或身份不符

- **WHEN** 旧进程仍由存活 Host 持有，或 PID、命令、运行目录、Attempt 不一致
- **THEN** Host SHALL 拒绝接管与发信号，保留占用并说明原因

#### Scenario: 清理失败后重试

- **WHEN** Provider 清理失败或进程组尚未退出
- **THEN** Host SHALL 保留回执并阻止新运行
- **AND** 后续显式重试 SHALL 重新核查现存事实，成功清理后才释放占用

#### Scenario: Service 已停止但仍有编排所有权

- **WHEN** Human 请求退出 Host 或停止项目，Service 投影为 Stopped 但 Attempt 仍有 Tilt 所有权记录
- **THEN** Host SHALL 将该记录纳入既有停止边界，核查并确认清理完成后才释放所有权和允许退出
- **AND** 页面导航 SHALL NOT 触发上述进程核查或清理

### Requirement: 开发 Service 重编译后重新绑定原生窗口

Host SHALL 区分受管开发监督进程和可被重启的应用进程。监督进程仍存活时，应用窗口或 WebDriver 暂不可用 SHALL 在 Service 启动预算内投影为准备中并拒绝 Capture；恢复后 SHALL 从同一监督进程的子树重新识别应用进程并丢弃旧 WebDriver 会话。监督进程退出或预算耗尽 SHALL 失败并执行既有清理。

#### Scenario: 修改配置触发正常重编译

- **WHEN** Tauri dev 因源码或配置变更退出旧应用并启动新应用
- **THEN** Service SHALL 保留受管进程组并投影为准备中
- **AND** 新应用就绪后 SHALL 更新窗口身份并恢复 Ready，不得使用旧窗口或旧 WebDriver 会话采集

#### Scenario: 重编译未能恢复

- **WHEN** 重编译期间监督进程退出或就绪预算耗尽
- **THEN** Service SHALL 报告失败并清理完整进程组，保留具体诊断

### Requirement: Preview 启动与清理遵循同一进程归属

Host SHALL 给予 Preview Provider 完整 Service 启动预算和有限清理余量。Provider SHALL 在实际 Service 命令执行前持久记录受管进程身份，SHALL 在停止时验证身份、终止整个进程组并确认退出；超时或中断恢复 SHALL 使用同一记录。未确认进程退出时 SHALL 保留记录及工作区，SHALL NOT 声称清理成功。

#### Scenario: 冷启动使用完整预算

- **WHEN** Service 启动超过 90 秒但仍处于配置的启动预算
- **THEN** Host SHALL 继续等待 Provider 的成功或明确失败

#### Scenario: 停止包含忽略 TERM 的子进程

- **WHEN** Service 进程组包含不响应 TERM 的子进程
- **THEN** Provider SHALL 在有限等待后发送 KILL，并在确认无可运行成员后报告停止

#### Scenario: Provider 在启动后被中断

- **WHEN** Provider 尚未报告 Ready 就被中断
- **THEN** 后续清理 SHALL 从启动记录找到进程组并停止，再清理工作区

#### Scenario: 已记录的 PID 身份不符

- **WHEN** 已记录 PID 对应的当前进程身份不同
- **THEN** Provider SHALL 拒绝发送信号，并保留可诊断失败

### Requirement: 服务资格失败保留主错误与清理诊断

启动检查 SHALL 持久保留主失败及清理的次生错误，可按原运行身份读取。

#### Scenario: 启动失败后清理也失败

- **WHEN** 启动已失败且停止或工作区清理再次失败
- **THEN** 结果 SHALL 同时包含原始失败和清理失败，并保留原始失败阶段

### Requirement: 启动失败诊断保留原始错误上下文

Provider SHALL 在有界失败输出中保留常见长堆栈前的原始启动错误，而不只返回末尾堆栈行。

#### Scenario: 启动错误之后产生长堆栈

- **WHEN** 原始错误之后出现超过四十行的崩溃堆栈
- **THEN** 返回的启动失败 SHALL 包含原始错误和堆栈上下文

### Requirement: Attempt 运行事实只在所属写入范围内提交

系统 SHALL 以目标 Project、Attempt 及其 Service 实例确定运行命令的写入范围，在同一持久提交边界读取最新事实、校验该操作依据并应用本次变化。一个 Attempt 的运行提交 SHALL 保留其他 Attempt 的全部已提交事实，以及独立维护的 Project Service 配置、Change 选择、启动测试、接入资格、Workspace preparation 和 Capture 登记。存储的物理容器 SHALL NOT 授予调用方替换整个项目运行事实的权限。共享状态与通知 SHALL 仅反映已成功提交的事实；持久失败 SHALL 保留最后一次成功提交的结果。

#### Scenario: 不同 Attempt 交错提交运行变化

- **WHEN** 同一 Project 的两个 Attempt 分别读取运行状态并交错提交自身的合法变化
- **THEN** 两笔提交 SHALL 保留各自的运行基础和 Service Binding
- **AND** 后一笔提交 SHALL NOT 用较早的项目快照恢复或删除另一 Attempt 的事实

#### Scenario: 运行提交遇到独立配置与登记更新

- **WHEN** 一次运行操作取得输入后，Service 配置、下一次运行选择、Workspace preparation 或 Capture 登记已被另一合法操作更新
- **THEN** 运行结果 SHALL 只修改自己的目标范围并保留这些最新独立事实
- **AND** 被删除的 Capture SHALL NOT 因旧运行快照再次出现；已冻结的当前 Attempt 选择 SHALL NOT 被新选择改写

#### Scenario: 运行持久化失败后保持已提交状态

- **WHEN** 目标运行变化在持久提交时失败
- **THEN** 内存投影、持久事实与公开结果 SHALL 不发布未提交的运行变化
- **AND** 错误 SHALL 保留原生产者身份和原因，其他 Attempt 的已提交更新 SHALL 保持

#### Scenario: 失败运行提交在最新事实上重试

- **WHEN** 某运行提交失败后，另一个 Attempt 已提交变化，Human 或所属 owner 按既有规则重试原操作
- **THEN** 重试 SHALL 重新校验原操作对当前目标的适用性，并只应用仍合法的变化
- **AND** 重试 SHALL NOT 恢复失败时的项目快照或重复执行已经完成的外部效果

### Requirement: 运行观察只更新仍匹配的运行实例

系统 SHALL 在观察开始时捕获既有 Project、Attempt、Service、运行代次及实例归属，在写入观察结果时与当前事实重新匹配。匹配和应用 SHALL 处于同一写入边界。运行代次匹配只是必要条件；已经开始停止、停止完成或被移除的目标 SHALL NOT 被早先观察重新置为活动。观察 SHALL NOT 创建缺失 Binding、启动资源、改写冻结配置、形成 Evidence 或推进 Change 生命周期。过期结果 SHALL 作为未应用的观察处理；显式请求 SHALL 能回读当前事实，后台观察 SHALL NOT 发布过期状态事件。

#### Scenario: 重启后的旧代观察迟到

- **WHEN** 旧运行实例的观察返回前，同一 Attempt 已明确重启并形成新的运行代次
- **THEN** 旧观察 SHALL 不修改新代的状态、endpoint、资源引用或错误
- **AND** 后续新代有效观察 SHALL 仍能正常提交

#### Scenario: 同代停止后旧观察返回就绪

- **WHEN** 某代次的观察尚未完成，而该实例已进入停止或已停止，随后旧观察返回 Ready
- **THEN** 系统 SHALL 保留停止中的实际收束状态或已停止事实
- **AND** 观察 SHALL NOT 恢复该实例的活动状态或控制资格，即使 runtime revision 与 digest 没有变化

#### Scenario: 目标已移除时观察返回

- **WHEN** 某 Service Binding 或所属 Attempt 已通过受控删除移除，旧观察随后返回
- **THEN** 旧观察 SHALL 不重建 Binding、Attempt 或资源 owner
- **AND** 已保留的独立历史 Capture 和 Evidence SHALL 按自身归属保持可读

#### Scenario: 当前实例观察失败后再次观察

- **WHEN** 仍匹配的当前实例观察发生可诊断失败，后续读取恢复
- **THEN** 系统 SHALL 按既有运行错误规则保留当前实例的失败或未知诊断，SHALL NOT 将失败当作资源已经停止
- **AND** 下一次合法观察 SHALL 可更新同一实例，且不改变其他实例或 Change Stage

#### Scenario: 有效观察只投影运行事实

- **WHEN** 目标身份、代次、归属与当前操作状态仍匹配，观察取得新的可用性结果
- **THEN** 系统 SHALL 提交本次运行观察并发布对应当前投影
- **AND** 系统 SHALL NOT 由 Ready 的 Service 状态推断 Candidate、Change Ready、Human Accept 或 Evidence 接纳

### Requirement: Attempt 执行失败补偿保留主错误并可恢复

Host SHALL 只补偿本次操作新建的服务资源；沿原 owner 保留已提交效果、主错误与 handling_failed，并从已证实的效果继续清理。

#### Scenario: Run 或 Resume 部分启动失败

- **WHEN** Run、Resume 或独立 Preview start 在部分资源登记或启动后失败
- **THEN** Host SHALL 按原执行范围回收本次未完成资源并保留业务恢复所需材料，资源身份和失败阶段 SHALL 可读
- **AND** 补偿失败 SHALL 保留可重试事实，不能以原启动失败掩盖资源仍在运行
- **AND** Start SHALL 在自身 lifecycle 内识别本次实际发布代次并处理自身失败；Start 准入失败或复用已有运行 SHALL NOT 授予 Run 外层关闭先前运行的权限
- **AND** Start 成功后的 Agent 启动、步骤回执或 context 完成失败 SHALL 进入同一失败补偿边界，仅对 Start 回传的本次发布代次补偿；重新准入时 SHALL 先原子核验当前 source 与预期代次一致再撤销控制，新代次或已不存在时 SHALL 不受旧补偿影响

#### Scenario: 补偿过程中 Host 中断

- **WHEN** Host 在创建、资源关闭或补偿提交之间中断，随后重新打开或显式重试
- **THEN** Host SHALL 从同一已提交执行事实和真实 owner 判断已完成、待回收或无法确认，继续允许的补偿而不重复创建
- **AND** 无法证明归属或完成事实时 SHALL 明确保持未确认，不声明恢复闭环完成
- **AND** 首次 owner 尚未发布时，仅可在已授权精确 Scope 与所属排他写入边界收束实际 publisher 已知暂存尾部，不将未发布尾部冒称已停止资源或扩展为任意残留目录恢复

#### Scenario: 同一失败的多边界投影

- **WHEN** 执行主失败且资源或 Workspace 补偿再次失败
- **THEN** command response、ActionExecution 快照和事件 SHALL 投影同一主错误及 handling_failed，而不是把次生失败重分类成新的主错误
- **AND** Human 与 Agent SHALL 能读取本次执行的具体未完成资源及可行重试，不要求重复传递可推导资源身份

### Requirement: Attempt 日志区分尚未产生与读取失败

Host SHALL 将没有游标且文件尚未生成的首次日志读取投影为空内容和空游标，不生成错误。日志产生后 SHALL 使用既有游标增量读取。已有游标后的文件缺失、非法游标和其他 I/O 失败 SHALL 保留原错误及读取位置，不推断为空日志。

#### Scenario: 启动失败发生在日志产生之前

- **WHEN** 服务在产生日志前失败或仍待启动，界面重复读取尚不存在的日志
- **THEN** Host SHALL 返回空日志且不触发错误通知，原启动失败仍保留

#### Scenario: 等待后首次产生日志

- **WHEN** 空读之后日志文件首次生成
- **THEN** 下一次读取 SHALL 返回真实内容和游标，后续读取只返回增量

#### Scenario: 已读文件消失后恢复

- **WHEN** 已有游标的日志文件消失，随后以新文件代次恢复
- **THEN** 缺失期间 SHALL 保留错误与原游标；恢复后 SHALL 返回新代内容并标记连续性缺口

### Requirement: Attempt 日志按已接纳来源与保留策略读取

Host SHALL 从已接纳的原 Service、Attempt 和代次读取保留日志；服务选择、停止及材料可用性变化不重选来源，读取错误保留身份和游标。

#### Scenario: 运行各阶段读取合法保留来源

- **GIVEN** 所属 Attempt 保留合法 Binding，且请求的日志来源可以确认
- **WHEN** 服务处于等待、启动、运行、失败、停止中或已停止，Human 或既有授权调用方读取日志
- **THEN** Host SHALL 按实际来源返回内容、尚未产生的空读或独立读取诊断，不以服务必须正在运行作为读取条件
- **AND** 读取 SHALL 不更改启动结果、运行基础、资源状态或资源归属

#### Scenario: 服务选择或定义变化后读取保留来源

- **GIVEN** 下一次选择、当前运行基础或 Service 定义已变化，原 Binding 及可确认日志仍被保留
- **WHEN** 调用方读取原来源，包括显式空选择、A 替换为 B 或同一 Service 的再次运行
- **THEN** 读取 SHALL 按实际保留来源解释内容，不因缺少当前 Basis 成员资格而拒绝
- **AND** 服务标识相同 SHALL NOT 使新代内容被当作旧执行输出；只剩新代来源或连续性变化时 SHALL 如实呈现

#### Scenario: 材料不可用时读取保留来源

- **GIVEN** 已获准读取的 Attempt 保留合法来源，但当前或冻结 Bundle 不可用
- **WHEN** 调用方通过既有日志入口读取
- **THEN** Host SHALL 按资源身份读取实际日志，不要求安装 Bundle 或启动 Provider
- **AND** 依赖 Bundle 的新启动和专属操作 SHALL 继续按各自准入拒绝，日志读取成功不扩大这些权限

#### Scenario: 来源尚未产生与读取失败分别处理

- **WHEN** 合法来源首次尚未产生、产生日志后增量读取、已有游标后缺失、游标无效、发生轮转截断或其他 I/O 失败
- **THEN** Host SHALL 按既有日志规则分别返回首次空读、真实内容、连续性变化或结构化失败
- **AND** 恢复后 SHALL 按同一来源和游标规则继续；配置变化或服务停止不把真实错误转换为空内容，也不跨来源拼接

#### Scenario: 来源越界或移除后拒绝替代读取

- **GIVEN** 请求缺少合法 Binding、Project / Attempt 归属不匹配，或来源已按受控保留策略移除
- **WHEN** 调用方仍使用原入口或旧请求读取
- **THEN** Host SHALL 保留作用域拒绝或实际来源不可用结果，不从当前 Catalog、另一 Attempt 或新运行猜测替代来源
- **AND** 日志读取 SHALL 不重建已移除的 Binding；独立 Evidence 与 Capture 按各自仍成立的归属和保留规则读取

### Requirement: 短寿命资源观察与所属回收共享使用权

Host SHALL 协调已接纳的资源读取、回收与有界采样；被代替的身份不能发布旧结果，保留日志的真实故障须可诊断。

#### Scenario: 回收等待已接纳的实际读取

- **WHEN** 服务日志读取已获使用权且仍在执行，之后受控回收开始
- **THEN** 回收 SHALL 等待已接纳的实际读取结束再删除资源；新冲突读取返回不可用，其他作用域继续。

#### Scenario: 回收失败后按原事实恢复

- **WHEN** 回收在实际删除或提交中失败，之后显式恢复或 Host 重启
- **THEN** 原删除 receipt、Binding 和 Change 阶段 SHALL 决定剩余责任，不以锁释放判定成功
- **AND** 部分退役来源 SHALL 不被作为普通可读材料，已完成效果不重放

#### Scenario: 保留来源的真实失败继续可诊断

- **WHEN** 普通停止后读取合法保留日志，或来源发生非受控缺失、非法游标与 I/O 失败
- **THEN** 读取 SHALL 返回真实内容或保留来源、读取位置及稳定身份的结构化失败
- **AND** SHALL NOT 因停止或回收相关修复把真实失败统一改为空内容

#### Scenario: 采样期间资源身份变化

- **WHEN** 指标采样期间原 owner 已被受控关闭或替换
- **THEN** 该次样本 SHALL 返回不可用，不发布旧样本或以零值代替
- **AND** 未确认退出的 owner 与真实采样故障 SHALL 继续按既有规则呈现

### Requirement: 启动意图与所有者跨中断对账

Host SHALL 在持有 writer lease 时发布不可变的代次材料，并在创建进程前先持久化意图。

#### Scenario: Tilt 启动中断保留可判定记录

- **WHEN** 启动中断或另一 Host 请求同一 Attempt
- **THEN** 原 owner SHALL 区分意图、已登记的进程身份和已确认退出；身份未知时阻止自动重放和终止，须核实清理后才能申领新代次。

### Requirement: 服务阶段使用同一启动预算

Host SHALL 从当前 Service 配置取得预算，供本次启动、端点发布与 readiness 等内部阶段共享。

#### Scenario: 同一 Service 内部阶段共享预算

- **WHEN** 启动或发布端点后等待就绪
- **THEN** Host SHALL 只使用本次剩余预算。超时须结算失败、停止本代进程并清理本次登记，确认清理后才能重跑；已就绪的常驻进程不受启动期限约束。

### Requirement: 启动完成后仍可读取所属服务的持续占用

服务启动操作返回后，Host SHALL 从该 Project、Attempt 的持久 main 与 helper 记录提供当前归属和观察失败。短期启动 guard 的释放不能代替资源已停止的事实。

#### Scenario: 启动命令已返回但仍持有工作区

- **WHEN** 调用方在服务启动完成后请求该 Attempt 的资源观察
- **THEN** Host SHALL 返回可核实的作用域、代次、阶段、进程及逐项失败；同一工作区仍未结算的资源可被调用方识别，损坏或范围不符的记录不得投影为空闲。
