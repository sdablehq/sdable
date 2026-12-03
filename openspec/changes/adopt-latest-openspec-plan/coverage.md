# Scenario coverage

## Proposed 映射

下表列出 Proposed Scenario 的验证入口。已执行的项目标有验证记录，其余仍为实施计划。

| Scenario | 验证责任与入口 | 状态 |
| --- | --- | --- |
| `change-definition` / 创建与读取 Change | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 为既有意图生成 OpenSpec | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 旧协议被拒绝 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 更换基准分支 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / Host 保存经过确认的 Definition | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / Draft 没有 Definition | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 可选 Definition 验证失败 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 可选产物与嵌套路径 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 嵌套能力在 Definition 和归档中保持完整身份 | Host Definition 材料与 managed OpenSpec 临时 Project 归档回读 | 见下方验证记录 |
| `change-definition` / 原生 delta 形成完整结果 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 无 Spec 变更与能力退役 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 新版成功与失败 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 同内容与进度更新 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 阅读期间 latest 更新 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 快照发布中断和重放 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 稳定版本被连续消费 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `change-definition` / 新材料被原生工具拒绝 | Core/Host 邻近版本与原生材料合约测试 | 待实现与执行 |
| `agent-conversation-presentation` / 新建与修订读取相同结构 | 共享方案浏览器测试 + MCP 确认合约 | 待实现与执行 |
| `agent-conversation-presentation` / 修订没有比较基础 | 共享方案浏览器测试 + MCP 确认合约 | 待实现与执行 |
| `agent-conversation-presentation` / 阅读刷新与旧操作 | 共享方案浏览器测试 + MCP 确认合约 | 待实现与执行 |
| `ready-acceptance` / 同名条目跨版本失效 | Core Evidence/Candidate 与 Host 接纳/恢复测试 | 待实现与执行 |
| `ready-acceptance` / 删除条目和空清单 | Core Evidence/Candidate 与 Host 接纳/恢复测试 | 待实现与执行 |
| `ready-acceptance` / 请求在执行期间过期 | Core Evidence/Candidate 与 Host 接纳/恢复测试 | 待实现与执行 |
| `ready-acceptance` / 已提交效果的响应丢失 | Core Evidence/Candidate 与 Host 接纳/恢复测试 | 待实现与执行 |
| `storage-compatibility` / 新建和历史项目切换 | 所属转换邻近单测 + 原生升级回读 | 待实现与执行 |
| `storage-compatibility` / 切换中断及未决效果 | 所属转换邻近单测 + 原生升级回读 | 待实现与执行 |
| `storage-compatibility` / 存量与新修订只保留最新正文 | 相邻转换与正常写入测试，查询历史事件及回执确认无旧正文副本 | 待实现与执行 |
| `storage-compatibility` / 最新材料原生重建失败 | 原生转换拒绝、事务回滚及原件回读 | 待实现与执行 |

## 原生集成矩阵

| 范围 | 必须观察的结果 |
| --- | --- |
| 可选 Design、嵌套 capability | 原生产物成功登记，canonical Official JSON projection 与 Tab 无固定四文档限制 |
| ADDED / MODIFIED / REMOVED / RENAMED / rename+modify | 与原生 OpenSpec 完整结果一致，删除后的空结果不虚构条目 |
| skip_specs / retire_capabilities / 原生 metadata | 原生合法结果被接纳，原生拒绝保留诊断，不静默丢弃影响结果的元数据 |
| 完整 capability 内未修改条目 | 同样进入本版本验收清单；无关 capability 不进入 |
| latest 替换、同名条目、纯标题新版 | 旧证据均不通过，新确认/证据/验收绑定本版 |
| 版本发布与确认/Ready/Accept 并发 | 由原子生效先后确定结果，过期请求返回最新读取提示 |
| Git/数据库失败与响应丢失 | 原请求核对与收束，不重复效果，不逐文件重演 |
| 稳定 Spec 重复消费 | 普通读取/任务/证据路径直接消费已登记结果，无新增全量校验或目录扫描 |
| 真实 Agent 与原生 App | 新建、修订、读取、过期纠正、证据和验收真实闭环；分别记录 fixture 与 live |

旧路径零残留审查限定于本次替换的生产者、MCP 协议和实际调用链，历史审计与显式来源转换不算正常业务入口。相关 active Change 与 Current 合并审查见 design.md 的替换表。

## 本次方案验证

2026-11-17：

- `OPENSPEC_TELEMETRY=0 node .runtime/openspec/package/bin/openspec.js validate adopt-latest-openspec-plan --strict --json --no-interactive`：通过，1 个 Change，0 个 issue。
- `node quality/run-test-plan.ts coverage`：退出码 0，成功生成现有 Catalog 映射报告；此命令不执行产品测试。
- 本 Change 的 25 个 Scenario 均在上表唯一映射，方案文件引用检查通过。

以上为 11 月 17 日的方案基线。

## 2026-11-24 嵌套能力身份

