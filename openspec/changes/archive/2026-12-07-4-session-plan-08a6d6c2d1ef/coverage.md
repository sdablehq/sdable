# Scenario coverage

| Scenario | Executable evidence |
| --- | --- |
| agent-collaboration/turn-surface · 独立与专项根节点 | Host `commands::project_plan_submission::tests::initiative_member_fields_are_paired_and_sdable_only` parses a review with both initiative fields omitted and accepts it as the independent registration path; the same test proves the Sdable schema publishes `initiativePlanId`/`dependsOn` and the official/external schemas do not. Core `initiative_plan::tests::linking_plans_and_a_change_appends_readable_candidate_versions` creates a draft version and reads its exact members back. |
| agent-collaboration/turn-surface · 依赖已提交成员 | Core `initiative_plan::admission::tests::member_submission_commits_the_plan_member_and_basis_together` 验证方案版本、成员、依赖和依据一起提交，失败可重试，后续追加成员后仍能重读原登记版本、前序的确切 Plan 版本和预演依据。Host 正常返回同一 Core 投影，重放也从原登记记录取材。`checks::tests::whole_graph_results_persist_and_reuse_matching_bases` 和 Host `commands::initiative_plan::tests::checks_bind_the_requested_version_and_report_merge_conflicts` 覆盖整图检查的版本绑定与冲突。 |
| agent-collaboration/turn-surface · 继续已有工作 | Host `agent_runtime::capabilities::session_features::tests::initiative_tools_follow_the_sdable_workflow` 覆盖专项工具发布范围。Agent 通过现有 `sdable_list_definition_plans` 读取来源会话的 `initiativeDrafts`。Core `initiative_plan::tests::session_materials_read_candidate_members_and_their_plan_reviews` 关闭并重新打开 Project 库，验证原会话取得同一候选版本及成员，其他会话不能通过该列表读取。`session::definition_plan::reader_entry::tests::initiative_anchors_are_read_only_from_the_submitting_session` 验证送审锚点按来源 Session 回读。 |
| user-interface/initiative-review · 展开成员并确认 | `apps/desktop/src/features/chat/initiativePlanView.browser.vitest.test.tsx` 点击专属入口和成员详情、切换历史版本并检查整组确认参数。旧单项入口覆盖草稿和已确认两种状态，均打开确切的专项方案版本。Core `initiative_plan::accepted::tests::plan_confirmation_can_navigate_to_its_pending_or_accepted_initiative` 验证已确认的成员映射能找回方案身份及版本。 |
| user-interface/initiative-review · 打开既有专项或独立 Plan | The same browser test renders a confirmed `专项` entry and reads its goal, member Change title/stage and Plan→Change mapping; `ProjectPlanAnchor` keeps the independent-Plan path when no initiative membership is present. Core `session_materials_read_candidate_members_and_their_plan_reviews` proves the reading projection is rebuilt from the project database, so a restart reads the same identities. |

## Executed checks

- OpenSpec strict: `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate 4-session-plan-08a6d6c2d1ef --strict` reported the Change is valid.
- Core targeted: `cargo test -p sdable-core --lib initiative_plan` executed 30 tests, all passed, including the new `session_materials_read_candidate_members_and_their_plan_reviews`; `cargo test -p sdable-core --lib definition_plan::reader_entry` executed 2 tests, all passed, including the new initiative anchor read test.
- Host targeted: `session_features::tests::initiative_tools_follow_the_sdable_workflow` passed; `project_plan_submission::tests::` executed 7 tests, all passed after the `dependsOn` field rename.
- Host compile: `node tooling/build/src/application-build-context.ts run cargo check -p sdable-desktop` passed.
- Frontend: `apps/desktop-browser` Vitest executed `src/features/chat/initiativePlanView.browser.vitest.test.tsx` with 3 passing tests.
- Scenario coverage projection: `node quality/run-test-plan.ts coverage` completed with exit 0. The matrix projects Current Spec Scenarios only; this Change's two capabilities remain proposed deltas, so the matrix does not list these rows.

## 本轮返工验证

- 同步 `main@7736c2689`。自动合并会把来源锚点表加入历史 1→2 布局，导致版本 2 在目标分支和合并树中的实际表集合不同。保留上游历史 SQL，新登记 `project.layout.2-to-3`，由原 Host 准备路径、备份和写租约执行。
- Current `persistence/versioned-stores` 的「单步失败停在最近完整版本」「提交完成但调用响应丢失」和「非当前格式库在打开前拒绝」由 `project_storage::database::upgrade` 定向测试覆盖。四个测试通过，涵盖登记来源串行升级、版本 2 事务回滚、关闭重开并续跑、业务数据回读和重复调用。
- 使用实际 Project 建库入口生成上游和候选数据库，确认 `2 → 3` 仅增加来源锚点表和索引。共享 Cargo 目录首次复用了上游探针并报告 `2 → 2`，重编译候选探针并核对版本及完整对象差量后才取得有效结果。
- 本轮 Core `initiative_plan` 30 项通过，`definition_plan::reader_entry` 2 项通过。Host 常规定向运行分别通过专项 12 项、Plan 提交 7 项和升级准备 1 项。桌面浏览器专项和普通 Plan 入口测试共 13 项通过，桌面应用 TypeScript 检查通过。
- 三个需要受管 OpenSpec 与显式 Node 的 Host 整图测试首次在默认沙箱中失败。同一测试产物解除沙箱限制后全部通过，覆盖确切版本冲突、独立叶子组合与前序替换后的后继重检。两次终端结果均保留。
- 使用 Workspace 受管入口通过本 Change 的 OpenSpec strict。以同一受管运行时执行 Scenario coverage，Current 投影完成。此 Change 的两个增量场景以上表对应。

## Known limits

- Real Agent verification of the five-member flow (declare, create A, create B depending on A, link an existing member, disconnect and resume, repair one conflict, submit the group), native App read-back and an actual Human group confirmation were not executed in this environment. The frozen Scenarios are covered by Core, Host and browser-level evidence instead.
- Whole-repository `tsc -b quality/tsconfig.json` still reports the pre-existing `tooling/build/src/git-runtime.vitest.test.ts(213,5)` error, which is outside this Change. No changed file reports a TypeScript error.
- 存储验证使用仓库已登记的历史格式和测试数据。早期开发分支若在版本 1 上自行加过锚点表，其布局仍属于未登记来源。未在用户实际 Project 库上运行该升级。
