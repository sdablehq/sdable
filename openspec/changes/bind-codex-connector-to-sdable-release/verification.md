# Verification boundary

## 2026-10-08 两项 P2 修复与分支阻塞复查

基于已合入 `init@7a55dd823` 的 `472701e4`，本轮只修复独立 CR 确认的两项 P2，并重新执行相关验证与分支门禁。行为仍为 Proposed，不推广 Current，不改变原生验收、完整兼容或公开发布的证据边界。

| 问题归组与最早错误边界 | 统一修法与关联路径 | 根因验证 |
| --- | --- | --- |
| 共享 action hook 把目录检查与安装合并为忙碌；Settings/Guide/Notice 因此禁用生命周期按钮，`run()` 还会拦截手动检查期间的实际回调 | 在既有 hook 区分 checking/installing/refreshing，由同一 `lifecycleBusy` 投影生命周期准入；仅目录检查不拦截连接、认证，安装与运行时刷新继续互斥 | 4 个新增浏览器用例均执行自动检查与未完成的手动检查，点击并检查真实 onConnect/onRunLogin 回调；随后验证安装仍禁用冲突动作 |
| Connector 调度 owner 将 ExitCoordinator 的临时准入拒绝解释为结束循环；待决或失败跨过 tick 后取消退出，原循环已丢失 | 原生产循环只跳过被拒绝的 tick，准入恢复后继续同一循环；仍只有既有 startup 入口，不增加调度器或重放安装 | 邻近 Rust 测试运行实际生产循环与实际 ExitCoordinator，在可控时钟下覆盖正常分发、待决、失败、取消恢复和 update fence 解除 |

| 实际入口 | 结果与范围 |
| --- | --- |
| 显式 test config，`cargo test --locked -p sdable-desktop --lib commands::agent_connector_updates::tests` | 1 passed / 0 failed；覆盖同一循环跨越多次拒绝后恢复，不是原生退出弹窗证明 |
| 同一构建输入，`cargo test --locked -p sdable-desktop --lib agent_connectors` | 22 passed / 0 failed / 2 ignored；两项需本机 Registry 的 live 安装测试本轮未重跑 |
| Playwright `agent-connection-layers.spec.ts`、`agent-connection-notice.spec.ts` | 38/38 passed；包含新增 4 项；保存为 `.test-results/connector-p2-browser.json` |
| Playwright Settings closeout 原四项 Connector 用例 | 2 passed / 2 failed；zh/en 均在第 124 行期望重试安装 pending 时旧通知数为 0，实际为 1。未改动通知 owner、该测试或其断言；保存为 `.test-results/connector-p2-settings-closeout.json` |
| 单一 Catalog run `2026-10-08T07-37-33-807Z-91280eb6` | 8 Definitions 实际完成，7 passed、core failed；typecheck、source-size、release-framework、frontend-build、native-parity、setup-guide、openspec 均通过 |
| 上述 Catalog 的 Core 步骤 | 原始 nextest Summary：746 executed，724 passed / 22 failed / 2 skipped。失败身份集合与 `2026-10-07T11-16-19-544Z-c77dba99` 完全相同，没有新增或消失的失败；Core 失败后完整 Host 未执行 |
| 上述 Catalog 的 frontend-build | 构建及 chunk contract 通过；47 chunks，最大 `app-CdyphK2f.js` 216.53 kB；合入 Init 后旧 500 kB 门禁失败已不再出现 |
| OpenSpec strict 与 Scenario coverage | Connector、统一配置、受管进程三个 active Change 均 valid=true、issues=[]；Current coverage exit0；本 delta 36/36 个 Scenario 唯一映射，保留两个 MODIFIED Requirement 的 Current 8/8 个 Scenario |
| 原独立 CR 的只读复核 | 确认两项 P2 及关联路径已闭合，未发现新增需修复 finding；未代替本轮实际测试或原生验证 |

