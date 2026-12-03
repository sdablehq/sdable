# 实施与验证记录

本页保存初次实现 `ef9a30409` 的实际验证与已知限制，包括当时尚未合并的 layout 3→4。最新 init 整合已将该新增格式接续为 4→5；整合后的代码、测试和合并状态见 [integration.md](integration.md)，不得把下方旧基线结果作为最新验证。


状态：Proposed；2026-10-02。方案阶段已在 `61456e8a7` 收束，后续实施获用户授权。用户已选择先收束本轮结果通道、核查口径与展示，记录隔离阻塞，保留 Proposed，不推广 Current。本文区分源码、测试执行、浏览器 fixture、原生 App 与真实 Provider，不据工程提交推断 Ready、Human Accept 或发布。

## 已落实的边界

- 唯一正式生产者为 Host 绑定的 `sdable_submit_evidence_review`。Core 在现有 Change/Work 事务中保存完整结果及推导资格；普通聊天不参与接纳。
- Ready 编排先读持久结果。合法拒绝带具体逐需求理由；未提交、保存或运行故障沿原结构化错误进入失败回执。`ReportError` 只运输本轮报送错误，不是第二持久结果来源。
- worker/reviewer 共同引用证据规则；Preview 事实来自既有运行快照，不探测、不改变材料身份。逐服务状态与本轮事实一并保存。
- Project layout 3→4 在同一事务转换 Review 行、历史事件和历史导入事实，缺失事实保留 `null`。旧 App Data 仅在既有显式导入入口转换；正常读取不回退。
- 共享只读结果覆盖 worker、reviewer 与 Requirement 入口。页面读取失败不隐去由 Session 明确绑定的结果；恢复后无活动 Turn、无结论也无失败的 Review 显示“尚未形成结果”。

## 实际检查

以下命令均在隔离工作树执行；Catalog 冻结源码、运行依赖及 Run 证据，未修改正在使用的 App Data 或主 checkout 的应用包。

| 检查 | 实际命令或入口 | 结果与证据 |
| --- | --- | --- |
| Host 本次复核边界 | `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features commands::evidence_review:: -- --nocapture` | 20 passed，0 failed；包含真实 SQLite 保存失败贯通、重启幂等、无结果失败、持久结果优先、身份拒绝、Preview 和恢复投影 |
| Core Review 定向 | `cargo test --manifest-path crates/sdable-core/Cargo.toml evidence::review::` | 10 passed；随后纳入完整 Catalog |
| 已登记 App Data 导入 | `cargo test -p sdable-core project_import::tests --lib -- --nocapture` | 最终 8 passed、0 failed；包含混合非空历史来源、完整发布与业务回读，在冻结必填字段修正后重跑 |
| 本次 Project layout 3→4 | `cargo test -p sdable-core storage_compatibility::project_layout_v4::tests --lib -- --nocapture` | 最终 4 passed、0 failed；正常转换重开、事务失败恢复、未知字段/缺失/null/错误类型拒绝，以及历史导入载荷晚失败时整笔回滚和原件保留 |
| 完整 Core/Host/协议 | `node quality/run-test-plan.ts core --workers 2 --no-report` | Run `2026-10-02T13-30-07-828Z-9694d65b`：Core 675 passed、2 skipped；Host 697 passed、5 failed、46 skipped。Runner 在 Host 失败后停止本 Definition 后续步骤，整个 Catalog 未通过；三项相关升级适配随后定向通过，另两项保留，见 B3 |
| 浏览器 Catalog | `node quality/run-test-plan.ts change-history-browser --workers 2 --no-report` | Run `2026-10-02T13-25-52-887Z-9f24fb18`：74 passed、7 failed；本次两个新增文件的 9 项全部通过，失败集中于既有 `readable-evidence-review.spec.ts`，相关性判断见 B2 |
| 前端构建 | `node quality/run-test-plan.ts frontend-build --workers 2 --no-report` | 最终 Run `2026-10-02T15-00-49-418Z-7713ef97` passed，1/1 Definition、3 个内部检查通过；包含未完成状态投影、逐服务可用性及新增读取接线 |
| 类型 | `node quality/typecheck.ts` | 中间版本 4 projects / 671 sources 通过；最终产品版本已随上述 Catalog 构建再次通过 |
| Host 相邻升级与恢复 | `cargo test -p sdable-desktop storage_upgrade::tests --lib -- --nocapture` | 13 passed、0 failed；真实 1→2→3→4 链、失败停 v2 后恢复、原主/次错误与回执保留，未登记 4→5 在写入前拒绝 |
| 受影响工具与调用契约 | `node --test` MCP schema/annotations/bridge、SDable tool presentation、native command signature 五个文件 | 22 passed、0 failed；实际 stdio MCP 与原签名/展示边界 |
| Preview fixture 合约 | `node --test quality/cases/contracts/preview-fixtures.test.ts` | 10 passed、0 failed；仅补新增 Review 读取在旧无 Review 场景中的明确空页及缺失详情错误 |
| 原生验收前置编译 | 当前 owner fixture producer 构建、`cargo check -p sdable-desktop --offline` 与新增 TS 定向严格检查 | 均通过；仅编译与类型证据，没有据此声明原生交互或真实 Provider 已通过 |
| 原生脚本最终类型 | `node node_modules/typescript/bin/tsc --ignoreConfig --noEmit --strict --target ES2023 --module NodeNext --moduleResolution NodeNext --allowImportingTsExtensions --skipLibCheck --types node`，指定两个新增驱动及 fixture TS 文件 | exit 0；包含完整投影检查、面板输入保护和去除准备阶段重载；实际交互仍未执行到 |
| 原生验收进程复用 | `cargo test -p sdable-desktop --lib --no-default-features control_plane::process::tests::registered_ -- --nocapture` | 2 passed；注册先行、注册失败不派发、父进程 EOF 不启动。仅将既有入口用于调试构建，没有新建启动或回收权威 |
| 原生 IPC AST 一致性 | `node quality/checks/check-native-command-parity.ts` | exit 0；168 commands / 172 typed calls，必填与可选参数、注册和调用一致 |
| 工具类型生成一致性 | `node scripts/generate-tool-types.ts --check` | exit 0；包含新增工具枚举和前端名称 |
| 源文件职责门禁 | `node quality/checks/check-source-size.ts`，另核对本次源码物理行数 | exit 0；本次修改文件均低于 900 行触发线，未放宽规则或新增例外 |

