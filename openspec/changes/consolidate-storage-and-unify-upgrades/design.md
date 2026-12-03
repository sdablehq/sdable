# 存储收敛与统一升级完整方案

状态：Proposed，实现已接入，最终验证及未完成发布门禁见 verification.md（内部记录未随公开源码发布）。核查日期：2026-09-26。原方案源码观察基线：2279d406d；下文现状表描述该基线，实施从已确认方案 c29425e68 开始。

产品行为由本 Change 的四份 delta 及已有 [App 更新 delta](../add-macos-app-update/specs/app-update/spec.md)、[应用退出 delta](../unify-managed-process-execution/specs/application-exit/spec.md)定义。本文说明设计和执行顺序，不形成第二行为权威。

## 后续版本归属提案（2026-10-15）

unify-database-storage-evolution 提议由每个数据库统一拥有库内结构与 payload 的版本、迁移和格式验证。本文第 3 节“逻辑模块继续拥有格式版本”、第 4 节独立领域格式账本参与版本核验，以及第 7 节按模块独立版本升级，保留为此前设计与实施记录；其后续目标由该新提案接替，不再作为同库对象继续独立版本化的并行提案。物理隔离、业务聚合、revision、原始审计、备份及未决恢复协议保持原边界。本 Change 剩余四个发布证明场景与验收状态不变；新提案仅建模，尚未实施或推广 Current。

## Context

### 1. 已核实的现状与根因

| 现状 | 证据与影响 |
| --- | --- |
| 七个应用 JSON Store | [ApplicationStore](../../../apps/desktop/host/src/storage_maintenance/apps.rs) 登记 Projects、Preferences、NodeRuntime、Principles、Agents、AgentIntents、PreviewFoundations。七是内部存储单元数量，不是七个用户决策。 |
| JSON 已有可靠写入原语 | [managed_storage](../../../crates/sdable-core/src/managed_storage.rs) 已有唯一 owner、revision/digest、排他 lease、临时文件、同步与替换。换数据库仍须保留这些领域冲突与持久后发布约束。 |
| 业务初始化先遇到旧格式 | [app_initialization](../../../apps/desktop/host/src/app_initialization.rs) 直接打开业务 JSON；[startup](../../../apps/desktop/host/src/startup.rs) 把失败归为 startup.initialize。原生 worker 和命令已有初始化失败门禁，不能描述成所有后台仍在运行。 |
| 前端未等待准备 | [App](../../../apps/desktop/src/App.tsx) 挂载业务入口，[ProjectLibrary](../../../apps/desktop/src/features/projects/ProjectLibrary.tsx) 同时显示诊断和维护入口；不能靠隐藏 Legacy 文案修复顺序。 |
| 每项目两个库及三份配置 | [ProjectDataPaths](../../../crates/sdable-core/src/project_storage.rs) 管理 Authority、Session、Runtime/Principles/Guide、资源及激活身份。两个 SQLite 文件本身不能提供一个共同事务。 |
| 已有跨库结清 | [turn_action_receipts](../../../apps/desktop/host/src/commands/turn_action_receipts.rs) 先提交 Action 再确认 Session receipt，依靠原身份重试；这是单项目合库后可以收敛的真实消费者。 |
| 已有可恢复集合发布 | [replacement](../../../crates/sdable-core/src/project_storage/replacement.rs) 把回执放在可替换 data 外，处理搬移间隙；应扩展而非重造通用迁移平台。 |
| 扫描也存在静默降级 | [storage_maintenance](../../../apps/desktop/host/src/storage_maintenance.rs) 的 registry 读取失败会退为空列表，部分 pending 查询忽略错误。新扫描必须准确报告，不把未读到当成没有数据。 |

运用第一性原理：表面是预期兼容状态与启动错误并现；触发是新版直接加载旧业务格式。最早可控错误环节是 Host 缺少业务前兼容准备。修复须同时覆盖 Host 准入、业务初始化顺序、错误分类和 UI 挂载；仅串联页面上的维护命令或吞掉 Legacy 不能消除原因。

### 2. 目标与边界

用户看到的流程是：更新软件 → 必要时自动准备数据 → 继续使用。用户不选择内部 Store，也不重复确认无损格式转换。