Catalog 使用本轮未提交实现的冻结材料，artifactDigest 为 `596e23824fbf4cf7a0f880a67495a6b4c94e2e8d2b186d4e105c614d6c3d86d4`；执行期间没有修改源码，之后仅补充本段、coverage 与任务记录。Definition 汇总的 core passed=725 包含此前运行时构建步骤的 1 个通过结果，不能当作 725 个 Rust 测试。

首次浏览器运行因默认缓存路径缺少 Chromium 而在 launch 阶段失败，38 项均未进入用例；保留 `.test-results/connector-p2-browser-environment-block.json`。确认本机已有匹配版本 Chromium 后，仅设置 `PLAYWRIGHT_BROWSERS_PATH` 指向该缓存重跑，没有下载安装或修改共享浏览器。

当前仍阻塞分支整体通过的是上述历史 Core 22 项与 Toast 2 项；完整 Host 仍无本轮执行结果。`catalog-publish` 仍因实际兼容验证 owner 未接通而明确拒绝，真实公开发布权限、完整 Agent 兼容与原生退出/定期发现验收仍未完成。本轮没有为这些缺口增加绕过入口，也不修改其断言或扩展修复范围。10 月 7 日真实 Agent 的历史结果保留，不作为本轮原生或完整链路已验证的结论。

## 2026-10-07 实施与实际验证

以下是后续获授权实施的实际证据；下方 Spec 整理和 2026-10-06 保留其历史边界。当前行为仍为 Proposed，没有 Current 推广、Human Accept、公开 npm 发布或账号/组织权限配置。

| 命令/入口 | 实际结果 |
| --- | --- |
| `cargo test -p sdable-desktop --lib agent_connectors --no-fail-fast`（显式 test config） | 22 passed / 0 failed / 2 ignored；reader、owner、安装失败/恢复、精确 entry 和历史字节；仅本任务修改文件 rustfmt（skip_children=true）后复验仍 22/22 passed，2 ignored |
| 两个 `candidate_install_and_reopen -- --ignored --nocapture`（显式 Node/npm、127.0.0.1:4873） | 2/2 passed；112 个已准备精确材料支持两 Agent 成功安装，无远端代理；独立 installed 与 client-installed 数据目录真 npm 安装/读回，累计 404 边界见下文 |
| Playwright layers + notice 两文件 | 34/34 passed；不是原生窗口证明 |
| Settings closeout 四个 Connector 针对用例 | 2 passed / 2 failed；复现下方历史“同页安装重试后的错误提示关闭”同项：zh/en 重试尚 pending 时期望历史全局 toast 自动消失。Host 目标和安装进度已转换，未修改通知 owner 或删除断言。首次未设浏览器缓存路径而失败 launch，不计执行通过 |
| 单一 Catalog `core --no-report` run `2026-10-07T11-16-19-544Z-c77dba99` | Core 724 passed / 22 failed / 2 skipped（746 executed）；Runner 在 Core 后停止，完整 Host 未执行 |
| 单一 Catalog 六 Definition run `2026-10-07T11-27-07-245Z-2414a74c` | typecheck、source-size、release-framework、native-parity、setup-guide passed；frontend 构建成功但 chunk gate failed：510.97 kB > 500 |
| exact base 3c7924b39 的 owned git archive 快照、offline frozen install、相同 frontend build/chunk gate | baseline 同样失败：510.40 kB > 500。只确定超限基线已存在，不扩大修复范围 |
| Catalog release-framework run `2026-10-07T11-33-47-989Z-368a77d2` | passed，现有 node-test step 实际包含 application-configuration.test.ts 与 connector-catalog.test.ts；无 Proposed→Current 假绑定 |
| 两个 active Change `validate --strict --no-interactive --json`；Current `coverage` | both valid=true / exit0；coverage exit0，历史维护项计数不作为本次新结果 |

完整 Host 的一次非 Catalog 命令在编译期间中断（exit130），没有测试结果，不作为验收证据；不增加绕过 Core 失败的 Runner 路径。初次 Catalog 缺 nextest 时未执行 Core；随后仅将已有 nextest 拷贝到 owned runtime 后经 Catalog 重跑。