完整 Run 明细位于 `.test-results/runs/<Run ID>/summary.json` 及同目录原始日志。`--no-report` 只关闭报告生成，不关闭检查。完整 Core/Host 和生产构建均经既有 Catalog 执行，未增加旁路调度。

### 保留的失败与修正记录

- 首次 `core` Run `2026-10-02T13-10-41-052Z-96ca48ca` 因 runner 缺少锁定版本 cargo-nextest 在准备阶段失败，0 项执行。已复用本机相同版本 0.9.146 二进制并通过既有 `quality/tools/setup.ts` 校验，未修改版本配置。
- 同时启动三个 Catalog Run 时，共享 Service operation 锁造成 `core` Run `2026-10-02T13-25-54-911Z-1ff4aa2a` 和 `frontend-build` Run `2026-10-02T13-25-53-986Z-a35ecdbc` 准入超时，0 项执行。改为在前一 Run 结束后串行调用；没有删除锁、放宽门禁或隐藏失败。
- 定向验证曾发现实现接线与新测试 fixture 的编译错误，修正实际 API、枚举和可见性后，Host 20 项实际执行通过；编译发现不计为测试通过。
- 存储全组中旧 abort 测试只核对回执条数，新增实际相邻步骤后不再充分。现改为保留旧 Aborted 回执完全相等，并核验真实来源→目标连续步骤及无重复；定向回归通过。未跳过转换或刷新历史摘要。
- 最终只读审查发现冻结来源的 `Requirement.kind`、`Observation.source`、`contentSummary` 误设为可选，可能由当前 DTO 补默认事实。已在来源识别处按真实 producer 改为必填字符串；缺失、null、错误类型以及 SQLite 后置载荷失败的原子回滚均已实际通过。未放宽来源或登记新的兼容承诺。

## B1：材料只读隔离尚未成立

现象与触发：Reviewer 沿既有 Codex ACP 路径执行，Host 拒绝残余许可请求，但 Connector 已通过 `workspaceWrite` 原生 sandbox 允许一部分文件写入，未必向 Host 发出请求。