本次不建设云同步、分布式事务、跨机器数据库共享、数据库服务、通用 DAG 调度器或自动业务重放。自动数据升级不授权删除无法归属的记录、改写 Human 决策、自动降级、自动恢复旧备份或重跑 Agent。

## Decisions

### 3. 按数据归属收敛存储

| 范围 | 建议落点 | 内容与规则 |
| --- | --- | --- |
| 应用级权威状态 | AppData/state/app.sqlite3 | Project 注册表、Global Principles、Agent 配置与意图、用户选择的 Node Runtime、设置向导偏好（既有 app.preferences）、Preview Foundations 配置、项目移除的最小恢复身份。不得存入各项目正文。 |
| Project 级权威状态 | Project.management_path/data/project.sqlite3 | Authority、Session/Turn/子任务关系与回执、Project Principles、Guide、Runtime 配置及持久运行依据。每个 Project 一个独立物理库，继续验证数据库所有者。 |
| 不可变资源 | 原 Project resources 与既有产物目录 | 材料、附件、截图、签名/摘要引用的原始内容、Bundle 等按原协议发布。数据库存引用、归属和摘要，原 bytes 不因入库重编码。 |
| 可重建观察与诊断 | 原有 owner 管理的 JSON/JSONL/日志 | availability、metadata 等真实来源观察可重建；Action journal 是诊断投影，不能成为业务恢复真相。测试结果、运行恢复记录不可仅因扩展名相同就当缓存删除。 |
| 最小引导与发布状态 | 被替换集合之外的回执、激活清单、排他锁 | 用于判定哪个库可打开、恢复半途切换和阻止旧版写入。数量按维护操作/范围产生，不承载另一份业务模型。 |

主题与字体等外观偏好仍由 [application-appearance Current](../../specs/application-appearance/spec.md) 的 owner 管理，保留 `sdable.theme` / `sdable.appearance.v4` 两个 WebView localStorage 键；它们不属于本次七类 JSON 来源，不宣称已迁入应用 SQLite。窗口壳的外观可立即投影，业务初始化仍等待 Host 准备完成。

应用库不是跨项目共享业务库。Project 身份、管理路径和项目库 owner 相互校验；异步请求携带发起时绑定，界面切换不改变写入归属。项目移除只处理该项目及其必要登记。

逻辑模块继续拥有自己的 schema、格式版本、校验器和接口；同库不等于把所有模块合成一个对象。关系、身份、查询索引和约束用表表达；低频、不可拆分的配置载荷可保留有版本的 JSON 列，但禁止把整个应用或整个 Project 塞入一个反复全量覆盖的大 JSON。已有安全凭据存储的责任不因收敛而转入普通业务库或诊断包。

方案比较：继续分散权威 JSON 可以维持已有单文件安全，却不能消除同项目关联提交点；把所有项目放入一个总库会扩大故障/移除范围并违反当前物理隔离；继续每模块一个 SQLite 保留事务间隙；因此选应用一库、每项目一库，文件保留其有理由独立存在的资源与恢复职责。这是基于当前消费者的取舍，并非认为 JSON 天然不稳定或所有数据都应入库。

### 4. 事务与一致性

合库需要明确物理 schema 映射，不能让两个模块继续独立创建同一文件。现有 Authority 与 Session 都有 command_receipts、storage_format_history 和各自 PRAGMA user_version；两种 command receipt 的主键与语义不同，两个历史账本还有同名 baseline。

| 原模块内容 | 新单库映射 |
| --- | --- |
| Authority 业务表、索引及其 command_receipts | 现有无碰撞业务表保留原名；冲突回执表使用 authority_command_receipts， 保留 domain/command_id/payload_basis/outcome_kind/outcome_json 语义。 |
| Session 业务表、索引及其 command_receipts | 现有无碰撞业务表保留原名；冲突回执表使用 session_command_receipts， 保留 id/payload_hash/outcome_json 语义，不与 Authority 回执合表。 |
| 两套 storage_format_history | 分域保留为 authority_storage_format_history 与 session_storage_format_history，保留原步骤、checksum 和 baseline，不重写成一份虚构历史。 |
| Project Runtime/Principles/Guide | 各自命名表或有版本载荷及所属格式账本；需要关联约束的身份使用关系字段。 |
| owner 与全库版本 | 一个库级 Project owner 和新的整体布局 user_version；模块数据语义版本从其各自账本核验，不再互相覆盖全库版本。 |

