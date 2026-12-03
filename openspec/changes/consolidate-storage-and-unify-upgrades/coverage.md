# Scenario coverage

状态：2026-09-30 五份 Current 与 Catalog 已同步，三个已承接 Change 已工程归档。当前 active delta 只在四个完整 Current Requirement 上附加四个证据不足的 Scenario；其他已成立能力以 `openspec/specs/` 为权威。下列旧 U01–U69 表保留原验证批次的边界，不将其中未运行或 Human 项批量改成通过；本次增量证据见本节及 [收口验证](closeout-verification.md)。

## 2026-09-30 收口增量

- 五份 Current 原有 108 个 Scenario 全部保留，合并后 161 个；Catalog 仍使用原 50 个 Definition，并接入历史来源 helper 的实际测试步骤。
- 第九轮全新隔离原生 App 完成七源准备、两个 Project 升级、旧 producer 历史回读、二次启动、来源变化拒绝与明确重新确认后的恢复；真实 Codex 重启后在原绑定加载历史并创建第二 Draft。U13/U19/U40/U43/U47 的代表性原生边界已有本次证据，不扩大到全部来源或 Human 验收。
- 真实跨进程 lease、OS 权限拒绝、转换进程中断与重试、旧 CLI 实际拒写及有限样本空间/耗时测量已有记录；U37/U41/U44/U48 的更广磁盘耗尽、同步失败、旧发布物矩阵和持久边界证明仍为 Proposed。
- 签名更新、自动更新、物理断电及其他未执行条目保持原状。历史失败轮次保留为失败，不以本次成功回写旧 Run。

## 历史逐场景验证记录


Current coverage 工具只覆盖 Current/baseline，OpenSpec strict 只校验文档结构。本表保留原场景编号，映射剩余 delta 与已推广 Current 的回归，并核对仍 active 的 app-update 与 application-exit 差量；同时列出受影响 Current 回归。实施时沿用既有 Test Definition/fast/full，不另建测试权威。

部分 Scenario 保留 Current 标题以保持追踪身份，例如“执行已确认的升级计划”“项目旧版本等待显式升级”；新正文已明确由 Host 自动准入，不再代表 Human 逐项确认。

## 实施证据索引

| 代号 | 实现与实际检查入口 | 证明范围 |
| --- | --- | --- |
| A | [应用准备与恢复](../../../apps/desktop/host/src/application_storage/tests.rs)、[跨范围转移](../../../apps/desktop/host/src/application_storage/transfers/tests.rs) | 七源转换、原始备份、WAL 回执、同请求续做、原件变化拒绝、两种全局代次与双向 transfer、恢复后保持关闭。 |
| C | [配置事务](../../../crates/sdable-core/src/configuration_storage/tests.rs)、[项目存储](../../../crates/sdable-core/src/project_storage/tests.rs)、[迁移与恢复](../../../crates/sdable-core/src/storage_compatibility/tests.rs) | CAS、文件替换拒旧句柄、独立数据库 owner、精确来源分支、完整对象和新激活代次、SQLite 副本与集合恢复。 |
| R | [Action 与 Session 结清](../../../apps/desktop/host/src/commands/turn_action_receipts.rs) | 同一事务中途失败全回滚、成功全提交、重开重放不产生第二事件。 |
| H | [Project 准入](../../../apps/desktop/host/src/project_data.rs)、[Host 准备](../../../apps/desktop/host/src/startup_preparation.rs)、[退出与更新 fence](../../../apps/desktop/host/src/control_plane/exit_coordinator.rs)、[安装结果判断](../../../apps/desktop/host/src/commands/app_update.rs) | Host 状态与受影响回归；不能替代真实窗口或安装包演练。 |
| B | [准备进度](../../../quality/cases/preview/storage-preparation.spec.ts)、[更新入口](../../../quality/cases/preview/app-update.spec.ts)、[退出进度](../../../quality/cases/preview/app-exit-progress.spec.ts)、[Agent 选择](../../../quality/cases/preview/agent-intents.spec.ts) | 浏览器 IPC fixture 中的界面、快照竞态、丢通知重取、项目切换、下载后等待明确更新。 |
| S | [writer 门禁](../../../scripts/check-storage-writers.mjs)、[发布兼容性门禁](../../../scripts/check-storage-compatibility.mjs)、既有 Node 合约与 OpenSpec strict | 登记及声明一致性；writer 扫描是保守写原语检查，另有人工调用链审阅，不证明所有运行时写入。 |
| N | [隔离原生脚本](../../../quality/checks/verify-storage-compatibility-native.ts) | 合并后最终生产源码的隔离 Debug 原生完成七源应用准备、新建 Project、Draft/事件/回执二次启动读回，以及真实 Codex ACP/ToolGateway 创建 Draft；旧 Project 转换、恢复、子任务与签名更新仍待验。 |