格式后追加现有 Catalog `source-size` run `2026-10-07T11-42-33-587Z-8c3825aa` passed；两 Change strict 最终再次 valid=true / issues=[]。`git diff --check` 通过。零残留检索在 Host/UI/native helpers 对旧 probe/source read/write/packaged/cancel 运行名称没有命中；仅历史 fixture 名 `historical_support_and_source_snapshot_keep_original_values_and_bytes` 命中，其字节保留是明确契约。冻结 schema1 的 source 注释/历史字段和不再调用的错误身份声明不作新来源入口。

### 最终真实 Agent 与配置回执

父协调器通过既有 Catalog `codex-live` + `claude-live`（workers1），run `2026-10-07T11-46-13-732Z-afe1f710` outcome passed / 2 Definitions；artifactDigest `de2912e3a231cc4bf446f32a9aa3229355e47e4040a053214e8ccad31cdcfe6c`。Codex 实际1个live测试 passed（21.24s），首 Turn 严格一次 `sdable_live_echo` + finalAnswer；Claude 实际1个live测试 passed（5.16s），首 Turn。Definition caseCounts 含 build step，不是每Agent两个live。输入是前述 client-installed 精确entry与既有已登录CLI；未配置账号。权限矩阵、重连、原生窗口和真实兼容生产者尚未贯通，不能由首 Turn 推断 E.2 完成。

首次 run `2026-10-07T11-43-30-111Z-58e5c673` 因冻结复制期间 verification.md 改变而拒绝 `Source changed after freeze copy`，0/2、未执行任何live；完全冻结后重新执行上项，没有修改Runner。

最终补 `cargo test -p sdable-desktop --lib application_configuration::tests::embedded_contract_has_no_consumer_defaults_or_secret_echo -- --exact`（同显式test配置）实际1 passed / 0 failed；此前22项Connector过滤未包含它。

Registry server 核对 owned PID 后正常SIGINT关闭（exit0），累计未准备名称请求168，均404、不代理；没有逐请求路径证据，原因未知。112个精确材料覆盖两Agent成功安装路径，但不声称零缺失请求/完整本机环境验收已成立；材料与回执保留。

### 真实材料与发布边界

本机目录 @sdable/connector-catalog@0.1.0，SRI `sha512-ve+pBGtnjy084wJ7f77DYW0NNUx+KZa0kgF8xU+sioDgQMZ6HQKl79ItiQ6GKwHFMx6t7qZEFPe3P/yhU5l2Og==`，catalog JSON SHA256 `016a55dc7c82e56b2429507c1cd130f1468db548449cb1af5307b134306bdbf1`。引用真实 Codex 派生 1.12.0-sdable.1 / upstream1.12.0，Claude 上游原包0.79.0。支持证据保持 verifiedAgainst=null，不将 delivery 写成兼容。client-installed 的 support/运行候选记录实际客户端 CLI 输出（Codex0.162.0-alpha.2，Claude2.1.227），测试 Node basis 仅隔离安装输入，不能当原生 Node readiness 证明。

父协调器实际 release CLI catalog-prepare 两次通过：普通 test 与恶意 npm_config_registry/userconfig 输入隔离后，均 pack 引用精确制品、SRI/manifest readback；compatibility:not-run,published:false。最终 helper 邻近5/5与 tooling/build tsc exit0，publish 必需 awaited 真实兼容验证回调，现有 CLI 缺生产者时在任何 Registry mutation 前拒绝。B.4 未完成，不用测试回调当真实兼容证明。

父协调器 2026-10-07 08:52:59 UTC 对公共 connector-catalog 与 codex-acp npm HEAD 均404，只证明公开未认证读取不可获取；账号/组织/Trusted Publishing/stable 权限未知。production 真目录/包下载与公共发布未完成。Native CUA socket/目标缺失，原生窗口、启动/周期 UI、权限/重连矩阵未验证。真实 Agent 首 Turn/工具结果由独立 Catalog live 路径另记，不能推断完整 E.2。