Core 的 Project 数据库 owner 负责连接、事务和整体布局打开；Authority/Session 仓储通过其内部事务上下文参与同一提交，各自保留领域校验。Host 调用领域命令，不直接拼接跨模块 SQL。转换器必须更新表/索引/外键及全部查询的映射，验证两个模块以同一事务运行；原 open_project 的独立建库/版本判定不能直接复用。此处是已有两个消费者所需的共同责任，不扩展成任意 Store 插件框架。

沿用 SQLite、本机文件系统、WAL、FULL 同步和外键校验的方向；发布前核查实际打包的 SQLite 版本与修复情况。每个库只有一个明确写入协调 owner，事务短小且有界，读快照保持一致；外部进程、网络和大文件工作不得放在数据库事务内。领域 revision/expected revision 继续检查，不能以 SQLite 锁代替防止旧编辑覆盖。

首个必须证明的合库收益：一次 Turn 结清中，Authority 的 Action 状态/事件/命令结果和 Session 对该终态回执的确认，使用同一连接与事务全部提交或全部不提交。Provider 结果到达前后的持久记录及未知投递仍按原生命周期恢复；合库不创造外部执行的 exactly-once 保证。

同一文件上的两次独立提交不满足此目标。SQLite 的 WAL 模式也不保证多个 ATTACH 数据库作为一个集合原子提交，因此不保留双库后声称已有同项目事务。[SQLite WAL](https://sqlite.org/wal.html)

跨应用/项目的 Principles 转移、跨项目操作、移除目录和数据库/资源文件协作，继续使用各自领域请求身份、持久回执、准入隔离与幂等恢复。只提升实际共有不变量，不引入跨全库大事务。应用库合并减少配置发布点，但库级损坏会影响整个应用；备份、校验及范围化恢复是明确代价。

### 5. 内部更新与外部更新的汇合点

~~~mermaid
flowchart TD
  A[应用内发现更新] --> B[用户下载]
  B --> C[下载完成并校验签名]
  C --> D[用户选择更新并重启]
  D --> E[Host 封闭新工作准入并收束当前工作]
  E --> F[安装新版并重启]
  X[商店或手动替换应用] --> F
  F --> G[新版启动窗口壳]
  G --> H[恢复未完成维护并准备应用数据]
  H --> I[开放 Projects]
  I --> J[首次打开或恢复某 Project]
  J --> K[自动准备该 Project]
  K --> L[开放该 Project 业务与 Agent 准入]
~~~

应用内更新保留用户对软件替换时机的选择：下载校验完成只进入 ready；空闲也不立即安装。点击“更新并重启”后，Host 在同一个准入边界重查活动；有需要中断的工作才要求一次停止确认，空闲不弹空确认。确认后复用 ExitCoordinator、领域停止、回执结清和连接关闭，不用 UI 快照决定安装。

确认请求使用 Host 已有请求身份并绑定 operationId/revision 与所显示的活动范围摘要；UI 不再只发送 confirmed=true。如确认期间新工作进入，Host 必须拒绝旧确认并重新展示，而非默默中断新增工作。取消确认须释放本次拥有的 fence；并发退出或维护的 fence 不得被顺带释放。停止、持久化和连接关闭失败均阻止安装；安装结果不确定时先判定实际安装状态，不盲目重复安装或假装旧版运行状态完整。

老 App 只能检查当前可知的磁盘、活动工作和数据状况，不能执行新版本才拥有的转换。数据格式检查必须由新二进制根据实际来源执行，不能依赖“曾点击更新”、软件版本相等或上次成功标记。外部安装即使完全没有旧版更新记录，也走同一入口。商店是否采用 Tauri 自更新属于分发渠道约束，不能在未接入商店发布前声称已经支持其更新 API。

Tauri 官方提供分开的 download/install 和签名校验；保留该实现，不另写解包安装器。Sparkle 的 ready/install/relaunch 交互可作时机参考，当前平台无需增加第二套原生更新协议。[Tauri updater](https://v2.tauri.app/plugin/updater/)；[Sparkle User Driver](https://sparkle-project.org/documentation/api-reference/Protocols/SPUUserDriver.html)

### 6. 启动准备由 Host 持有

启动先建立可显示的最小窗口壳、准备状态查询、诊断与退出能力，然后由 Host 后台执行准备；不能在 Tauri 同步 setup 里长时间转换后才显示窗口。准备状态独立于尚未构造的 RegistryState。既有退出协调器也须前移到最小 Host 初始化，使 RegistryState 不存在时的正常退出仍被拦截：封闭新准备，在当前复制/转换分批边界暂停，在发布临界段完成持久边界后退出；等待有界，失败保留进程和回执供重试，不直接放行 ExitRequested。强制终止仍按非正常中断恢复，不宣称正常清理。

每个范围的最小运行状态为 preparing、ready、blocked；preparing 内投影检查、备份、转换、验证、启用等阶段。Host 持有当前状态；Core 持有持久兼容计划、格式校验、执行步骤和发布回执；UI 仅投影。不为每种 Store 新建产品生命周期。

应用流程：先读取库外未完成回执/激活身份，再检查实际存储 → 对支持来源自动生成并执行确定计划 → 重新验证并打开当前应用库 → 构建业务状态一次 → 开放应用命令与适用后台任务。兼容转换不得偷偷放进普通 Store 的 open/load。

Project 流程：应用登记可保留尚未升级或离线的 Project；首次打开、窗口恢复或其他激活请求先经过同一 Host Project 准备入口。准备完成前不建立可写业务句柄、不派发 Agent、不启动依赖该项目数据的回执/队列 worker。同 Project 并发请求加入同一次准备；其他健康 Project 可使用。首版不为未打开项目另造后台批量升级调度器。Project 正在准备时可返回 Projects 并打开其他健康项目，原 Host 操作继续；重进 A 回读同一请求进度，不再创建第二次迁移。

退出/安装不能继续把“注册了但尚未激活”一律当成无法验证的活动工作。停止集合由 Host 实际拥有的执行、排队请求、ACP 连接、Preview/Service 绑定及正在准备的操作确定，不依赖当前页或仅看已激活项目；已知未知结果或未收束资源继续阻塞。只是未打开/离线且本实例未取得执行所有权的 Project 不阻止正常退出，其持久恢复事实保留到以后准备；这不证明跨重启遗留的任意 Provider 后代已停止。验收必须同时覆盖离线无本实例资源可退出、未注册但仍有 Host Preview 绑定必须停止两种情况。

Project 激活前先读应用登记中的移除回执：DataRemoved 等已删除阶段只继续原登记清理，不转换或重建项目库；Requested/Quiesced 走原移除请求所需的专门准备、结清及关闭边界，不进入普通打开流程。现有停止流程需要 Authority、Session 与 Runtime 一起记录停止和结清事实，因此旧布局可在移除门禁内调用受控准备，再继续同一个移除请求；该路径不开放普通业务，也不产生新的移除授权。不能为了升级将要删除的库而绕过已确认的移除生命周期。

已完成启动而后准备某 Project 时，封闭其准入、排空已接纳请求并关闭句柄；覆盖已持久化但尚未登记 Turn 的子任务和 follow-up。旧句柄、旧 generation、迟到消息不能绕过门禁。更新安装、退出、移除与准备需要明确互斥顺序，不能各自持锁等待对方。

Preview/Service Bundle 的运行记录由拥有其格式的已安装执行器处理，在该能力进入前准备。Node 缺失、Bundle 不可用不能无条件阻塞整个 App；未知进程身份不自动终止或重放。所有实际访问路径必须调用所属门禁，不能只修复 Projects 页面。

### 7. 首次收敛与后续格式升级使用同一执行框架

一次用户可见准备可以包含多个内部步骤，但应用与每 Project 分别拥有计划、备份、请求、激活身份和失败范围，不构造覆盖所有 Project 的原子发布集合。

每个范围的执行顺序：

1. 先恢复原 pending 请求；校验回执与源、目标、备份身份。禁止先创建默认文件或以时间戳选“最新”目录。
2. 分类 actual source：首次使用、当前、精确支持的旧布局、更高版本、未知、损坏、未完成维护。区分未创建与已有登记但文件失踪/外置盘离线。
3. 取得稳定 writer lease，关闭对应业务准入，证明已运行的旧写入进程也已停止或受同一排他协议约束，排空已接纳工作/关闭句柄并重验来源；构造绑定来源摘要、目标、不可变步骤/checksum 的内部计划。
4. 预检可写路径、实际存储卷和备份/暂存/日志所需空间；按最大同时占用估算，空间不足时保留原件并给出可恢复失败。
5. 持久记录原请求，创建可独立打开的备份。SQLite 使用一致备份 API 或经证明的关闭/checkpoint 流程，不能只复制活跃主库而漏掉 WAL。[SQLite Backup API](https://sqlite.org/backup.html)
6. 在备份与回执已持久后尽早发布旧入口拒写屏障，再以已验证备份为转换来源；同请求记录该屏障替换，来源校验不能误把本次屏障写入当成外部改动。在暂存集合转换，重新打开验证数据库结构/外键、owner、实体身份与顺序、完整 payload、命令去重/回执、材料引用与摘要。校验通过前不启用目标；未知行或无损转换失败必须阻塞。
7. 完成目标持久化并重验旧版拒写屏障后发布集合。复用既有 replacement 的可恢复协议；应用范围扩展等价的有身份发布能力，不伪造 Project 身份。多次 rename 不是跨文件原子事务。
8. 持久结清目标身份，重新打开当前库；只有此时开放对应业务。通知丢失不撤销已提交数据，UI 可重新查询结果。备份保留至明确清理，不因准备成功立即删除。

初次转换映射：

| 来源 | 目标与特殊约束 |
| --- | --- |
| 七个已登记应用 JSON | 一个应用库，保持各配置值、revision 语义和确定的来源识别，不继续逐文件对用户确认。 |
| project-removals.sqlite3 | 应用库中的最小移除恢复记录，原请求、授权和进度不丢，正文不扩大到应用范围。 |
| 单 Project 的两库和三个业务 JSON | 该 Project 的一个目标库，统一数据库 owner，保留 Authority/Session 逻辑接口与独立格式账本。 |
| 激活清单、资源与材料 | 纳入同范围完整验证及发布，原摘要引用内容保留；引导回执仍在被替换集合外。 |
| 原 Global↔Project transfer 指针和回执 | 应用转换前先读旧指针，以注册身份定位相关 Project；可达时先备份并由维护入口结清同一原请求，再重验来源生成转换计划。相关 Project 离线或原请求不可确定时阻塞该全局关键准备，不搬走指针留下失去消费者的回执。 |
| 更早的共享库、principles.json 或有孤儿记录的布局 | 当前普通七 Store 执行器不覆盖全部旧共享布局。只有显式注册、归属可证明且样本无损验证通过的来源才自动转换；不能把用户当前升级失败一概当作可自动处理。 |

已有维护先按原执行器/回执恢复，不能被新计划覆盖。Global↔Project transfer 的维护入口复用既有领域算法与精确旧格式适配，路径从注册表验证后取得，不依赖尚未开放的活跃 Project 句柄；旧格式访问只属于该维护执行器。已有移除等领域请求：能依据持久事实结清的先结清；需要保留的未决事实完整进入目标，且新版恢复消费者一并切换。如果实际不变量要求另一 Scope 参与，则只扩到该请求的最小依赖集合并封闭相关准入；依赖离线可阻塞该全局关键请求，但普通离线项目不因此成为全局前置条件。无法验证新恢复路径的来源不进入自动支持名单。

后续升级仍按独立数据版本与模块步骤执行，软件更新不改格式就不迁移；复杂转换可采用同样暂存发布。不得借本次收敛改写已经发布的迁移函数或 checksum。格式登记沿用 [storage-compatibility-lock](../../../release/storage-compatibility-lock.json)，本文不复制一套可能漂移的版本号清单。

### 8. 必须处理旧二进制与缺失文件

现有 JsonStore 在 projects.json 不存在时创建空注册表。因此转换后直接删除旧路径会让旧 App 误认首次运行；仅在新库写入更高版本无法约束根本不读取新库的旧 App。

应用切换需先证明所有受影响旧 writer 已停止/受共享 lease 排他，再持久备份和库外回执；随后尽早在旧 projects.json 原位发布经过校验的拒写标记，当前一代 ManagedJson 可用其会拒绝的 future schema envelope；完成目录同步后再进行耗时转换，最终才激活新应用库。屏障不能追溯封闭已经运行的旧进程，因此旧进程停写证明是前置条件。该标记不存业务数据、不回退读取、不参与普通旧 Store 执行，是退役入口的版本屏障。Project/CLI/Bundle 其他可达旧入口也必须检查，不能只保护主窗口。

具体标记格式及共用排他需用每个承诺支持的旧发布物验证：已运行实例停写、转换期间重开拒写、没有创建默认值、没有新建旧双库/JSON、没有启动 Provider。不能仅凭当前源码推断所有古老二进制；若必要旧发布物无法可靠拒写，就先交付具有前向拒写门禁的桥接版本或缩小自动支持范围，而不绕过门禁发布。

回执必须位于被替换库外，启动不依赖待迁移的库来判断其自身是否可用。中断发生在标记已发布而新库未激活时，新版凭原回执续做，旧版继续拒写；不能移除标记恢复普通旧读路径。原备份不是自动降级目标。

### 9. 恢复与失败语义

| 中断/失败位置 | 处理与可用范围 |
| --- | --- |
| 预检、锁争用、磁盘不足 | 不开始发布；报告实际原因，释放空间或关闭占用后重新核对计划。等待锁有界。 |
| 备份/转换/验证未完成 | 保留来源、已有备份和原回执；识别本请求暂存，按原计划继续或重建尚未发布的暂存。 |
| 旧集合已移开，新集合未启用 | 初始化保持关闭；检查原回执/源与目标身份，恢复同一发布，绝不创建空库。 |
| 目标已持久、响应或完成通知丢失 | 核对同一目标后结清原操作，不重复导入或增加业务事实。 |
| 目录同步/安装结果不确定 | 保持 fence 和诊断，重开核验磁盘/安装身份；不按“完全没写”盲重试。 |
| 应用关键数据未来/未知/损坏 | 保留最小窗口壳与诊断/恢复入口，拒绝全局业务；已知旧格式不显示 startup generic error。 |
| 单 Project 未来/未知/损坏/离线 | 标记该项目受阻，允许返回 Projects 并打开其他健康项目；不得注销项目或造空库。 |
| 程序被退出、系统终止或断电 | 下一次启动先恢复原维护。退出时只停在持久边界，不提供跳过升级进入业务的入口；进程杀死测试不等于断电证明。 |
| 备份恢复 | Human 明确选择范围与备份并确认升级后写入会被替换；按真实跨 Scope 不变量确定完整恢复集合，分配新激活身份，拒绝旧 token/句柄。若当前 App 不支持备份格式，则明确需要匹配的恢复环境；不能恢复后立刻自动再升级形成循环。 |
| 数据已成功迁移但业务初始化失败 | 不撤销迁移、不自动降级；展示真正失败，保留已提交数据与备份。 |

正常升级自动执行不涵盖损坏修复或删除记录。无法无损转换时停在明确诊断；需要用户决策时展示受影响记录、归档及副本演练结果，再处理该具体操作。

### 10. 用户界面与进度

复用 [ProgressDialog](../../../apps/desktop/src/components/ui/ProgressDialog.tsx)；中文/英文同步。前台范围使用一个进度框，内部任务列表放入按需诊断详情，不显示七个选择框。

| 阶段 | 默认中文 | 默认英文 |
| --- | --- | --- |
| 预检 | 正在检查数据 | Checking your data |
| 备份 | 正在备份数据 | Backing up your data |
| 转换 | 正在升级数据 | Upgrading your data |
| 校验 | 正在验证数据 | Verifying your data |
| 发布 | 正在完成升级 | Finishing the upgrade |
| 恢复 | 正在继续上次升级 | Resuming the upgrade |
| 打开 | 正在打开项目 | Opening project |

阶段没有可靠总量时使用不定进度；有实际字节/记录总数才展示数值。不得以七项等权、计时器或跳到 100% 制造百分比。完成自动进入后续步骤，不要求第二次重启或点击完成。

Host 快照只提供当前消费者需要的 request/scope、递增 revision、状态/阶段、起止时间、可用的实际计量和具体失败。前端先订阅再查询快照，忽略旧 request/revision 的事件；重建窗口后从 Host/持久回执恢复视图，事件通知丢失也可回读。同一状态只投影一次失败，不同时显示升级和 generic startup 弹错。

应用级忙态不提供“跳过”或关闭对话框进入业务；Project 级忙态提供“返回项目列表 / Back to projects”，仅离开当前投影而不取消 Host 准备或开放该项目业务。应用退出仍可用并由 Host 在安全边界收束。失败态提供重试、查看诊断、退出；项目失败增加返回 Projects。恢复备份属于独立、明确的数据替换操作，不能成为每次失败的自动动作。诊断包含范围、阶段、请求、来源/目标和底层原因，不默认导出业务正文或凭据。

### 11. 实施顺序与提交边界

| 阶段 | 范围 | 必须形成的可执行闭环 |
| --- | --- | --- |
| 0 | 本提案及 Spec 对齐 | 方案、差量、来源登记范围、验收矩阵可审阅；不宣称能力已实现。 |
| 1 | 存储与执行器 | 建立应用库和每项目业务库；替换生产读写路径；同项目结清事务；副本转换、旧版拒写、恢复与旧路径零残留。此阶段的转换仅在隔离 fixture/副本演练。 |
| 2 | Host 业务前自动准备与 UI | 窗口先可见；应用/项目准入；自动执行与重开；一份真实进度；故障重试；移除逐 Store 普通升级入口。 |
| 3 | 更新入口收口 | 用户更新并重启；活动工作确认/停止；内部与外部替换后相同准备；安装与数据准备结果分别可定位。 |
| 4 | 交付证据与推广 | 故障注入、原生内外更新、真实 Agent、多项目与真实旧发布物拒写；源样本全覆盖后更新 Current 并收口相关 delta。 |

设计上先稳定存储范围，再把自动升级接到完整启动流程。开发可做小而内聚的提交；面向用户的布局切换不得只发布阶段 1 而缺少自动恢复与启动门禁。阶段 1—3 是同一次面向用户发布的完整链，除非先交付经独立验证且不改布局的前向门禁桥接版本。没有 fixture 的历史来源不承诺支持；不能先全面自动化再补恢复。

所有替换先移除被替代的正常业务入口，历史 decoder 只留在明确的维护执行器；不保留双写、普通加载旧 JSON、静默 fallback 或双库运行。备份与拒写标记是明确登记的恢复/拒绝材料，不是可回退的旧实现。

### 12. 验收与风险

[coverage.md](coverage.md) 对每个 delta Scenario 指定拟验证层与证据边界。除成功和二次启动外，必须覆盖 WAL 中已有提交、同版本分支布局、跨项目身份、pending 子请求、转移/移除、磁盘不足、lease 冲突、每个持久边界崩溃、响应丢失、旧二进制重开与未知版本拒绝。

数据库整合最大的工程风险是调用方仍绕开共同事务、跨 Scope 回执在新旧布局间失去消费者、应用关键库故障扩大影响及旧版误建默认数据。发布前分别用事务回滚注入、混合代次恢复、应用备份恢复和真实旧发布物证明。大库备份的磁盘峰值与时长应在代表性副本测量后给出，当前不承诺迁移秒数。

WAL 活跃库不得放入网络共享或当作云同步文件。源码可位于不同目录，管理库的物理卷仍需满足本机锁/同步保证；外置盘离线按 unavailable 处理。跨机器同步不在本方案范围。[SQLite WAL](https://sqlite.org/wal.html)

App 签名/公证、更新源部署和渠道资质仍是独立发布条件；本轮没有操作或验证正式分发。单元、浏览器 fixture、进程崩溃、原生 App、真实 Agent 与断电模拟分别记录，不互相替代，也不推断 Human Accept。

## Coordination

本轮采用已记录的“均衡”：按不确定性、影响范围、可验证性和返工成本分配，见 [agent-subagents Current](../../specs/agent-subagents/spec.md)；原始分派记录见归档 Change。主 Agent 负责总设计、关键取舍、应用配置/迁移集成和最终审阅；两名 gpt-6-sol 分别承担 Core 项目存储与 Host 升级/启动；一名 gpt-6-luna 核对 Spec、实现同库回执桥接并维护受影响 Host 回归。Luna 的机械核对不替代架构/安全恢复验收。本轮是外部 Codex 协作，并非 SDable 受管子任务端到端能力证明。

## Implementation notes

- 应用的七个配置以 `configuration_values` 的独立类型行落在 `state/app.sqlite3`；移除请求也在此库。项目业务、Session、Runtime、Principles、Guide 落在 `data/project.sqlite3`。配置 row 的稳定 writer lease 同时绑定数据库名称与 kind，不会将不同项目误认为同一个 writer。
- 核心的统一表名只重命名实际冲突的 command receipts 和 format history；原 Authority/Session 领域接口保留，普通入口不再读旧双库或旧配置 JSON。
- 应用原 `projects.json` 保留 future-envelope 拒写屏障；原七源字节、已提交 WAL 的 removal 副本及原请求回执保留在库外归档。Preview foundations 的实际旧路径含 `bundles`，历史登记遗漏该层的路径也仅在维护适配器内识别；两处并存拒绝合并。
- 普通项目按需准备；全局 Principles transfer 只连带准备原请求真实依赖的项目，离线则保留全局门禁。Project transfer 标记随完整集合保留，锁文件不能被当成未知业务数据。
- 应用备份恢复限于尚无升级后业务写入的代次。恢复旧格式后持久保持 `Restored`，要求匹配的恢复环境；重启不会自动再升级。项目完整恢复使用新激活代次与配置 revision。
- 更新下载只到 ready；安装时在同一准入 fence 下重查活动摘要。安装器一旦返回错误即进入结果未定，禁止同进程再次下载或安装；不能以可执行文件未变推断整个应用包未变。重新启动前仍不能绕过新增活动工作的准入检查。
- 普通 UI/IPC 逐 Store 升级与 restore 协议已撤销；高级诊断保留格式状态，恢复使用完整范围。未修改已发布格式锁；没有因此扩张真实旧发布物或分发渠道支持声明。


### 2026-09-27：原发布元数据属于受支持来源

运用第一性原理：升级拒绝 `preparation.json` 的最早冲突是 Project 来源清单与发布写入协议不一致。`PreparedProjectData` 在暂存创建时写入准备清单，整体 rename 发布时仍保留该文件；显式导入还保留 `import-plan.json`。旧升级 fixture 手工创建已激活目录，缺失这些真实产物，因而未覆盖正常来源。补充回归后，未修复执行器返回了相同的 `Unregistered Project source entry preparation.json`。

复用检查：`project_storage::ActivationManifest` 已拥有准备与激活身份，`project_import::publish` 已拥有导入回执，`PreparedReplacement` 已拥有备份和维护续做。继续使用既有 lease、snapshot、staging 和新 activation；只在兼容性来源准入与暂存转换共用元数据验证，导入回执的结构由原 producer 定义。没有新增跨模块协议或恢复状态，也不反向引入 Project storage 对 import 的依赖。

已知文件须先核验结构、Project/publication 身份、显式导入种类及安全普通文件路径，才作为历史发布元数据接纳。原始 bytes 留在完整备份，目标集合不继承旧发布元数据；未知条目继续阻止发布。该规则同时应用于拆分库升级、旧单库升级、已备份原请求续做和显式备份恢复。冻结迁移步骤、历史 checksum 和计划身份保持不变，正式数据不通过手工删除文件解除门禁。

证据限于临时目录下的 Core/Host 测试与结构门禁；本修复不宣称安装版或正式 Project 已恢复，不改变本 Change 的 Proposed 状态。

## 部分 Current 收口

统一打开体验、按需诊断与自动准入基线见统一打开体验。本设计保留原有存储和发布边界说明；已成立的 Requirement 以 Current 为准，剩余 delta 继续记录未完成验收的附加场景。