下表保留原定完整验证方法，状态列明确已取得的较窄证据及剩余门禁。U05–U08 沿用原能力，并未为本次存储重构增加新的支持声明。

## managed-json-persistence

Current 权威：[managed-json-persistence](../../specs/managed-json-persistence/spec.md)。

| ID | Requirement | Scenario | 拟验证方法及边界 | 状态 |
| --- | --- | --- | --- | --- |
| U01 | JSON 写入具有唯一归属与明确模式 | 应用与项目持久化各有归属 | 静态调用链+Host：迁库状态无旧JSON正常读写；剩余JSON只有登记owner；迟到回调拒绝。 | 已接入；A/C/S；实机全入口待验 |
| U02 | JSON 写入具有唯一归属与明确模式 | 发现未登记的 JSON writer | writer登记与可达调用检查：新增未登记writer失败；资源/缓存/引导例外说明有真实消费者。 | S writer 登记及拒绝检查；含人工调用链审阅 |
| U03 | 其他 JSON 模式保留恢复与真实性边界 | Principles 转移中断 | Core/Host：app新/project旧、部分提交、原回执恢复；实际依赖离线保持门禁，不丢transfer身份。 | A 混合代次与部分提交自动化 |
| U04 | 其他 JSON 模式保留恢复与真实性边界 | 缓存或权威文件损坏 | Core/Host：缓存可重建、权威原件保留；不可回写默认值；物理应用库损坏按全局失败处理。 | A/C 损坏与原件保留自动化；全缓存矩阵待验 |
| U05 | 其他 JSON 模式保留恢复与真实性边界 | 不可变材料或追加记录不完整 | Core/运行记录：同身份不同hash拒绝，JSONL截断准确诊断，不伪造业务恢复。 | 沿用既有实现；本轮未新增专项 |
| U06 | 其他 JSON 模式保留恢复与真实性边界 | 不可变 Bundle 版本一次发布 | Bundle：使用锁、原版本保留、暂存与发布后同步失败；不修改签名bytes。 | 沿用既有发布实现；本轮未新增签名专项 |
| U07 | 其他 JSON 模式保留恢复与真实性边界 | Tilt 启动中断保留可判定记录 | Host/Bundle：prepared/进程身份/gate各边界中断；未知进程不杀不重放，历史格式准入明确。 | 沿用既有运行记录；进程中断专项待验 |
| U08 | 其他 JSON 模式保留恢复与真实性边界 | 同一 Run 并发重建报告 | 测试运行产物：同Run lease竞争、report basis与同步未定；重建不改测试事实。 | 沿用既有报告 owner；本轮未新增专项 |
| U09 | 其他 JSON 模式保留恢复与真实性边界 | 引导回执位于被替换库之外 | Core：目标库尚不存在或旧目录已移走时，库外回执仍可验证/恢复；禁止open_or_create默认覆盖。 | A/C 库外回执与缺目标恢复自动化 |

## project-data-isolation

Current 权威：[project-data-isolation](../../specs/project-data-isolation/spec.md)。

