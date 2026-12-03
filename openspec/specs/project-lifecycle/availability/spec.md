# project-lifecycle/availability Specification

## Purpose

定义一个已登记项目在准备、激活或维护期间可以接纳哪些业务，以及如何隔离故障并恢复原请求。调用者可以据此判断同一项目请求的实际进度、可用范围与剩余恢复责任。

## Requirements

### Requirement: 项目准备按身份发布可用性

项目 SHALL 从 Inactive 经 Preparing、Activating 进入 Active。Host 先核验原维护请求和实际来源，在同一次准备中完成必要维护与升级、回读正式目标；必要业务 owner 建立且项目自身必要重启恢复成功后才发布项目激活。业务准入还须满足应用、停写、退出及移除门禁。已核验事实只对原项目、集合和请求有效。

#### Scenario: 当前格式项目正常打开

- **WHEN** 应用已经 Running，Human 打开一个当前格式的已注册 Project
- **THEN** Host SHALL 核验其真实数据，完成必要业务激活与恢复后才发布 Active
- **AND** 当前格式 SHALL NOT 产生虚构的备份或转换步骤；工作台首屏读取继续遵循界面所属的独立完成条件

#### Scenario: 存储准备完成而业务恢复尚未完成

- **WHEN** 项目数据已到当前版本，但 Session、Authority、Runtime 或其他必要业务恢复仍在执行
- **THEN** 项目 SHALL 保持 Activating，普通 IPC、Agent 派发和项目业务后台工作 SHALL 保持未开放
- **AND** 只有必要恢复和所属准入提交成功后才开放业务，单个句柄注册成功 SHALL NOT 提前发布 Active

#### Scenario: 项目失败与独立项目隔离

- **WHEN** 项目 A 准备或激活失败，而项目 B 的数据、资源和实际依赖均健康
- **THEN** Host SHALL 限制 A 的普通业务，保留 Projects 和 B 可用
- **AND** 同仓库未决 Git 排他或真实跨范围维护依赖 SHALL 继续生效，SHALL NOT 为制造隔离结果而绕过它们

#### Scenario: 应用维护需要项目数据

- **WHEN** 应用 Preparing 中存在已经接纳且确实依赖某项目的跨范围恢复请求
- **THEN** Host SHALL 仅准备并访问原请求所需范围，保持该项目普通业务关闭
- **AND** 依赖无法恢复时 SHALL 保留原请求和具体阻塞，不扫描激活无关项目或把失败当作没有待处理工作

#### Scenario: 关闭尚未完成时请求重新打开

- **WHEN** 项目的关闭正在执行、已经失败或仍有未确认的资源，而 Human 或 Agent 请求普通打开或新业务
- **THEN** Host SHALL 返回该项目当前不可用及原关闭进度或诊断，不建立第二组业务 owner
- **AND** 原关闭所需的结果接收、保存、诊断和合法恢复 SHALL 保持可用，未接纳的新业务 SHALL 不产生执行效果

#### Scenario: 完整关闭后明确重新打开

- **WHEN** 已注册项目的关闭已经成功，应用允许业务且 Human 通过既有入口明确重新打开该项目
- **THEN** Host SHALL 使用新的有效激活身份完成原准备及必要恢复，成功后发布本次 Active；首屏读取由界面独立结算
- **AND** 旧句柄和旧关闭结果 SHALL 无法写入或关闭新一轮项目，已经停止的 Turn、Change 工作和 Service SHALL 不被自动重跑

#### Scenario: 旧项目沿同一次打开完成准备与激活

- **WHEN** Human 打开一个受支持旧项目，且其来源、恢复事实与升级条件均可验证
- **THEN** Host SHALL 在同一次 Preparing 中按真实依赖完成恢复发现、必要维护和升级，验证目标后进入 Activating
- **AND** 项目自身必要业务恢复成功后才发布 Active 并继续工作台读取，不要求第二次重启或用先报错后重试的业务扫描推进正常升级

#### Scenario: 准备期间来源变化或旧结果迟到

- **WHEN** 恢复观察之后集合的激活身份或正式版本发生变化，或旧准备结果在原操作失效后到达
- **THEN** 原准备 owner SHALL 从实际已提交来源和原维护回执重新核验，旧结果不得清除恢复限制或发布 Active
- **AND** 已接纳维护的保存、收束和原退出规则 SHALL 保留，不重放已经确认完成的效果

#### Scenario: Project-owned 激活失败仍关闭业务

- **WHEN** Project 路径、配置、写所有权、数据库或必要 Project store 无法建立
- **THEN** Project activation SHALL fail closed，并保留原 Project 数据与其他健康 Project
- **AND** SHALL NOT 以 post-activation Change recovery outcome 掩盖 Project-owned failure

### Requirement: 打开操作持有项目准备和部分激活的恢复责任

同一 Project 的准备与激活 SHALL 由一个在途操作拥有，并复用既有请求身份、Project 身份、路径绑定与 revision 隔离旧结果。并发打开 SHALL 加入同一操作。调用方离开、取消订阅或等待结束 SHALL NOT 释放原任务、写入所有权或恢复责任。失败后 SHALL 保留主错误，附加收束失败；未确认资源已收束时 SHALL 保持受影响范围不可重新激活。

#### Scenario: 并发打开与窗口离开