### 本次 Core 保留失败

```text
change_history::producers::tests::existing_action_records_type_without_recreating_historical_start_or_actor
storage_compatibility::project_layout_v4::tests::four_to_five_preserves_proven_requester_and_ready_source_without_reassignment
storage_compatibility::project_layout_v5::tests::adjacent_conversion_preserves_history_and_reads_unknown_facts_after_restart
storage_compatibility::project_layout_v7::tests::baseline_preserves_business_rows_sequences_and_original_delete_result
storage_compatibility::project_layout_v7::tests::commit_interruption_rolls_back_tables_clear_and_version_then_retries
storage_compatibility::project_layout_v7::tests::fresh_database_has_current_relations_without_old_migration_or_history
storage_compatibility::project_layout_v7::tests::publication_retry_and_lost_completed_response_do_not_clear_new_history
storage_compatibility::project_layout_v7::tests::unknown_history_version_type_or_extra_fields_refuse_clear_and_keep_source
storage_compatibility::tests::abort_upgrade::abort_changed_executor_preserves_attempt_then_prepares_new_request_and_reopens
storage_compatibility::tests::branch_session_sources_upgrade_and_restore_as_one_project_collection
storage_compatibility::tests::completed_backup_restore_uses_receipt_and_snapshot_not_historical_executor_bytes
storage_compatibility::tests::existing_feature_collection_plans_only_session_upgrade
storage_compatibility::tests::historical_producers::historical_audit_variants_do_not_block_versioned_preparation_or_rewrite_rows
storage_compatibility::tests::historical_producers::old_audit_checksums_can_resume_pending_plans_with_the_same_step_contract
storage_compatibility::tests::historical_producers::old_producer_outputs_prepare_read_and_reopen_without_rewriting_history
storage_compatibility::tests::interrupted_between_collection_moves_is_fenced_and_resumes_original_plan
storage_compatibility::tests::missing_project_json_bootstrap_requires_a_known_raw_collection_source
storage_compatibility::tests::pending_receipt_restores_original_project_plan_before_any_store_open
storage_compatibility::tests::project_baseline_upgrades_then_reopens_without_repeating_migration
storage_compatibility::tests::project_preparation_reports_work_before_it_starts_and_can_stop_before_publication
storage_compatibility::tests::project_restore_republishes_old_backup_with_fresh_tokens_and_preserves_displaced_data
storage_compatibility::tests::publication_metadata::published_metadata_upgrade_resumes_and_restore_preserves_original_bytes
```

这些失败来自本次实际 Core 日志，不用旧历史回执替代；本任务不修复存储/历史问题。

## 历史：2026-10-07 统一 npm 目录与 Host 检查的 Spec 整理

本轮只修改 OpenSpec 材料，行为仍为 Proposed。范围包括统一数据目录、自动检查、按 Agent 条目复核、显式安装、npm 发布顺序及配置协同。运行实现、账号/CI 配置、远端发布、原生和真实 Agent 验证未执行。

本轮实际执行仓库已有 OpenSpec CLI：

```sh
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate bind-codex-connector-to-sdable-release --strict --no-interactive --json
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate unify-application-configuration --strict --no-interactive --json
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate reorganize-delivery-workspaces --strict --no-interactive --json
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate deliver-managed-components --strict --no-interactive --json
```

四项均 exit 0、valid=true。工程重组 Change 仅有已声明 `skip_specs` 的 INFO，其余 issues=[]。

一次性只读 Python 检查实际文件，解析 capability / Requirement / Scenario 三元组，并与 coverage 表、Current 和修改前 HEAD 比较：