- Host 端到端用例 `nested_definition_round_trips_through_managed_archive` 在一次性 Git Project 中通过。Sdable 用现有 managed OpenSpec 2.1.1 的官方投影发现父项与两处同名子项，通过正式入口创建 Change 和治理绑定。Host 写入无效子项 delta 后 strict 明确拒绝，三个 Current 文件逐字节保持。修正后 strict 通过；固定投影拒绝外部改写，在缺件时恢复获批原文，保留旁随文件和无关链接。归档只修改目标子项，官方 JSON 回读得到新 Scenario；再次归档观察到同一份已归档 Change。[Host 用例](../../../apps/desktop/host/src/commands/change/definition/definition_projection_target/nested_archive_tests.rs)
- `codex_submits_nested_capability_in_definition_tool` 通过。真实 Codex ACP 在独立的合成 Git 项目中，使用生产工具 schema 提交一次 Definition，工具处理器收到完整 `navigation/items`；提问 0 次、创建 Change 0 次。工具处理器是测试替身，Host 归档另由上项运行证明。两项通过同一 Host 测试产物显式执行 `nested_ --ignored --test-threads=1`，2 passed。[ACP 用例](../../../quality/cases/rust/desktop/agent_runtime/spec_impact_live_tests.rs)
- 对本 active Change 的普通 OpenSpec 校验通过。2.1.1 的 strict 校验在未改基线 `9dc30be8c` 和本次版本均返回 1，均为相同三条既有 Requirement 超长告警，分别在 `agent-conversation-presentation`、`change-definition`、`ready-acceptance`。本轮临时 Project 的有效 delta 已单独通过 strict。
- 同一产物实际执行 Host 目标观察、固定投影、已确认材料恢复和已提交 Spec 读取回归，29/29 通过。Core 治理组默认执行的 5 项通过，另显式执行清理与 Turn 的两个 landing 校验，2/2 通过。会修改仓库治理配置的激活用例留在独立流程。
- 现有 `buildCoverageMatrix(testDefinitions)` 投影返回 3368 个 Current Scenario，其中 222 个属于 change-definition、7 个属于 behavior-catalog。新增 Scenario 属于 Proposed，由上面的运行记录对账。独立实现审查复核通过。完整 latest 方案、Human Accept 和原生界面仍按各自的验收计划推进。

## 2026-11-17 独立方案工作线记录

下列记录来自 8341ca429 的工作线。当时的原型和数据观察保留在原工作树，本次集成仅纳入其 Proposed 合约。

2026-11-17，实施未完成：

- Host 原生测试 `commands::definition_materials::tests::native_versions::native_spec_driven_full_result_matrix_and_git_publication --ignored --nocapture` 实际通过（1 passed，136.15 秒）。使用随附 OpenSpec 1.10.0、显式 Node、真实临时 Git 仓库。覆盖无 Design、嵌套路径、ADDED/MODIFIED/REMOVED/RENAMED、混合 rename+modify、skip_specs、retire_capabilities、同 capability 未修改条目保留、无关 capability 排除、固定快照后重复发布与原生拒绝。该结果不代表数据库迁移、UI 或真实 Agent 验收通过。
- 实际存量只读核对：116 份最新有效候选均有可读取的原 Git 基线。其中 115 份已有保存命令，真正 latest 已由 Change 接管，候选包属于待清除副本；唯一未保存的 notStarted 方案已通过原生完整结果重建。候选副本逐一重放有 1 份与旧基线冲突，但该方案已完成，具有归档后的验收 commit，不应再次以旧候选作为 latest 迁移。
- 143 份 Change 材料中，121 份 Done 的验收 commit 均可读取；22 份未完成（含 Cancelled）材料试重建中 20 份成功。另 2 份 Cancelled 在观察基线及冻结基线均出现 MODIFIED 目标 Requirement 不存在，取消时旧修订回执已清除。其最后正文的处置待用户决定；尚未修改真实数据库。
- Catalog Core 两次运行均未进入测试执行：第一次缺少预构建 Host 输入；补齐 Host 后，第二次在冻结源文件期间检测到施工变化而中止。不能计为测试通过。后续应在源文件稳定后重跑。
- 数据迁移、正常写入清除旧正文、浏览器、真实 Agent 及独立 CR 尚未完成。

## 移除专用正文写作提示

2026-11-17：按用户明确要求，删除中英文 Definition 写作 profile、manifest 注册、Core 加载/必填校验、读取方法及 Draft 输入注入分支；同时删除旧功能专属测试及断言。对应「原生 spec-driven 方案按完整结果接纳 / 可选产物与嵌套路径」Scenario。只做静态引用与差异审查，不运行测试、OpenSpec 校验、编译或打包；尚未观察新提示下的实际生成结果。

2026-11-24 集成核验：已移植写作 profile 清理并保留 init 的 Requirement 粒度指引。移植前的两项 Session 输入/加载基线均通过，移植后同两项及 Agent context 回归共 8 项通过。生产代码和 manifest 中旧 profile 注册、加载和注入引用均为零。Current coverage 投影含 3368 个 Scenario，含 change-definition 的 222 个。该 Change 普通校验通过；随附 OpenSpec 2.1.1 strict 返回四条 Requirement 超长警告，其中 storage-compatibility 一条来自移植的保留策略提案，其余三条见上方嵌套能力记录。其他工作线的 latest 运行时和数据库转换保留在原工作树。