- **WHEN** 多个调用同时打开同一项目，随后一个窗口离开或等待者结束
- **THEN** Host SHALL 继续持有同一准备与激活操作，只建立一组业务 owner
- **AND** 再次查看 SHALL 得到该操作的真实进度或结果，不因观察者消失而重跑维护

#### Scenario: 部分激活失败并重试

- **WHEN** 部分业务 owner 已建立而后续必要激活失败
- **THEN** 原操作 SHALL 收束本次已建立的资源，保留持久业务事实以及主错误与次生错误
- **AND** 原资源已确认收束后，显式重试 SHALL 从真实已提交数据与尚需处理的责任继续；资源未确认收束时 SHALL 拒绝另建一组 owner

#### Scenario: 重启与迟到结果

- **WHEN** 准备中进程中断后再次启动，或旧打开请求结果在新请求之后到达
- **THEN** Host SHALL 从正式数据、原维护回执与实际资源重新确定准备位置，沿已支持恢复规则继续
- **AND** SHALL NOT 从上次内存阶段推断成功；旧请求结果 SHALL 无法开放或覆盖新请求的业务准入

### Requirement: 项目准备报告已提交的步骤并保留故障范围

Host SHALL 只为所需 Project 准备其 management_path 对应的独立业务库及材料；项目身份、集合身份和激活实例共同约束读写。应用范围数据由应用准备负责。同次打开 SHALL 先恢复未结维护，依真实来源生成并自动执行所支持的计划；备份、转换、校验与启用的实际结果由存储 owner 提供。普通 Store 打开不得隐式转换。Host SHALL 从同一操作提供进度通知及按请求与 revision 回读的快照，包含实际阶段、步骤、失败诊断和重试结果；打开失败本身不授权替换备份。

#### Scenario: 新项目或既有项目首次准备

- **WHEN** 已证明是新集合，或首次打开已登记的现存项目
- **THEN** Host SHALL 仅为新集合准备当前业务数据库及受管目录；现存集合按所属 Project 核验后读取，禁止因路径缺失、旧格式、损坏或未知内容创建替代事实

#### Scenario: 中途转换失败后恢复同一打开范围

- **WHEN** 已提交一个存储步骤而后续步骤失败，或进程中断后再次打开
- **THEN** 准备 SHALL 从原维护请求、正式已提交版本与真实资源继续，保留成功步骤、失败位置、诊断及恢复引用；目标回读和业务激活完成前保持准入关闭
- **AND** 更高版本、未知布局、损坏或忙碌 SHALL 保留具体原因及原件，修复前再次打开仍给出相应限制；健康项目仍可使用

#### Scenario: 打开期间切换观察者或返回旧结果

- **WHEN** A 正在准备而用户进入健康的 B，或异步结果在切换后到达
- **THEN** Host SHALL 继续 A 的原操作；返回 A 可从同一请求的快照观察其实际步骤与结果；调用方离开或窗口重建不触发重放
- **AND** 合法结果只归原项目，错库或失效激活身份 SHALL 在读写前被拒绝，B 的业务和打开进度保持独立

#### Scenario: 激活与应用退出竞争

- **WHEN** 新开项目与应用退出竞争，或退出期间原项目准备或激活返回
- **THEN** 原应用门禁 SHALL 使未接纳的工作无效果，已接纳项目工作保持原责任；项目把完成的资源交给原收束操作，门禁关闭期间不开放新业务
- **AND** 取消退出后仅在原门禁允许时从实际结果继续，不重跑已完成的准备或自动恢复已停止工作

### Requirement: 激活后的恢复失败保持原 owner 所有

Project activation 成功后，Change、Action 或 WorkRound recovery 的失败 SHALL 保留在 `change-lifecycle`，Principle transfer recovery 的失败 SHALL 保留在 `project-governance`。两者 SHALL 以 owner-neutral typed post-activation recovery outcome 暴露，包含真实 owner、适用身份与 retry key。该失败 SHALL NOT 回滚已成立的 Project activation、关闭 Project 数据或阻止 Board 与普通 Project 读取。Project SHALL NOT 解析错误文本、合并 Principle owner 或创建第二 recovery state。

#### Scenario: 恢复 owner 失败不撤销 Project activation

- **WHEN** Project-owned 数据准备与激活已经成功，而随后的 Change、Action、WorkRound 或 Principle transfer recovery 失败
- **THEN** Project SHALL 保持 Active，准备快照 SHALL 以 ready 和 typed failed recovery outcome 结束
- **AND** Board、普通 Project 读取以及其他 Change SHALL 保持可用
- **AND** 原始 recovery failure SHALL 保留在其 `change-lifecycle` 或 `project-governance` owner，SHALL NOT 被改写为成功、Project blocker 或字符串推断出的新状态
- **AND** Host SHALL NOT 发布 all-recovery-complete 的 execution Workspace、orchestration 或 WorkRound 自动唤醒；显式操作 SHALL 继续受所属 owner gate 约束

#### Scenario: 显式重试或重启只重走恢复边界

- **WHEN** ready Project 存在 failed post-activation recovery outcome，Human 使用现有重试入口或重启后再次打开 Project
- **THEN** Host SHALL 重新调用原 recovery owner，且 SHALL NOT 重复已经成功的存储转换或建立第二个 Project activation
- **AND** 失败 SHALL 保留新的 typed outcome；成功后 outcome SHALL 变为 complete，并 SHALL 只执行一次正常的 Project-wide wake sequence。原 owner identity、retry key 与恢复依据 SHALL NOT 被替换