| 检查 | 实际结果 |
| --- | --- |
| Connector delta 与 coverage | 2 个 capability、6 个 Requirement、34/34 个 Scenario 各有唯一映射 |
| 配置 delta 与 coverage | 6 个 capability、15 个 Requirement、38/38 个 Scenario 各有唯一映射 |
| 完整 MODIFIED Requirement | Connector 保留 Current 8/8 个场景；配置保留 7/7 个场景 |
| 旧 Proposed 替换 | 两份 Change 各替换两个来源场景，均在 coverage 说明；其他原场景名称保留 |
| active Requirement 归属 | 两份 Change 无同名 Requirement 冲突 |
| 内部链接 | 本轮 17 份文档的本地目标均存在 |
| whitespace | 首次发现 delta 末尾多余空行，修正后复验通过 |

通过现有 `loadCatalog`、`validateCatalog`、`inspectCurrentScenarios` 与 `projectScenarios` 只读检查，写入前后 Current 内容摘要与 Catalog revision 相同：Current 1559 个，全部 unchanged；Test Definition/Test Set 为 41/2，有测试绑定/可执行为 1526/1523，needsMaintenance 36。待维护分布为 application-settings 5、application-visual-system 16、behavior-catalog 7、principle-management 4、project-management 1、workspace-runtime 3。该计数不是本轮失败测试数量，未修复或修改这些无关项。

本轮没有运行新增流程的实现测试、完整 Core/Host、前端构建、原生 App、真实 Agent 或发布 CI；只改 Spec，无对应实现变更。没有新增 Current 测试绑定，没有把历史成功或当前文档校验记成 npm 可用、真实兼容或 Human Accept。提交范围限于本轮拥有的 17 份 OpenSpec 文档；其他工作区改动保留。

下方 2026-10-06 结果属于旧来源输入、记忆、packaged 与当时材料。原结果和失败保留，不作为新流程运行证据。

## 历史执行记录

本 Change 仍为 Proposed。日期：2026-10-06。以下区分实际 Host、浏览器、制品及真实 Agent 证据；未知兼容范围保持未知。总体 Catalog、正式 App、独立 CR 和原始失败见 [工程验证记录](../reorganize-delivery-workspaces/verification.md)。

| 范围 | 已执行证据与边界 |
| --- | --- |
| 每 Agent 来源 | Host 聚焦测试证明显式 HTTPS 成功后才原子记忆、空来源仅复用同 Agent 来源、失败保留、另一 Agent 隔离，packaged bootstrap 不覆盖 HTTPS |
| Candidate DTO 与 UI | Settings 的 HTTPS/空来源/packaged 参数、Codex/Claude 草稿隔离及 notice 候选投影 4/4 通过；First Setup Guide 缺失组件仍可配置来源、探测及确认候选 1/1 通过 |
| 精确证据与未知 | Host 测试覆盖候选制品、当前 Host/客户端身份与版本、能力及证据匹配；安装前/发布前复核；steering 仅消费真实已安装材料与当前协商。null 或不匹配不生成兼容事实 |
| 安装与恢复 | Connector owner 17 passed / 0 failed / 3 ignored，steering 4 passed / 1 ignored；错误 manifest、目录变化、忙碌发布与中断恢复保留旧材料。未知支持格式即使同时缺安装记录也保留当前和备份，不静默回退 |
| 精确 npm 制品 | 独立 Codex npm 材料可在工作树外安装并 initialize；派生版本实际临时 1.12.0-sdable.2 构建、上游类型检查及 4 项测试通过。Claude 0.79.0 真实 npm SRI/安装/支持事实发布/重开 1 项通过 |
| 来源替换残留 | 已删除 refresh_agent_catalog command/前端调用及 mutable Catalog 的启动授权；旧目录文件仅保留诊断，不作为当前候选或能力授权 |
| 真实兼容 | 原授权五项测试实际 4 passed / 1 failed：Codex Turn/一次工具调用、原生权限选项与恢复、Claude Turn、Claude 历史重开通过；Codex history 失败保留。最终 ACP 改动后只复验原先通过的 Codex/Claude Turn，各 1 passed |
| 审查及基础验证 | 最终 Catalog typecheck/OpenSpec/release-framework 通过；独立只读 CR 确认相关来源、安装与实际材料授权问题已关闭。没有由这些结果推导 Human Accept 或全部原生交互完成 |