| ID | Requirement | Scenario | 拟验证方法及边界 | 状态 |
| --- | --- | --- | --- | --- |
| U10 | Project 工作数据使用独立物理存储 | 两个 Project 保存工作事实 | Core：两个物理库/owner与材料根；同名命令、回调切换、重启后互不串扰。 | C/H 跨项目拒错 owner 与独立库自动化 |
| U11 | Project 工作数据使用独立物理存储 | 项目事实与应用配置分离 | Core/Host：全局配置和项目事实逐来源对照；未绑定 Change 的 Session 仍属原 Project。 | A/C/H 作用域分离自动化 |
| U12 | Project 工作数据使用独立物理存储 | 同项目 Action 与 Session 回执共同结清 | Core：同一连接事务注入中途失败；Action/事件/命令结果/Session ack 全有或全无，重开去重；核对两种 receipt 表不混用。 | R 事务回滚/重开去重自动化 |
| U13 | Project 工作数据使用独立物理存储 | 资源文件与数据库共同引用 | Core/原生：原始 bytes/hash 与目标引用对照；缺文件、错误 hash、半发布不得通过。 | C 原材料与完整集合校验；原生旧项目待验 |
| U14 | 应用共享状态使用独立应用数据库 | 应用配置与多个项目并存 | Core/Host：应用与A/B库分别提交；移除A不影响B/应用配置；应用库无项目正文。 | A/C/H 独立提交与移除自动化 |
| U15 | 应用共享状态使用独立应用数据库 | 应用配置并发编辑与提交失败 | Core：并发相同 revision 仅一次成功；SQL失败不先改内存；restore新代次拒旧token。 | C CAS/失败/reopen/旧句柄自动化 |

## project-management（已推广 Current，保留历史验证追踪）

Current 权威：[project-management](../../specs/project-management/spec.md)。

| ID | Requirement | Scenario | 拟验证方法及边界 | 状态 |
| --- | --- | --- | --- | --- |
| U16 | 业务激活等待所属数据准备与维护恢复 | 首次启动没有既有状态 | 原生隔离空目录：创建当前格式并进入Projects，不出现兼容升级选择。 | A；N 隔离首次启动部分证据 |
| U17 | 启动失败保留原件、Projects 入口与诊断身份 | 持久化配置无法反序列化 | Host/原生：未知字段、未支持协议、损坏各分支；关键全局和单Project可用范围不同。 | A/H 拒绝和诊断；原生完整矩阵待验 |
| U18 | 启动失败保留原件、Projects 入口与诊断身份 | 连续启动仍遇到同一损坏状态 | Core/原生：连续两次启动原件checksum相同，诊断稳定，无空库或默认值回写。 | A/C 连续拒绝与原件校验；原生损坏重启待验 |
| U19 | 业务激活等待所属数据准备与维护恢复 | 项目旧版本等待显式升级 | Host/UI/原生：第一次打开与窗口恢复自动执行明确计划，无需逐Store确认；B可用。 | H/B；layout 1 原生自动转换与真实 Board 已通过，其他来源仍待验 |
| U20 | 启动失败保留原件、Projects 入口与诊断身份 | 更高版本与损坏分别诊断 | Core/Host：Future/Unknown/Corrupt分别拒绝，原件不变；受支持Legacy不走此错误。 | A/C 已知未知与损坏拒绝；完整原生待验 |
| U21 | 业务激活等待所属数据准备与维护恢复 | 维护中断先于业务初始化恢复 | Host：原请求恢复发生在任何业务反序列化/默认创建/worker之前，无法确定则阻塞。 | A/C 原请求恢复；Host 启动顺序审阅 |
| U22 | 业务激活等待所属数据准备与维护恢复 | 业务初始化等待准备完成 | Host/浏览器/原生：业务 runtime 仅在 `applicationReady` 后启动；订阅先于启动可读到既有结果，Settings 订阅不主动探测；阻塞准备时 IPC/Provider/worker 均未进入。 | H/B 准备期间无探测 IPC、ready 后仅探测一次；订阅先于启动与检测失败重复挂载的 4 项 Node 合约通过；N 已有应用准备后回读，worker 全矩阵待验 |
| U23 | 业务激活等待所属数据准备与维护恢复 | 多个请求同时打开待准备项目 | Host竞态：两个窗口/自动恢复同时打开，只有一计划/一个owner；迟到旧代次回调拒绝。 | Host 合流与路径绑定已接入；多窗口原生竞态待验 |
| U24 | 启动失败保留原件、Projects 入口与诊断身份 | 非关键运行能力的记录需要维护 | Host/原生：缺Node/Bundle只阻Preview；未知进程记录不自动杀进程，不影响健康Project读取。 | 已接入独立运行诊断；Node 残留来源 Host 回归；原生专项待验 |
| U25 | 准备与激活进度由同一生命周期操作投影 | 正常准备自动完成 | 浏览器fixture+原生：一对话框、真实阶段、无七项选择/伪百分比，完成自动继续。 | B 单进度交互；N 自动应用准备；原生视觉待验 |
| U26 | 准备与激活进度由同一生命周期操作投影 | 窗口重建或通知丢失 | Host/UI：订阅与快照竞态、旧revision、重挂载和丢完成事件，回读原请求不重跑。 | B 旧快照/丢完成通知回读自动化 |
| U27 | 准备与激活进度由同一生命周期操作投影 | 准备失败与退出 | Host/原生：各阶段失败可重试；忙态退出后恢复；项目失败可返回Projects；无跳过入业务。 | A/H/B 失败与重试；原生安全退出断点待验 |
| U28 | 准备与激活进度由同一生命周期操作投影 | 项目准备期间切换到健康项目 | 原生/UI：A准备期间返回Projects打开B；A继续/失败可回看，同一请求不重建，A业务仍受门禁。 | B A 准备/失败与 B 可用自动化；原生待验 |
| U29 | 准备与激活进度由同一生命周期操作投影 | 移除中的项目被请求打开 | Core/Host：Requested/Quiesced与DataRemoved分别恢复；不升级已删除库、不默认重建、不跳过移除。 | C/H 移除恢复回归及准入审阅；原生阶段矩阵待验 |