最早可控责任边界是 Provider 执行隔离，不在结果 Schema、Review 持久化或 UI。证据链：

1. `src-tauri/src/agent_runtime/providers/codex.rs` 的 `RequestApproval` 映射 `agent`，`commands/agent_turn_execution.rs` 传递工作区与 Git 可写根。
2. 实际安装的 `@agentclientprotocol/codex-acp` 1.12.0 `dist/index.js`：27706–27736 的 `read-only`/`agent` 模式均使用 `workspaceWrite`；28845–28862 在每轮发送模式的 `sandboxPolicy`；29144–29151 合并额外可写目录。
3. 同一 Connector 22098–22105 启动 `codex app-server`；28596–28616 与 33203–33221 的 Session 参数/配置项未提供等价只读 sandbox 透传，配置会被每轮模式策略覆盖。
4. 官方说明可比较 [ACP Session Configuration](https://agentclientprotocol.com/protocol/v1/session-config-options)、[Codex App Server](https://learn.chatgpt.com/docs/app-server)、[Codex 0.154.0 Turn 参数处理](https://github.com/openai/codex/blob/rust-v0.154.0/codex-rs/app-server/src/request_processors/turn_processor.rs) 与 [执行规则](https://learn.chatgpt.com/docs/agent-configuration/rules)。协议能力不能代替该 Connector 已接通或实测。

这是源码与协议核查，没有执行真实写入挑战，不宣称材料已被修改。它足以说明“残余许可全拒绝”无法证明材料只读；本次 Host 工具只注入结果工具、拒绝其他动态工具，也不能补足此能力。

按根 AGENTS.md 的“实质阻塞交由用户决策”，用户已选择先收束本轮结果通道、口径与展示，明确记录隔离阻塞，保留 Proposed，不推广 Current。Provider 执行隔离未纳入本轮修复，真实 Reviewer 验收保留未完成。未添加提示词兜底、权限标题猜测、临时 cwd 隔离、外部 Connector 补丁或新的 Provider 控制面。

## B2：既有浏览器 fixture 失败，保留原断言

7 个失败均在未修改的 `quality/cases/preview/readable-evidence-review.spec.ts`。6 个 trace 的首个明确错误是 `Cannot read properties of undefined (reading 'execution')`：旧 `get_preview_runtime_status` 没有在 `src/fixtures/evidence-long.json` 登记，`src/lib/scenarioPreview.ts` 返回 `undefined`，`src/lib/applicationErrorResults.ts:104` 的既有分支取 `.execution` 抛错，通知遮挡随后操作。执行态 trace `0-trace.trace:67` 给出 `observeCommand` 堆栈；同 Run 的 attentionIdle、attentionStopped、attentionExecuting、ready、Running-target 分别在 63、67、62、65、62 行有相同消息。

Board-retry 的 `error-context.md:19–23` 记录四个 dialog，其中有 ResizeObserver 通知；trace 第 57 行另有 `n is not iterable`。Running-target trace 第 70 行另有 `unregisterListener` 错误。后二者只记录现象，没有扩展调查。所有证据位于上述浏览器 Run 的 `playwright-artifacts/`。未发现本次结果读取导致这些通知的证据；未修旧 command、通知系统或原失败断言。

本次新增 `list_evidence_reviews` 在旧场景中已明确返回无记录页，未注册 `get_evidence_review` 明确拒绝，未合成历史 Review。此补接线不被当作上述 7 项失败的修复，也未把全组写成通过。

## B3：完整 Host 套件的相关适配与既有失败

新增 Project layout 3→4 后，`src-tauri/src/storage_upgrade/tests.rs` 的三个既有用例仍以 v3 为终点，或把已成立的 3→4 当作未登记步骤。已统一改为断言实际 `project-unified-v1-to-agent-history-v2`、`project-unified-v2-to-runtime-diagnostics-v3`、`project-unified-v3-to-review-context-v4` 的连续链；保留丢失响应、中间失败、错误身份、原 1→2 回执和重新打开不重复转换，下一未登记步骤为 4→5。相关组 13 项定向执行通过，没有削弱为只看最终版本或修改产品门禁。

其余两项未触及，保留原失败：

- `agent_runtime::context_mcp_tests::service_schema_catalog_round_trips_through_production_mcp_transport` 在 `quality/cases/rust/desktop/agent_runtime/context_mcp_tests.rs:175` 对缺失的 `templates` 数组解包。测试自建服务 Schema 工具与 Bundle producer；本次未修改该生产链，未扩大根因调查。
- `storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal` 在 `src-tauri/src/storage_maintenance/tests.rs:59` 要求至少两个 `sources`。该失败已有 [存储整合记录](../consolidate-storage-and-unify-upgrades/closeout-verification.md)，本轮仅补充复现证据，不重复修复或沿用旧任务的合并授权。

完整套件仍失败，不能从相关定向用例通过推断全组通过。后续工程提交若只收束已通过相关验证的实现，也不代表这些失败已豁免或发布门禁通过。

## B4：原生三入口验收停在准备链

本轮实际构建并启动了独立 `reviewcontrol` 与 `reviewtest` App，未使用日常 App 的身份或 App Data。控制 Host 实际读取的 Accessibility、Screen Recording 均为 `true`；Cua 与 Node 使用既有注册先行的进程 owner。三次尝试均未执行到 Review fixture 的三入口 UI 观察，不能记为原生通过：

1. 第一次在 Cua 启动前发现控制 App 的临时源码缺少完整 Preview Bundle。补齐隔离测试所需的已安装完整包，未修改产品 Runtime。
2. 第二次测试 App 构建成功，但部分 Bundle 缺少 `process-path` 适配器，尚未启动到 Project 注册。新驱动改为使用完整已安装包，未修补共享打包 helper。
3. 第三次通过原生启动、App 身份、准备状态及启动诊断读取，随后 `register_project` 在 30 秒超时。停止 App 后以只读 SQL 确认该临时 Project 已在实际 `app.projects` 中保存；运行日志出现重载后的 Tauri callback 丢失。请求未返回的根本原因尚未完整确认，证据不足以把它认定为注册业务失败。驱动已去掉准备过程中的页面重载，语言设置由原有 fixture 重启生效；未再次执行原生验收，不声明超时已消除。

证据保留于 `.test-results/evidence-review-native-controller/` 中的控制结果、进程回收回执，以及对应临时执行目录的 `failure.json` 和 `runtime.log`。三次控制 Host、Cua、Node 和测试 App 均已退出；日常 App 保持原进程。测试未创建 Review fixture、未派发 Provider Turn，也未产生 Ready 或 Human Accept。

验收脚本审查另修正了两处自身边界：完整 Change 投影必须包含匹配的 Change 与 Bound Attempt；附件操作通过原生按键打开，并在每次路径或 Return 输入前核对文件面板，无法确认即停止，避免误发已有草稿。这些修改只完成静态与类型验证，附件、焦点及三入口的实际原生行为仍未证明。

## 仍未证明的范围

- 真实 Provider 的 worker→Ready→Reviewer 工具→持久结果→worker 拒绝意见回读和补证后新请求；有/无 Preview 的实际建议质量及不扩大承诺；不支持工具通道的真实协商失败。
- 原生 App 的三入口、Modal、键盘、草稿附件与返回现场。浏览器 fixture 9 项通过仅证明前端实现层；原生执行停在准备链，具体已执行事实与未验证边界见 B4。
- 本次迁移使用与 `61456e8a7` 实际生产者一致的冻结来源格式，标识和文案为合成 fixture；不冒称个人生产数据升级、已安装 App 升级或真实 Agent 数据回读。

## Spec 与收口

实施后 OpenSpec 严格校验 `valid=true, issues=[]`；重新核对 5 个 capability、41 个 Proposed Scenario 与 41 行覆盖映射完全一致，17 个 Current 存续 Scenario 全部保留，52 个本地链接有效，无个人绝对路径和行尾空白。`node quality/run-test-plan.ts coverage` exit 0，输出 1548 条 Current Scenario（含两个表头行共 1550 行）；该命令只读取 Current，不能证明 Proposed 已通过。逐项实施与证据映射见 coverage.md（内部记录未随公开源码发布）。

本次只修改对应 active delta，未推广 Current。独立 Session 折叠工作不在此提交。工程 commit 仅收束已授权文件，剩余任务与阻塞保留在 [tasks.md](tasks.md)。