主要日志：`.runtime/workspace-connectors-refined-tests.log`、`.runtime/workspace-connectors-steering-tests.log`、`.runtime/workspace-connectors-refined-npm-live.log`、`.runtime/workspace-managed-ui-final.log`、`.runtime/workspace-agent-live-results.json`、`.runtime/workspace-agent-final-acp-turn-results.json`。这些均为本地忽略的诊断材料。

## 保留失败与未验证边界

- 公共 npm 对 `@sdable/codex-acp@1.12.0-sdable.1` 返回 E404。尚未确认公开发布权限或执行发布；本地 tarball 安装不能代替公共来源可用。
- Codex history 已加载同一 Provider Session、重放两条消息且继续回复包含正确 token，但前置 CLI skills-context 警告导致精确断言失败，exit 101。未重试、改断言或调整无关 CLI 配置。
- 旧 Toast 成功重试清除与 Preview Dialog/Toast 计数断言仍与 HEAD 行为不一致，保留失败。新增来源和 Guide 路径单独验证。
- 完整 Host 套件被 Core 既有失败阻断；Human 明确要求保留 22 项 Core 失败，本轮不修复。聚焦 owner 测试不能替代该未执行范围。
- 同一制品跨多个实际 App 版本、客户端升级矩阵、所有原生 UI 忙碌/恢复分支、公开支持目录及远端安装尚未全部证明；不从版本号或空 verifiedAgainst 推断支持。

前期记录中的 release-please TypeScript 编译失败已在发布 owner 修复，最终 Catalog 类型检查通过；旧失败日志仍保留。Current 推广、公开 npm/CDN/GitHub 发布、合并与 Human Accept 未发生。

## 2026-11-12 首发候选准备

- 生产配置通过实际解析。Tilt 使用计划的 GitHub Pages 目录，Tilt 与 App 更新制品使用项目 GitHub Releases。此次 Tilt 目录返回 404，保留远端交付缺口。Preview 与 App 自动更新继续关闭。
- `catalog-prepare connectors/catalog/catalog.json --env production --output .runtime/release-catalog-first` 从公开 npm 验证两个精确原包，经生产 npm 安装器在临时目录安装并逐字节核对启动入口。实际 Host Turn 三项通过：Codex ACP 2.6.0 + CLI 0.166.0，Codex ACP 2.6.0 + App 后端 0.167.0-alpha.4.1，Claude ACP 0.79.0 + Claude Code 2.1.318。Codex 另外验证 Sdable MCP 工具恰好执行一次，Claude 验证实际回复及进程收束。原生安装界面与全能力矩阵仍按既有场景验收。
- 初次使用旧 Codex live 用例，MCP 执行断言通过，`FinalAnswer` 分段断言失败。保留旧用例与 `validation-initial.log`，上游验收用例复用同一次 MCP/Turn 检查，通过 ACP 助手文本验证回复。
- `@sdable/connector-catalog@0.1.0` 归档只含四个数据文件，默认标签为 `candidate`。实际 SHA-512 为 `sha512-2H/gPSaQ7ix5pOfof+TAd3f1dNsE6/FZw1xBTjZ7lHKPGZUzxnfNvQ03kWTHV48aY5kIhij8l6WK0Z2fuFXJ0Q==`，独立重打摘要一致。候选与实测回执保存在隔离工作树 `.runtime/release-catalog-first/`。未执行公开上传或标签推进，公开目录复查仍为 404。
- 获授权时，`catalog-publish INPUT.json --env production --archive REVIEWED.tgz` 复核同一归档并重新执行实际兼容验证，再沿用现有 candidate 上传、公开回读与 stable 推进。两个命令使用 `SDABLE_CODEX_EXECUTABLE`、`SDABLE_CODEX_APP_EXECUTABLE`、`SDABLE_CLAUDE_EXECUTABLE` 指定三个已认证的本机可执行文件。28 项定向 Vitest、TypeScript、OpenSpec strict、Current Scenario 映射及发布框架检查通过。