## storage-compatibility

Current 权威：[storage-compatibility](../../specs/storage-compatibility/spec.md)。[剩余 delta](specs/storage-compatibility/spec.md) 只新增上述四个未收口 Scenario；下表保留历史完整范围。

| ID | Requirement | Scenario | 拟验证方法及边界 | 状态 |
| --- | --- | --- | --- | --- |
| U30 | 迁移步骤不可变且随拥有格式的发布物交付 | 已发布步骤被修改或迁移链缺失 | 构建/执行器：篡改checksum或删除步骤必须拒绝；不改已发布步骤补支持。 | S 已发布 checksum/缺链拒绝；C 旧转换校验码请求拒绝自动化 |
| U31 | 迁移步骤不可变且随拥有格式的发布物交付 | 发布兼容性能力 | 打包/调用链：声明与执行器和fixture同发布物；普通open/load无迁移分支。 | S 当前可执行文件 manifest；打包发布待验 |
| U32 | 数据升级显式准入并在备份副本上完成 | 执行已确认的升级计划 | Core/Host：Host自动准入，停止writer/重验/一致备份/暂存；WAL内已提交记录不漏。 | A/C WAL 一致副本及恢复自动化 |
| U33 | 数据升级显式准入并在备份副本上完成 | 来源变化或暂存转换失败 | Core故障注入：预检后源变化、备份/转换/校验失败不得发布，原件/原请求可定位。 | A/C 来源变化/损坏/暂存失败自动化 |
| U34 | 数据升级显式准入并在备份副本上完成 | Project 停写期间的新 Session 队列操作 | Host竞态：Human队列修订、恢复、claim新请求被拒；已进入写入排空且receipt保留。 | H Session 停写/队列回归；原生竞态待验 |
| U35 | 数据升级显式准入并在备份副本上完成 | Project 停写覆盖尚未派发的子代理 | Host/真实Agent：已持久未登记Turn的child/follow-up先按原路径收口，迟到派发拒绝。 | H 待发 child/follow-up 停写回归；真实 Agent 待验 |
| U36 | 数据升级显式准入并在备份副本上完成 | 首次运行与缺失旧数据分开判断 | Core/原生：离线盘、登记存在但data失踪、pending搬移、退役屏障，均不创建空库。 | A/C 缺来源/缺注册表/缺集合拒绝；离线盘原生待验 |
| U37 | 数据升级显式准入并在备份副本上完成 | 磁盘空间不足或写入所有权被占用 | 故障注入：ENOSPC/只读路径/跨进程lease；空间峰值预检；有界拒绝后重验重试。 | A/C lease 拒绝和空间预检；真实 ENOSPC/权限注入待验 |
| U38 | 关联 Store 作为完整集合发布并按原请求恢复 | 旧集合移出后进程中断 | Core/原生：旧目录移动与目标激活间杀进程；凭原回执恢复，不混代次或删备份。 | C 集合移动间中断恢复；OS 强杀待验 |
| U39 | 关联 Store 作为完整集合发布并按原请求恢复 | 发布完成但结清响应丢失 | Core/IPC：目标已持久丢回执/响应，重试只结清原操作；第二启动不再转换。 | A/C 发布丢回执/原请求结清自动化 |
| U40 | 关联 Store 作为完整集合发布并按原请求恢复 | 应用已升级而其他 Project 尚未准备 | 原生多项目：App已新、A新/B旧/C离线；按需准备；pending transfer可达先备份结清，离线阻该全局请求；remove阶段优先。 | A/C/H 混合代次及实际依赖离线；多项目原生待验 |
| U41 | 关联 Store 作为完整集合发布并按原请求恢复 | 发布后同步结果未确定 | Core故障注入：rename后目录fsync/回执失败，保留fence；核对目标后结清而非重新导入。 | A/C 原请求恢复；所有 fsync 故障点矩阵待验 |
| U42 | 升级与恢复保持既有业务事实 | 迁移历史与完整对象 | Core fixture：身份、事件顺序、完整payload、原字节、命令结果和资源指纹逐项对照；孤儿/缺证据拒绝。 | C 精确行/材料及 Host 业务回读；全部原生来源待验 |
| U43 | 升级与恢复保持既有业务事实 | 旧程序打开新数据或恢复备份 | 原生/副本：future拒写；显式restore完整范围、新代次、旧token失效；不自动恢复再升级循环。 | A/C 旧格式拒绝/完整恢复/新 token/禁止自动恢复循环；真实旧程序待验 |
| U44 | 升级与恢复保持既有业务事实 | 布局替换后旧程序重开 | 真实旧发布物/CLI/Bundle：已有writer停写及转换期间拒写；屏障后不造默认文件/旧库、不启动Provider；标记发布中断可恢复。 | 已实现屏障及删除旧入口；真实旧发布物拒写待验 |
| U45 | 升级与恢复保持既有业务事实 | 迁移包含未决 Agent 与子任务记录 | Core+真实Agent：已接纳/未知投递/中断/终态待结清来源保留身份，不重发或制造业务终态。 | C/H 记录保留与领域恢复回归；真实 Agent/未知投递待验 |
| U46 | 兼容性发布由来源样本与恢复验证支撑 | 支持来源的测试证据不完整 | 发布登记：每一声明来源有精确fixture、转换/回读/重开/第二启动；缺证据不得标支持。 | A/C/S 来源 fixture 和声明检查；发布证据尚不完整 |
| U47 | 兼容性发布由来源样本与恢复验证支撑 | 原生与真实 Agent 验证 | 原生App完成升级并二次启动；真实Agent经既有工具回读和受控修改有效Project，单元/fixture不可替代。 | N 部分原生通过；真实 Agent 未运行，门禁未通过 |
| U48 | 兼容性发布由来源样本与恢复验证支撑 | 布局切换与持久中断证据 | 发布演练：持久边界全矩阵、SQLite实际版本、混合代次、旧版拒写；进程退出与可控断电分开证明。 | C/S 部分持久恢复与 SQLite 版本；旧程序/断电/空间峰值待验 |
| U68 | 数据升级显式准入并在备份副本上完成 | 已发布 Project 保留准备与导入元数据 | Core：真实新建发布元数据、旧拆分/单库来源、已备份请求续做、原字节备份、显式恢复及第二次启动。 | C：6 项专项回归通过；[发布元数据测试](../../../crates/sdable-core/src/storage_compatibility/tests/publication_metadata.rs)，正式数据和安装版未验证 |
| U69 | 数据升级显式准入并在备份副本上完成 | 发布元数据损坏或来源含未知条目 | Core：损坏/错 owner/错 publication/非导入回执/未知字段/目录/链接/未知条目拒绝，并核对原件保留。 | C：6 项专项回归通过；[发布元数据测试](../../../crates/sdable-core/src/storage_compatibility/tests/publication_metadata.rs)，正式数据和安装版未验证 |

