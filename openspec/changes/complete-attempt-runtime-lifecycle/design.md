## Context

范围是 Attempt 执行与资源回收闭环。Current 的 Preview 停止规则互相冲突，代码也存在跨聚合准入和资源收口窗口。以下是基线代码及 Spec 的有边界检查结果，不是本 Change 实现验收。

### 同因问题清单

| 组 | 现象与触发 | 已确认的边界证据 | 原因与责任 | 关联路径与修复范围 |
| --- | --- | --- | --- | --- |
| L1 生命周期耦合 | 活动 Turn / 静态 lease 使 stop 拒绝；旧等待规则与拒绝规则冲突 | Current `preview-runtime` 的“释放等待 Agent”与“启停具有统一受管入口”；`commands/preview_lifecycle.rs` stop 使用 `preview_stop_fence`、枚举 Session 并仅等待静默；`control_plane/preview.rs` 的 `begin_runtime_operation` 对 automation / takeover 先拒绝；`implement_change_execution.rs::run_implement_change_goal` 背景失败分支无 Start 发布事实而关闭整个 Attempt Preview；`ManagedExecutionPreview` Stop disabled曾依赖automation busy投影 | Preview 在自身生命周期准入前跨用了 Session 停止 fence；租约被当成真实在途操作 | 普通 Human / MCP stop、Controller 关闭与旧控制失效；后台 ImplementChange / Provider 失败不再自动关闭整 Attempt Preview；start 和显式 Human takeover 保留各自语义 |
| L2 回收范围分散 | 单 Service 关闭不证明整组目录清理；多代 Tilt 与 Binding 消失可漏收 owner；ProjectStop owner 查询根不一致；Service 初建配置先于可恢复 owner 身份；Starting Binding 已提交而 Tilt generation 尚未发布 | 基线 Provider remove 是关闭步骤（本次删除伪入口，正式 stop / close 与最终 Attempt remove 分属 owner）；Tilt 每代目录与 owner 独立；`project_execution_stop.rs` owner 查询使用 `state.preview_runtime_root`，启动使用 Project root；`service_bundle.rs` 初建 mkdir / freeze 后才 prepare owner，正常中断可能留下 service.json 无 owner；import 此状态可跳过而 inspect / close 拒绝回收，不断言必然阻断 activation；`install_starting_bindings` 在真实 Tilt generation 发布前提交 Starting，早失败时没有 generation，原 scope.validate 将身份/path 与已发布 generation 混作一个准入条件 | 运行归属 / owner 枚举在各入口重复，Binding 投影被误当资源唯一事实 | Preview、失败补偿、Project / App 组合、已授权删除前回收；复用 owner，不做全仓资源框架 |
| L3 补偿结果不可追溯 | 已有 Workspace 补偿吞错；中断后是否完成不可证明 | `change_execution.rs::cleanup_unbound_draft_workspace` 忽略回读 / source / 移除失败；ApproveRun 外层明确区分 Workspace 是否预存并在失败调用补偿；Run / Resume 已有失败回收；Run 外层对 Start 错误无条件 Stop，可误关先前 Ready；postStart 回执 / context 的部分 `?` 直接返回而跳过恢复 | 有补偿但未把次生失败与恢复事实并入同一执行边界；新旧 Workspace 保护只在本次外层调用局部可读，Host 中断后缺少已提交新建身份，不能推断旧材料是本次新建 | 保留现有先前材料保护，以已有错误封装和回执补全恢复 |
| L4 文件与记录提交窗口 | Capture 文件生成后基础复核或登记失败留下本次文件；删除先删文件后 persist 失败留下活动缺件记录 | `projections_and_capture.rs` capture 先生成再 `append_control_capture`，delete 先 `delete_capture` 后 `persist_runtime_store` | 文件副作用与 RuntimeStore 提交缺少所属 owner 的可恢复收口 | Human 与 Agent Capture 的共同 owner、显式单 Capture 删除；不扩张历史 Evidence 删除授权 |
| L5 环境投影分叉 | 状态未包含已有环境 projection，Stopped 易被误作配置 / 能力不存在 | `commands/evidence_review/context.rs::for_attempt` 已供 Running Agent 和 reviewer 使用；status 尚未复用 | 现有事实工厂责任过局部，调用者重新解释列表 | 在最近共同 Host 边界复用工厂，status 消费同源当前事实；历史事实不回填 |

