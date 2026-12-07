# Scenario coverage

本次验证以冻结的 [Change 草案](specs/change-lifecycle/orchestration/spec.md) 和 [设计](design.md) 为依据。

| Scenario | 验证入口与观察 |
| --- | --- |
| 从全项目选取准备好的 Draft | Core `concurrent_project_wakeups_reserve_only_one_available_slot` 和 `changed_change_marker_delegation_or_capacity_never_uses_the_old_observation` 验证单次准入与实际认领前的重验。Host `pause_after_worker_claim_prevents_new_durable_admission` 在工作已认领、持久操作尚未受理时暂停并检查认领结果。 |
| 显式托付或人工接管 | Core `adoption_tests` 验证暂停时可登记与占位、重复托付保留原记录、接管与已受理操作按原关系结算。Host `pause_and_automatic_claim_share_one_admission_boundary` 检查暂停后保留已受理者的工作占位。 |
| 先勾选准备好再补齐方案 | Core `prepared_marker_waits_for_a_current_definition_then_rejoins_without_rewriting` 验证缺少资格期间跳过，方案生效后复用原标记。 |
| 正式策略切换后恢复托管 | Core `unknown_keeps_capacity_restart_pauses_and_handover_cannot_revive_marker` 验证重读授权、任务和操作关联。Host `activation_defaults_paused_and_close_resets_the_switch` 、`a_replaced_activation_does_not_receive_late_callbacks` 和 `retired_human_play_guard_cannot_release_the_replacement_claim` 验证新槽位默认暂停及旧回调隔离。 |
| 故障与桌面投影 | Host `worker_failure_pauses_before_releasing_the_claim` 验证同一临界区保留原结构化错误并暂停。桌面浏览器测试通过顶层 `paused` 回读更新控件，并独立呈现故障信息。 |
| Project 库升级 | Core `project_storage::database::upgrade::tests` 覆盖已登记来源有无配置记录、格式拒绝、失败回滚和重开。Host 复用正常准备入口与升级执行器，验证备份、分步提交和提交后响应丢失。Core 持久化用例读取保存后的 `record_json`，核对 Play、容量、HumanStart 记录和重开时两个键均缺失。 |
| 项目移除收尾 | Host `completed_receipt_retry_only_runs_the_remaining_closeout` 在持久 `Completed` 后模拟释放失败，沿原请求恢复。关闭测试验证原 writer lease 的交接和失败后重取，原生探针读取实际移除回执和终态并申请退出。 |

## 验证记录

- OpenSpec 拟议差量严格校验通过。仓库 coverage 命令列出了 Current 的四个 Scenario。上表记录本 Change 的定向映射和实际观察。
- Core 托管及发布清单定向测试 43 项通过。Host 托管、库升级和移除定向测试 46 项通过。桌面类型检查通过，浏览器五个文件共 58 项通过。托管域生产路径中已核销旧仓储方法及配置字段读取。
- 原生 `--human-start-ready` 探针编译通过。沙箱内准备受控执行器时返回 `Operation not permitted`。在允许执行后，探针在首个受控 ACP Prompt 回读前复现超时，Prompt 日志为空。独立的 `--work-round-start` 探针在被阻塞任务的等待原因断言处返回 `workerUnavailable`，原断言为 `humanDecision`。根本原因尚未确认，保留原断言和失败结果。
- 原生应用中三种空闲状态的项目移除并退出、人工推进后立即 Play 的事件先到与晚到、真实 Agent 路径、暂停路径写句柄计数尚待验证。旧版升级验证由下述最新基线记录接续。未运行全量测试。


## 上一轮 Project 库基线

已按保存的 Human 决定同步到 `main` 的 `7736c2689`。上轮误把 Initiative 已改表的库当成当前 v1 来源。该基线已登记 Initiative 的 `1→2`，本 Change 只新增 `project.layout.2-to-3`。同一登记为 Host 和发布清单提供步骤；每步备份放在 Project 受管数据目录内，随原项目移除流程处理。冻结材料指定以施工时的库定义和已确认来源选择相邻步骤。