## app-update

权威 delta：[app-update](../add-macos-app-update/specs/app-update/spec.md)。

| ID | Requirement | Scenario | 拟验证方法及边界 | 状态 |
| --- | --- | --- | --- | --- |
| U49 | App 更新由 Host 下载并验证 | 下载签名更新 | 隔离更新源/原生：真实下载字节进度、正式协议签名校验后ready，不安装未校验包。 | 既有签名下载/安装测试入口保留；正式隔离更新包待验 |
| U50 | App 更新由 Host 下载并验证 | 下载或签名失败 | 网络中断/篡改包：拒安装、当前App可用，显式重试，暂存不冒充已验证。 | 既有拒绝路径保留；网络/签名故障演练待验 |
| U51 | 安装复用应用停止权威 | 下载完成且空闲 | Host/原生：下载完成保持ready，证明没有stop/install/restart；用户可继续工作。 | B 下载后 ready；H 源码确认无自动安装 |
| U52 | 安装复用应用停止权威 | 下载期间开始新会话 | Host竞态+真实Agent：下载期间准入不被暗停；下载完成仍ready。 | 下载期间保持普通准入；真实 Agent 并发待验 |
| U53 | 安装复用应用停止权威 | Human 确认或取消更新 | Host/原生：忙时一次确认，取消保留运行/下载包且只释放本请求fence。 | B 取消保留下载包；H fence 回归；原生待验 |
| U54 | 安装复用应用停止权威 | 停止或持久化失败 | Host故障注入：领域停止/receipt持久化失败不调用install，不重跑已经停止的工作。 | H 停止失败阻断回归；完整安装链故障注入待验 |
| U55 | 安装复用应用停止权威 | 安装失败 | 隔离App：确认未安装可恢复入口；部分/未知安装结果先核对实际身份，不盲重试。 | 已接入安装错误统一结果未定；SDK 源码核查；实际部分安装待验 |
| U56 | 安装复用应用停止权威 | 既有 Session 在安装时发送新 Turn | Host竞态：门禁前Turn被纳入停止；门禁后不接纳Human event或派发Provider。 | H Session/Turn update fence 自动化 |
| U57 | 安装复用应用停止权威 | Turn 已终态但 Action 回执尚待结算 | Core/Host：终态已持久但结清待做，安装门禁同步完成同项目结清；提交失败阻止安装。 | R/H 原子结清与停止回归；原生安装链待验 |
| U58 | 安装复用应用停止权威 | Agent 连接仍未收敛 | Host/真实连接：空Turn列表不等于连接退出；connection owner保留并阻止安装。 | H 连接 owner 保留回归；真实连接阻安装待验 |
| U59 | 安装复用应用停止权威 | 正常关闭连接与超时重试 | 真实本地ACP child：EOF/有界wait、超时/异常/保存失败、显式重试；不声称所有后代工具退出。 | 本轮未运行真实 ACP 关闭专项 |
| U60 | 安装复用应用停止权威 | 连接替换与未完成关闭记录 | Host：current/retired owner保留、close ack后移除；不以重启或缓存丢失证明工具收束。 | H current/retired 连接 owner 回归；真实连接待验 |
| U61 | 安装复用应用停止权威 | 空闲时点击更新并重启 | Host/原生：点击后原子复查空闲，无停止空确认；一次清理/安装/重启。 | H/B 显式更新入口；原生安装重启待验 |
| U62 | 安装复用应用停止权威 | 确认期间新工作进入 | Host竞态：确认绑定请求/revision/活动摘要；新增Turn/Process拒旧确认；取消不释放别的退出/维护fence。 | H 活动摘要绑定及 gate 已接入；完整确认竞态待验 |
| U63 | 新版启动统一完成业务前数据准备 | 内部安装后准备数据 | 隔离原生完整链：下载→用户更新→停止→安装→新版窗口进度→自动准备→业务，旧版不跑新转换。 | 统一新版准备已接入；签名内部更新全链待验 |
| U64 | 新版启动统一完成业务前数据准备 | 外部安装缺少更新记录 | 隔离原生外部替换：无旧更新意图仍先恢复/准备；无数据格式变化不重写Store。 | N 无旧更新意图应用准备部分证据；实际外部替换包待验 |
| U65 | 新版启动统一完成业务前数据准备 | 安装完成但数据准备失败 | 原生故障注入：安装成功与准备失败分别定位；原件/备份/请求保留，无自动回滚或重复Legacy泛化错。 | A/H 失败保留及分离状态；原生安装后故障待验 |

