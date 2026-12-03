# Scenario coverage

| Scenario | 验证入口及证明范围 |
| --- | --- |
| 目标基线前进后需要修订 Definition | Host `draft_openspec_narrow_workround_requires_revision_and_passes_after_preserving_target_scenarios` 使用捆绑校验器复现 D-Y6YJA-6 中同一 Requirement 缺失的三个真实 Scenario，检查保留原诊断。Host `draft_openspec_blocked_receipt_settles_without_starting_or_fencing_a_new_request` 通过实际回执执行和回读验证终态、请求依据、无 Attempt/Session 及新启动不被历史阻塞。 |
| 修订后重新检查首次启动 | Host `governed_draft_projects_confirmed_documents_without_a_definition_action` 覆盖无物化 Action 的本地治理模型在执行工作区写入已确认文档。Core `stale_revision_is_rejected_without_freezing_or_creating_attempt` 覆盖并发 Draft 修改。原窄节点线回归在补齐三个 Scenario 后重新运行捆绑校验器；回执测试验证已结算结果不继续占用启动计划。真实 Human 确认与 Agent 派发由原路径承接，不以夹具代替。 |
| 可选 Definition 不适用 | 首次启动检查在缺少已登记 Definition fingerprint 时返回明确的不适用，继续复用无方案启动路径；不调用校验器。 |
| OpenSpec 检查无法取得结论 | 同一 Host 回归让校验器缺少 Node，验证检查失败及其原错误身份；保留已有的受管补偿和恢复。 |
| 托管启动需要修订时按原容量结算 | Core `draft_openspec_blocked_settlement_refills_only_if_blocked_capacity_allows` 用真实仓库结算，在有无阻塞名额两种情况下验证 Draft 与原观察保留，以及是否允许补位。前端 startupChecks.vitest.test.ts 验证正常回复与回执回读显示同一检查，且 OpenSpec 通过后发生的错误仍显示原有原因。 |

Ready / Accept 不在本次 delta 范围。已有 preparation_archives_original_side_before_merging_target_spec_scenario 已实际复跑：目标侧为同一 Requirement 新增 Scenario 时，隔离归档和合并保留双方材料。

实际结果：OpenSpec 严格校验、五个新增 Scenario 的覆盖关系核对、Host 两项、Core 一项、前端两项及桌面生产 TypeScript 检查通过。无适用 Definition 分支核对代码路径，未使用原 Change 派发真实 Agent。全仓类型检查另有基线中的 nativeTurnTime.vitest.test.ts 可选属性类型错误；额外执行的 Accept 工具诊断用例在测试环境未确认 Node，未到达诊断断言。两者均未修改。

事故回放：从本机 Project SQLite 只读取得已确认修订和原启动回执，将 revision 2 的 documents 与投影元数据放入本次批准的 Git 提交（7c5ca3b4）对应的隔离 Spec 材料。捆绑 CLI 的严格校验通过。此回放未启动原 Change。