已由该提交的实际建库入口和托管 Play 命令生成隔离 v2 样本。源库 `user_version=2`，包含授权 `previous-play`、revision `1` 和旧暂停字段。该样本来自真实生产者，数据为隔离测试创建。

- 最新基线的建库对比为 `2 -> 3`，SQL 对象差异为 0。隔离 v2 副本从 Host 正常打开入口升级，逐表读取结果。托管配置仅移除两个旧键，授权、revision 和其他表内容保留。源文件前后 SHA-256 一致，第二次打开通过。
- 最终定向检查通过 Core 54 项、Host 托管及升级和移除 47 项、v2 副本回读 1 项、桌面浏览器 58 项。关闭与准备专项首次并行检查 21 项通过、1 项在建测数据时返回 Git receipt discovery 错误。原用例独立复跑通过，整个专项串行复跑 22 项通过。桌面类型检查、OpenSpec 严格校验、Scenario coverage 生成、发布清单校验及旧生产入口检索均通过。未运行全量测试。
- 最新的原生 `--human-start-ready` 探针仍超时。隔离库保留的 Turn 诊断为 `The current Agent connection has no verified native context channel; the input was kept for a supported connection`。探针使用自定义 ACP，Host 在 Prompt 前按现有规则拒绝。该规则的独立契约测试通过。`--first-work-round-start` 等待启动回调超时，保留原始结果。真实 Agent 路径、原生界面三种状态的项目移除并退出、事件早到和晚到的端到端验证，以及暂停路径写句柄计数仍待补充。上述原生路径未作为通过项。


## 当前验证与目标分支同步

本轮从工作区编译原生 Host 探针并执行正常命令。三份独立临时项目分别从未 Play、已 Pause 和正在 Play，均成功移除。持久回执为 `Completed`，项目终态可回读，`removing` 已清除，原 Git 保留，并取得退出许可。手动 Pause 的 revision 保持 1，写入观察计数为 0。

原生探针使用官方 Cursor ACP 完成真实 Turn。暂停期间显式启动的 HumanStart 只有原请求一条，结算为 succeeded，自动操作增量为 0。Provider 绑定从所属 Session 读取。证据覆盖原生命令、真实 Agent 和持久回读；原生探针使用无窗口应用入口。

验收期间目标分支推进到 `9075f423d`，该提交已登记 Initiative 视图来源的 `2→3`。本 Change 合并到该基线后登记 `project.layout.3-to-4`，继续共用 Host 执行计划与发布清单。上轮的 `2→3` 回读和本轮同步前的原生运行均保留为原验证记录。

### `9075f423d` 基线上的定向结果

- Core 托管、Project 库升级及发布清单 55 项通过。Host 托管、版本升级和移除 47 项通过。项目准备和关闭专项串行执行 25 项通过。桌面类型检查和五个浏览器测试文件的 58 项均通过。OpenSpec 严格校验、Scenario coverage 生成及旧生产入口检索完成。按保存的 Human 决定，本轮未运行全量测试。
- 该基线实际建库并经 Play 写入的 v3 副本通过 Host 的正常打开路径升级至 v4。经逐表比较，只移除了托管配置的 `paused` 与 `pauseReason`，授权和 revision 保持，第二次打开通过，原件前后 SHA-256 一致。由已构建 Host 导出的清单公布 v4、支持来源 `[1, 2, 3]` 及三个相邻步骤。
- 首次新建库对比复用了与旧生产者共用的 Cargo 缓存，读到 `3→3`。从当前工作区重新编译建库入口，并独立断言两个 `user_version` 后，对比结果为 `3→4`，SQL 对象差异为 0。
- 最新 Host 探针复验三种项目状态的移除并取得退出许可。正式 Cursor ACP 完成真实 Turn，所属 Session 已绑定 Provider，原 HumanStart 唯一且结算为 `succeeded`。项目保持暂停，自动操作增量为 0。
- 手动 Pause 记录了零次 Project 写入和不变的 revision。故障暂停与关闭回收由 Host 定向测试覆盖，尚无这两条路径的原生写句柄计数。原生探针未打开窗口；浏览器测试验证界面投影。已验证晚到回调隔离和实际接纳前重验，尚未在原生路径分别注入人工推进和紧随其后的 Play 的两种事件顺序。