## application-exit

权威 delta：[application-exit](../unify-managed-process-execution/specs/application-exit/spec.md)。 本表列存储准备关联的两个场景，其余退出场景沿用原 Change 的 coverage-plan 并参与受影响回归；2026-09-27 新增的 E21–E23 见[退出静默失败回归](../unify-managed-process-execution/coverage-plan.md)。

| ID | Requirement | Scenario | 拟验证方法及边界 | 状态 |
| --- | --- | --- | --- | --- |
| U66 | 应用退出使用统一活动工作确认 | 未打开项目不等于本实例存在活动工作 | Host/原生：离线未激活无本实例资源不阻退出/安装；未注册但有Preview绑定、已知未知资源仍阻塞。 | H 未打开 Project 与真实本地 ACP child 并存的所有权审查/EOF/回收，领域启动槽仍拒绝；新版原生待验 |
| U67 | 所有正常退出入口共用同一决策 | 业务状态建立前退出准备中的应用 | Host/原生：无RegistryState时在备份/屏障/激活各断点正常退出、失败重试、强杀重启；原请求保留。 | H/B 同一应用级协调器、等待/失败快照回读、重试/取消与业务审查衔接；无业务状态原生持久断点待验 |
## 未改 Current 与相邻 active 的必要回归

这些场景继续由原 Spec 定义；本 Change 不复制第二份行为。实施验证必须把它们纳入受影响范围。

