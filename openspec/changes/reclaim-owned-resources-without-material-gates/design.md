# 现状、owner 与结算边界

| 入口 | 当前 owner 与实现 | 拟议完成条件 | 失败与恢复 |
| --- | --- | --- | --- |
| Delete Change / Remove | Core 按 Project、Change、操作及 revision 记录清理并提交结果。Host 停 Session、移除 Attempt runtime 与工作区、清理材料和会话。当前 Host 在逐步清理前检查未结算 commit，Core 的删除接纳依据 Change 阶段、revision 与原请求身份。[Host 编排](../../../apps/desktop/host/src/control_plane/change/cleanup.rs#L12) · [Core 准入](../../../crates/sdable-core/src/authority/cleanup.rs#L145) | 确认业务写入收束或已可靠隔离后，由 Core 提交业务数据、执行绑定退役和阶段或移除结果。Delete 保留方案并进入 Cancelled，Remove 永久去除已取消方案及上下文引用。独立资源的未决效果由原回执保留，业务提交后仍可读回。 | 同一请求继续。真实写入仍可能生效时，仅保留依赖其结论的资源与步骤，原写入 owner 只核对已发生的效果，不继续业务写入。先处理无依赖的步骤；若回读确认已完成正式交付，按 Done 边界保留相应记录。 |
| 终态 Workspace / Attempt 清理 | 原业务 owner 授权资源范围。Attempt owner 已有持久删除回执，确认关闭、删除所属私有目录，再提交 Binding 并结清。Git owner 的工作区回收目前沿用精确提交合约，校验旧 OID、分支、登记和 SettledMaterial；首次采集时也依赖可打开的原 Workspace。Accept 进入只剩清理的恢复路径时也用原工作区清理身份。[Change Workspace 调用](../../../apps/desktop/host/src/commands/change/lifecycle/change_cleanup.rs#L74) · [Git 核验](../../../apps/desktop/host/src/git/temporary_cleanup.rs#L33) · [Attempt 删除回执](../../../apps/desktop/host/src/commands/attempt_runtime_remove.rs#L99) · [Accept 恢复](../../../apps/desktop/host/src/commands/change/acceptance/acceptance_recovery/integrated_cleanup.rs#L4) | 实际使用者已收束。已登记目录、专属登记和专属 Git 引用按原范围移除，Attempt 私有目录与绑定按原回执结清。独立确认目录归属后可先删目录；专属引用用当前实际观察值作原子比较删除。 | 核验每项已发生的效果，只处理剩余责任。Git 不可读只阻塞需要 Git 的收尾项，前提是仍有独立证据安全处理目录。路径被替换、登记不明或引用已被其他工作区使用时，只保留该对象并给出诊断。Accept 保留已成立的集成、提交和正式历史。 |
| Project 源目录换绑 | Host 用项目围栏保护观察和结算。Registry 对原绑定与 revision 重检后提交。新目录必须是同一 Project 的受管位置和既有 Git 仓库，当前还要先发现 Git 回执，再走 Git 初始化助手的既有仓库分支。旧目录当前无需打开。[换绑准入与提交](../../../apps/desktop/host/src/commands/project/project_semantics_registry/mod.rs#L228) · [新源核验](../../../apps/desktop/host/src/commands/project/project_semantics_registry/project_registration.rs#L288) | 原 Project 身份与管理数据保留，新绑定原子落地；旧观察失效。所选目录的身份、唯一性、现有仓库与真实写入围栏仍须核对。换绑不授予删除旧目录或任一用户文件的权限。 | 未提交时保留原绑定，响应不明时读回 Registry。提交后的 Git 对账、Workspace 恢复及 Project 打开各自结算；原旧路径不可用无需修复，重试不覆盖后来的绑定。 |
| Preview Stop / 删除前回收 | Host Preview 停止入口用原 Attempt 调用资源停止 owner。终态删除另由 Attempt owner 根据资源登记核验实际退出并结清私有目录和 Binding。缺 Bundle、仅有登记的世代恢复由已有 active changes 定义。[Preview Stop](../../../apps/desktop/host/src/commands/preview_lifecycle.rs#L417) · [资源关闭](../../../apps/desktop/host/src/control_plane/preview/stopping.rs#L279) | 普通 Stop 确认本次运行退出并结算，保留 Workspace、Capture 和既有可保留记录；删除前回收按已授权终态范围额外处理运行私有目录及绑定。 | 保留原代次与结构化诊断。Provider/Bundle 缺失时用 Host 登记收尾；仅有无法验证身份的进程或目录时保留现场，其他有身份的资源继续，后续进程不会被旧结果误关。 |

## 删除准入和完成

注册或分配时保存资源身份。删除只使用已授权的受管记录、作用域和当前可核验的资源事实。资源 owner 按现有生命周期撤权并使用 Host 或系统提供的回收能力。文件内容、Git 历史、配置、Bundle、Provider 和派生视图只服务于需要它们的业务操作。回收不要求重新把对象变成可打开、可运行或可验证业务内容的状态。

普通路径在一个请求里执行所有可回收步骤。业务记录已经退役且独立资源未结清时，使用既有回执保留实际剩余责任。进程仍能写入目标时保留它仍在使用的目录，路径或对象归属不明时保留该对象，文件系统拒绝或提交失败时保留原错误和已确认效果。重试按同一范围与代次继续。

POSIX unlink 将目录项解除和最后引用释放后的物理回收分开。这里沿用可独立观察的效果边界，Sdable 的写入排他和资源归属仍由各 owner 核验。[POSIX unlink](https://nvlpubs.nist.gov/nistpubs/Legacy/FIPS/fipspub151-2.pdf)

## Delete 与正式 Accept 的交接

Core 在同一 Project 写事务中登记新删除请求；若已有正式 Accept，同时在现有命令回执中记录删除请求键、原 Accept 命令和该版 Change。重试只读取原登记。旧数据中两份未决请求缺少交接回执时保留现场，由 Human 决定。这里的先后顺序取自事务提交。

Host 让原执行 owner 停止发起新步骤，并保留已发出效果的结算入口。Git 在提交目标写入给 executor 前可以确认写入尚未发出。发出后如回执未确定，owner 按原命名分支与确切提交回读；正式 Accept 的准备工作区按其原仓库和资源身份回收。原 Accept 已登记最终结算时，Guide 与 Done 使用同一原命令和时间收束，删除方读取 Done 并显示已保留交付。普通 Turn 写入隔离由其现有变更负责。

## 范围与已有规范

Project 换绑只涵盖恢复同一 Project 的源目录。移除 Sdable 管理、Bundle 卸载和备份恢复仍由各自操作授权。本提案不扩大那些操作的删除范围。

- `bound-change-delete-agent-close` 保留 Delete／Remove 的两秒 Agent 协作关闭边界和旧 Turn 撤权规则。超时后本地撤权可结束会话步骤，仍有可确认实际文件写入或其他进程占用时，相关目录按原资源 owner 的条件处理。
- `complete-attempt-runtime-lifecycle` 继续拥有 Attempt receipt、Preview 与 Agent 的权限边界和 Capture 保留规则。`guard-preview-bundle-uninstall` 继续拥有 Host 资源登记和缺包回收；既有 Preview 缺包、旧配置和可选驱动回收 Scenario 作为本提案的回归依据。普通 Preview Stop 不因本提案取得停止 Agent 的权限。
- `build-test-workbench` 的 Delete Progress 继续投影实际持久步骤。`create-draft-from-cancelled-plan` 的可复用方案范围继续适用。
- `present-git-material-changes` 的 Git 偏移结果继续适用于基于旧材料的读取、实施和业务写入；资源回收遇到该事实时按本提案继续。Git cleanup 收尾保留原子比较与归属验证。
- 借鉴 Kubernetes 将删除请求接纳和实际回收完成分开的做法。Sdable 用已有清理记录、运行登记和写入围栏承载，无需引入可插拔 finalizer 或第二个生命周期。[Kubernetes Finalizers](https://kubernetes.io/docs/concepts/overview/working-with-objects/finalizers/)