Project 注销已有数据回收出口；本 Change 只校准其执行资源前置收口，不将其误报为缺失删除能力。有限基线证据表明旧成功 Delete 可先 stop RuntimeBindings、再清 Core Attempt，却保留已 Stopped owner / Capture 私有目录。Project stop 的 Authority 枚举只覆盖仍存 Attempt，其 Binding 为空也按实际 owner 枚举；Core 已删且已停止的历史目录由既有最终 Project 注销的数据移除处理，普通 stop 不删、不将存在本身视为失败。本次不新增遍历所有无 Core 历史 scope 的扫描 / 自动 GC；未发现正常生产路径仍活动的旧无 Core process 残留证据，不以未知外改扩张支持范围。未知后代及不可靠归属目录保持既有支持限制。

## Goals / Non-Goals

- 闭环目标：合法启动和停止、启动部分失败、清理失败、Host 中断重启后的显式重试、多 Attempt / 多代隔离、真实 Agent 持续 Turn 与 Preview stop 独立。
- 非目标：全仓 DDD 重构、新建 Preview 聚合根、统一 create/remove trait、未知历史来源自动兼容、任意后代零残留、自动 Human Accept、Bundle 与 Evidence 生命周期合并。

## Decisions

### 领域与资源责任

| 对象 | 身份、状态与生命周期责任 | 生产者 / 消费者及失败边界 |
| --- | --- | --- |
| Change | 聚合拥有 Definition、Workspace 归属、Attempt 执行选择及治理生命周期 | Core 接纳 Human 命令，Host 执行；运行资源结果不能推断 Ready / Accept |
| Session / Turn | Session 聚合拥有对话及 Turn 执行、取消和终结；与 Change 关联不授予 Preview 停止权 | Session controller / Provider；Turn 停止只释放自身控制，不停止 Service |
| Attempt | Change 执行实体，承载冻结运行基础及精确运行归属 | Change 执行 / RuntimeStore；失败和恢复回到既有执行与 owner |
| Workspace | 属于 Change 的受管 Git 材料，生命周期由已授权 Change / Project 行为决定 | Git material 创建和验证，Host 补偿只删除本次可证明未绑定的新建材料 |
| Preview | Service Binding 的可观察投影及控制 lease，当前不新增聚合根 | Host Controller / Provider / Human / Agent；lease 可撤销，真实实例 operation 有界互斥 |
| Tilt / Service / Browser / Cua | Host 可核验资源，按 Project、Attempt、代次、实例归属关闭 | 已有 resource owner、控制或 worker owner；Bundle 运行器正常关闭内部资源，Host 不猜测未知后代 |
| Bundle 安装 | 共享交付身份，不能因 Attempt stop 删除 | Registry / delivery；卸载提交和占用保护由 `guard-preview-bundle-uninstall` 拥有 |
| Capture / Evidence | Capture 是登记观察原件；Evidence 独立接纳并拥有正式证据历史 | Capture owner 管文件与记录，Evidence admission 判适用性；stop / 重新 start 保留已登记 Capture；已授权最终运行资源删除移除其私有 Capture，而独立 Evidence 与正式审计按各 owner 处理 |

### 独立 lifecycle 与有界实例 operation

独立 Preview stop 不枚举 / 等待 Session，不用 `begin_change_stop` 阻止 Turn。关闭先取得 Preview 自身生命周期的唯一权并失效旧控制，再按既有 instance operation 预算收束真实在途请求。静态 viewer / automation / takeover lease 仅表示输入权，不代表 operation 正执行；它们不能成为 stop 的准入拒绝条件。UI Stop 同样不以 automation busy 投影阻断请求，readFailed / operating 保留；实际在途实例操作由 Host gate 判定 pending，输入与截图仍遵守既有占用约束。start 原有控制占用、Change stage、目标存在性与资源核验门禁保留，不能无差别放宽 `begin_lifecycle` 的所有调用方。