| 权威来源 | 场景 | 验证重点 |
| --- | --- | --- |
| project-data-isolation Current | 错误数据库或迟到回调；单项目数据库不可用 | A写入B拒绝，A失败B可用；异步绑定不随界面切换 |
| project-data-isolation Current | 移除一个项目；项目清理中断或迟到写入 | 最小恢复记录迁入应用库后仍可恢复，其他项目和源码保留 |
| project-data-isolation Current | 新布局重新启动；空 Stop 回执的归属证明 | 各项目库恢复且旧库退出运行路径；Stop 回执仅按命令身份与 payload 摘要归属，不猜测或丢弃空结果 |
| change-event-history Current | 移除后的迟到写入 | Remove 后不复用旧身份，不恢复已清除对象或历史 |
| storage-compatibility Current | 仅 payload 语义发生变化；相同版本号存在分支布局；App 更新未改变数据格式 | 独立数据版本和真实结构判断，不能以新DB版本掩盖语义 |
| managed-json-persistence Current | 两个编辑基于同一快照保存；替换后持久结果不确定 | 仍保留JSON的owner/CAS及不确定写入门禁 |
| application-settings Current | 检测失败与重复挂载 | startup runtime 延后到 applicationReady 后启动；页面仅订阅已存在的 owner 状态，不重复启动检测或连接 |
| unify-managed-process-execution application-exit active delta | Preview 所属项目已移除；退出时仅有空闲辅助进程 | 保留全部Host Preview绑定与直接连接owner，不把未激活项目放行扩成遗漏真实资源 |
| agent-subagents Current | 应用在子任务执行中重启；投递回执未知 | 保留原请求、不自动重放未知投递；本轮单个真实Agent/ToolGateway已通过，子任务与未知投递恢复仍待验 |

## 证据记录要求

实施时逐场景记录材料身份、来源fixture、实际命令/环境、产物路径和失败/恢复结果；不得提前填通过。原生安装、真实Agent及断电实验与机械检查分列。实际代码、文件/链接/Spec校验结果见 verification.md（内部记录未随公开源码发布）。

原批次逐项映射 69 项跨 Current/Proposed 场景：当时本 Change 50 项、app-update active delta 15 项与 Current-only 2 项，以及 application-exit active delta 2 项。该计数保留为历史范围；2026-09-30 存储收口后的 Current 与剩余 Proposed 以本文件开头和实际 delta 为准。

## 统一打开体验接管

U16—U29、U30—U35 的触发语义与本次新增打开/诊断场景以 Current 为准，新的执行绑定与证据见统一打开体验；上述历史行不再作为重复 Proposed。storage-compatibility 的同名 MODIFIED 只保留完整 Current 基线与四个尚未收口的附加来源/故障场景。原生全来源、签名内部更新、旧发布物与物理断电的待验项继续有效。