后台 ImplementChange 已持久接纳并调度后的 Goal / Provider 失败由既有 Goal / Change 与 transport 保留主错误及收尾，不自动关闭 Preview。Current managed-execution 的“后续失败复用停止与清理边界”在本 Change 的完整 MODIFIED Requirement 精准限定到所属业务 / transport；真正创建失败补偿仍只按 Start 本次 published generation。此区别不修改邻接的取消范围规则。

Human 显式 takeover 定位并取消确切占用 Turn，属于另一动作；此语义不改。Change / Project / App 组合动作分别调用各 owner，组合执行可决定正常或明确强制关闭策略，并保留每个结果。

### 回收沿 existing owner 扩展

一份精确运行范围覆盖 Service、Tilt、Browser、Cua 和私有目录；调用方不得各自猜 Binding 清单。stop / 重新 start 保留 Change Workspace、已登记 Capture 与既有日志策略；Accept / Delete 现有已授权最终 Attempt 删除移除 Binding、私有 Capture 原件及运行目录。独立 Evidence 原件、正式审计、共享 Bundle / 缓存和 Change Workspace 由各自 owner 保留或按另一已授权动作删除，不承诺所有历史 Capture 永久留存。操作依赖按逆序关闭，独立 owner 仍有收尾机会，所有需处理部分确认后才结算整组。已完成回执不能扩张成未知资源已完成；代次与 Project root 必须匹配。

采用已审查的“整组停止确认 → 目录外一份 receipt → 原子退役 → 删除 retired → Binding 原子提交 → 持久删除 receipt”顺序。receipt 位于 Project runtime 的 `removals/<project+attempt scope>/receipt.json`，固化 source 与同作用域的 `retired-<target>` 路径；只证明已停止及精确删除目标，不新增 phase / 逐资源状态机。目录退役沿用既有 Bundle 材料退役约束：正常 reader 只会读完整 source 或 NotFound，部分删除只发生在退休作用域。实际 `AttemptRemovalReceipt` 固化 `project_id`、`attempt_id` 和各 `RetirementTarget { source, retired, owner }`，owner 为已核验的 Service `SettledRunTarget` 或 Tilt `SettledTiltTarget`。路径从原 owner 确定，拒绝任意路径授权；原子退役使正常 reader 只见完整 source 或 absent，避免半删除 owner / helper 材料被正常 current validator 读取后挡住重试。

生产 `resource_import::prepare_project` 必须先调用 removal preparation 枚举 / 校验 receipt，并以 `StorageUpgradePackage` 当前版本验证让 retry 可达；普通 preparation 不执行删除、不做全局 GC。start / 新控制 admission 直接读取同一 receipt 拒绝未结删除，不增加 pending 集合。上层 Cleanup RuntimeBindings 与 Accept CleanupWorktree 保持唯一业务重试入口；Preview stop 不因此自动升级为删除 Workspace 的行为。

Host 以既有 ManagedJson 新 runtime kind `attempt-runtime-removal` v1 生产 / 读取 receipt，版本及 payload 原子提交，manifest / inspect 登记。无历史来源，numeric steps 为空，不虚构 v0→v1；RuntimeStore / Core layout 本次不改字段或升版，Node / Bundle 不参与 receipt 格式。相关 `storage-compatibility` delta 已在本 Change 建立。仍不预设统一 create/remove trait。

### 成熟约束比较与已批准接口

[Kubernetes finalizers](https://kubernetes.io/docs/concepts/overview/working-with-objects/finalizers/) 将待删除对象保留到所属清理条件满足。这里复用“完成前保留可恢复 identity”的约束：一份 Attempt receipt 保留精确已停止目标，既有 Cleanup / Accept 负责显式重试；不引入 Kubernetes controller、GC、逐资源 phase 或新的 Core pending state。

[SQLite atomic commit](https://www.sqlite.org/atomiccommit.html) 先持久化恢复材料再修改正式材料，并由提交边界决定恢复结果。这里只借用持久顺序与提交权威；RuntimeStore 已由 `ProjectFiles<RuntimeStore>` / `SqliteConfiguration` CAS transaction 拥有，COMMIT 失败 fence 直到重新打开。文件不属于数据库 transaction，因此沿已有 `ManagedJson` 原子提交、Bundle 目录退役 rename、Evidence `resources::retain` 的 hard-link + 目录 sync 模式扩展，不能宣称数据库原子性自动覆盖文件。

共同关闭接口位于 `commands::attempt_runtime_stop`：`stop_attempt_services_inner(state, project, attempt, AttemptStopMode, progress) -> Result<AttemptStopOutcome, ErrorInput>`；`require_settled` 把 pending / failures 保留为结构化失败。共同范围按 Binding 与实际 Service owner 并集、Tilt 多代 owner 枚举。Provider `close_scope` 复用 Browser / Native `close_instance` 与 Service `close_scope_resources`，Binding wrapper 只派生 scope，不建立第二关闭规则。最终删除由 `commands::attempt_runtime_remove` 持有 Attempt lifecycle，调用 receipt owner 的 `load / publish_settled / retire_and_remove_targets / finish`，RuntimeStore 原子移除所属 Binding 后才收尾 receipt。

Service / Tilt 首次尚未发布 owner 的失败只在已授权精确 Scope 与所属排他 publisher 边界收束实际生产者的空目录、稳定 lock、48 位十六进制 revision tmp；不造 settled 或删除 receipt，正式 / 未知材料仍拒绝。Starting Binding 已提交而 generation 尚未发布时，所属 owner 分开验证身份/path 与已发布 generation：无已发布 owner 的精确 scope 可进入排他 publisher 暂存收束，不补造 generation；有正式 owner 时继续严格核验真实 generation，不能借该例外放宽旧代次准入。Service 初建在首次目录 / 配置生产边界建立可恢复 owner 身份；已有 owner 的 Stopped 代次仍按既有 freeze 判定更新配置，未知无 owner 材料继续拒绝猜测。该规则由 Service start / close owner 统一拥有，不由 Capture 或上层补偿猜测来源；实现与失败注入由该 owner 的批次负责。

### Capture 文件与命令边界

纯 Host `preview_capture_files` 只依赖 Binding、正式 RuntimeStore 与文件系统：`begin_create` 分配精确私有路径及 `.pending-capture-v1-<id>.png` regular 文件，生产者写入该 staging；`publish` sync 图像并 hard-link 到正式路径。`commands::capture_files::create_registered` 持有既有实例 gate，统一 Human / MCP 的 basis 复核、target 验证、digest / metadata 和 `append_control_capture`，不再保留 Provider capture / delete_capture 或分叉 MCP 登记规则。Provider `capture_to` 只接收 owner 分配的输出路径。

创建与删除使用同一种精确 hard-link 标记，无新 JSON 或产品 state。创建提交前失败的标记可只有 staging；删除先 hard-link 原件为 marker，再从最新 RuntimeStore transaction 移除记录。`recover_instance` 只对 supported marker 读取正式记录：记录存在则保持同 inode 原件并清 marker；记录不存在则删 marker 所属原件后清 marker。COMMIT `CommitUncertain` / `Fenced` 不等于未提交；无法回读正式记录时保留原件和 marker，附加 handling_failed，直到生产 reopen 后再判定。

Project activation 在 RuntimeStore register + snapshot 可读之后、admitted 前调用 `recover_before_activation`。普通 read / delete 共用 lifecycle → instance operation gate → receipt 准入的短文件 / store 边界，拒绝活动删除或未结 receipt，不能与 Remove 重试退役并发；不在该边界调用 Provider 或嵌套活动 lease。创建继续复用既有 instance gate / lease 后验验证。Evidence 在同 gate 内取得 bytes 后释放，再交自己的 retain / 提交 owner，不嵌套跨 owner 写锁。

恢复只枚举本次 supported marker，不审计全部历史 Capture 存在性或摘要。无标记、源 captures 目录不存在（可能被最终 Attempt removal 退役）时没有 Capture 文件事务可恢复，允许 Project 打开进入原 Cleanup / Accept retry；实际 read 仍可明确报原件不可读。正常 stop / restart 保留 Capture；已授权最终 remove 清私有原件，Evidence 已 retain 的独立材料保持其自身生命周期。

### Workspace 补偿界限

已有 ApproveRun 外层的 `workspace_preexisted` 保护保留。`cleanup_unbound_draft_workspace` 返回 Result 并接收本次 `expectedWorkspaceId`，只在最新 Change 仍为 Draft、未绑定 Attempt 且身份一致时经既有 `verified_change_workspace / remove_managed_worktree` 补偿。失败附加到原 `StartupFailure.handling_failed`，发生在 `observe_failure` 之前，因此 response 与执行回执投影同一个错误。

Host 中断后不存在持久的本次新建 / 预存判据；旧 Workspace 保持未确认，不承诺启动时自动补偿，也不补造新持久格式。已提交 owner 事实可支撑现有显式 retry / delete，缺身份不能猜删。Start 以 `AttemptStartOutcome { bindings, published_generation: Option<PathBuf> }` 在自身 lifecycle 内一次读取 source 前后差异，返回临时本次发布事实，不新增持久字段。Start Err 的部分创建补偿由 Start owner 完成；Run 不外采 before、不无条件 stop 整 Attempt。Start 成功后所有 Agent / dependency / settle_effect / completion 失败统一进入 result；仅 Some 新发布代次调用 `compensate_started_attempt_inner(..., expected_generation)`。该 owner 在生命周期准入内先原子核验 current source == expected，再撤销控制和共享 close / require_settled；changed / absent 不动新代次或控制，unknown 保留错误。成功 outcome 在 completion transition 成功后写，失败 outcome 在全部 handling_failed 附加后写，不将 pending 当 Compensated。

### 环境事实同源

既有 `ReviewPreviewContext` 保留配置与冻结选择、当前 Service 及真实 Browser 观察层次。工厂已迁到 `control_plane::preview::environment` 最近共同 Host 边界，Running Agent、reviewer、status 同源消费；不新建探测或平行 availability 实现。停止仅改变当前运行与观察，不能删除配置事实；未知仍未知。历史复核存 dispatch-time 事实，不以当前 status 回填。具体能力契约继续引用 `align-evidence-review-contract`，本 Change 只拥有接线与生命周期投影。

### 失败及恢复

原执行失败保持主错误身份，补偿失败附加 `handling_failed`，快照 / 事件 / response 同源。已有 Run / Resume / ApproveRun 补偿先审查再扩展；预存 Workspace 保护必须保留。Capture 生成 / 登记与删除使用上述精确文件标记和正式记录恢复；不承诺跨文件与数据库天然原子，不用重建原件掩盖失败。进程或目录未确认时保留回执与必要恢复材料。已授权 Project 注销可以按既有契约删 Project 数据，普通 stop 无此权限。

## Implementation Order

1. 本批完整 delta、问题清单与 coverage；仅 Spec writer 修改这些文档。
2. 已批准的共同接口、成熟约束比较和 owner 清单按上述决策施工；文档记录实际边界与未验证范围。
3. 先收敛共有 owner / 错误 / 恢复边界，再适配 Preview、组合调用方、Workspace 与 Capture；共享文件唯一 writer。
4. 接线 status 同源工厂并验证旧路径零残留；有界互斥与 start 门禁各自验证。
5. 单元 / Host / native / 真实 Agent 分层验证，记录失败和限制；满足后再决定 Current 推广与 active delta 收口，不自行推断 Human Accept。

## 验证边界与相邻未修复问题

实际结果与 Native/App、真实 Agent 缺证由 coverage / verification 统一记录，设计落盘不等于运行成立，不扩张任意后代保证。

相邻 baseline 风险：`commands/attempt_runtime_lifecycle.rs::install_starting_bindings` 构造 Starting Binding 只保留 Capture、不保留旧 `orchestration_directory`；提交后而新 Tilt generation 发布前早失败或中断，若已有真实旧 owner，共同 Stop 的 Binding generation 与 owner generation 精确核验可能冲突并保留目录。baseline 同写法及 `resource_owner/process/import.rs::ticket_for_scope_raw` 已有严格核验，只有源码链证据，尚未运行复现，本轮未修复。此限制不能并入本批通过声明，也不能用无正式 owner 的暂存收束例外授权删除旧 owner。


## 2026-10-09 Capture 归属协调

独立登记和无当前 Binding 的历史读取、删除、文件恢复由 [encapsulate-preview-domain-boundaries](../encapsulate-preview-domain-boundaries/design.md) 收敛，替代依靠保留 stopped Binding 保存或发现 Capture 的实现方式。既有文件恢复、控制代次、普通停止保留原件和最终授权删除范围不变。历史验证记录不因此升级。
