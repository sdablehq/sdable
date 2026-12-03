# 验证记录

最新方案状态见末尾“2026-10-25 生命周期协调接口方案”；此前实现结果保留在各日期记录，不将旧版本通过或失败覆盖为本轮状态。

## 本次交付边界

2026-09-03：仅建立提案、设计、迁移清单、delta 与待实现覆盖计划。没有修改产品实现或 Current Spec，没有运行产品迁移测试，也没有进行原生 UI/真实 Agent 验收。

## 规格阶段验证

- 已运行 `node scripts/stage-openspec.mjs`：命中仓库固定 OpenSpec 1.10.0 staging cache。
- `node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate unify-managed-process-execution --strict --json --no-interactive`：退出码 0，1 项 Change 通过，issues 为空。
- delta 与 coverage-plan 的逐项映射：31 个 Scenario（进程 17、退出 14）与计划一一对应，无缺失、多余或重复；文档内本地链接有效。
- `node quality/run-test-plan.mjs coverage`：退出码 0；`validateCatalog` 确认既有 145 个 Current Scenario 与 38 个 Test Definition 的双向覆盖及 basis 有效。此结果不证明新增 delta 已实现。
- `git diff --check`：通过；提交前另审查仅含本 Change 的 staged diff，并运行 `git diff --cached --check`。

## 尚未成立的证据

执行器、应用退出协调、确认弹窗、进程树清理、响应性测量、压力/故障恢复、真实 Codex 路径均待实现与验收。coverage-plan 中的条目不能作为测试已通过的声明。

## 并发工作区

开始时已有 `docs/testing-roadmap.md` 与 `openspec/changes/establish-local-allure-reporting/design.md` 修改；验证期间又出现并发 `tests/contracts/chat-governance.test.ts` 修改。本次只拥有 `openspec/changes/unify-managed-process-execution/`，其他修改不暂存、不格式化、不回退。提交前重新检查工作区变化。

## 2026-09-24 退出进度投影

在既有 Host 退出协调器中增加清理阶段投影。无活动工作时，拦截原退出事件后立即保存并发送关闭进度请求；确认停止活动工作后进入同一进度弹窗。Host 在 ACP 直接连接关闭前发布断连阶段，前端重新挂载时从 `get_app_exit_request` 恢复当前阶段。失败恢复为可重试弹窗，成功仍由 Host 清理结果决定退出。

- `openspec validate unify-managed-process-execution --strict`：通过。
- Current Scenario coverage：通过；本次 E04/E20 仍为 active delta 的覆盖计划，不冒称 Current。
- `control_plane::exit` 11 项 Rust 测试、退出进度浏览器夹具 4 项、TypeScript `tsc --noEmit`、改动 Rust 文件的 `rustfmt --check`：通过。
- 浏览器夹具验证了 Host 请求阶段、通知更新、丢事件后读取、失败按钮与活动工作先确认；未验证重新打包的 macOS App、真实 ACP 断连耗时或原生 Cmd+Q/Dock 退出视觉。原生验收仍待进行。

## 2026-09-27 Project 准备失败后的静默退出

施工基线为 `ebf00eec9`，包含先前发布元数据修复 `6f4c2e0cf`。正在运行的 release App 仍是旧产物。只读采样显示主线程处理 AppKit/WebKit 事件，三个 Provider 直接子进程仍存活；原生 Cmd+Q 复现项目列表保持原样、没有退出提示。该现场证明静默症状，不把采样推断为所有时刻均不存在死锁。

代码确认两处因果：未激活 Project 与全局 ACP 数量被合并为无法核实工作；首次审查错误只发送失败事件而不保存退出请求，UI 因缺少请求无法显示。现在只按实际 Project 领域所有权保留拒绝；空闲 ACP 经原 owner 关闭。应用壳和 RegistryState 共享同一 ExitCoordinator，阶段、原因与请求在同一锁内更新，准备等待/超时、首次失败、取消、重试和最终单次放行使用同一状态。

| 检查 | 结果与边界 |
| --- | --- |
| 首次失败回归的修复前验证 | `first_review_failure_is_a_recoverable_exit_state` 实际失败：phase 为 None，预期 Failed。 |
| 最终 Host 全 lib | `cargo test -p sdable-desktop --lib --quiet`：516 passed、0 failed、35 ignored；ignored 不计通过。保留既有 update_candidates/update_gates dead_code 警告。 |
| 本地 ACP 子进程 | `no_active_turn_uses_automatic_exit_cleanup_for_owned_connection` 扩展到真实已登记但未准备 Project；空闲 child 不导致错误归因，领域启动槽仍拒绝，EOF 后 child 已回收。它是协议 fixture，不是真实 Provider 的全部工具子树证明。 |
| 浏览器受影响回归 | app-exit-progress、storage-preparation、app-update 共 15 passed；包含首次失败、丢通知后原因回读、准备和退出弹窗叠加、取消拒绝仍可见，以及原有准备/更新场景。 |
| TypeScript | `tsc -p tsconfig.app.json --noEmit --incremental false --pretty false` 通过。 |
| IPC 合约 | 最终 166 commands parity 与 2 项 native-command-signatures 测试通过。额外检查曾发现基线已有三个重复命令声明，已在既有模块内复用相同读取/安装入口，不改变参数、重试顺序或产品语义，不放宽检查。 |
| Spec 与职责门禁 | application-exit active delta、相邻存储 Change strict 和 Current coverage 通过；本次 delta 映射、内部链接、source-size、writer、product-copy、release-framework、rustfmt 和 diff 检查在提交前核对。 |

E21–E23 的 Host/浏览器层已验证，原生安装后的 Cmd+Q/应用菜单/Dock 完整矩阵、真实 Provider 清理与准备各持久断点仍待验收。本次没有替换正在运行的 App，没有修改正式 AppData/Project 数据，没有执行强制退出；源码提交不代表安装、发布或 Human Accept。


## 2026-09-30 正常关闭先行

基线 `25963c4e170c8160e058cfb7d22ddc1a19a3ec29`；施工在独立 `codex/orderly-app-exit` 工作树，未替换运行中的 App，也未修改正式 AppData/Project 数据。本轮只实现现有资源所有者的关闭责任，不声称全量 ProcessExecutor 迁移已完成。

当前已执行：

| 检查 | 结果与范围 |
| --- | --- |
| Node 真实进程/Provider 回归 | `node --test quality/cases/contracts/preview-startup.test.mjs runtime/service-bundle/process-group.test.mjs`：15 passed。验证登记先于执行、进程身份、旧显式 stop 调用、崩溃恢复、正常 TERM、拒停 pending、明确 force 回收与原 process record 的正常重试。使用已有 writer-lock 二进制作测试依赖。 |
| 退出浏览器夹具 | `node node_modules/@playwright/test/cli.js test quality/cases/preview/app-exit-progress.spec.ts`：13 passed。首轮直接进度、正常等待通知、快照恢复、重复事件、真实失败与明确 force 二次确认。 |
| 存储准备/更新浏览器关联回归 | storage-preparation 与 app-update：12 passed、1 failed。失败为 app-update 的“同一来源 occurrence 合并轮询与本地诊断”：复制结果的 additionalDiagnostics 缺少 Local update action detail。该夹具直接装载未改动的 AppUpdatePanel；errors.ts 与该测试均未改动。只记录，不修改无关错误合并实现。 |
| TypeScript | `node node_modules/typescript/bin/tsc -p tsconfig.app.json --noEmit --incremental false --pretty false`：通过；未写入正式构建产物。 |
| OpenSpec / Current coverage | Change strict 与 `node quality/run-test-plan.mjs coverage`：通过。31 个 application-exit delta Scenario 与当前 coverage-plan 精确映射；Current 与 basis 未推广。 |
| 源码大小 | `node quality/checks/check-source-size.mjs`：通过；待最终代码收束后复核。 |
| Release impact | `check` 与 `impact HEAD`：通过。App、preview-web、preview-tauri 三个单位的本地 release intent 与影响一致；未发布或提升版本。 |
| 文案 / 文档 | product-copy 通过；application-exit 的 31 个 Scenario 精确映射，Change 内部链接通过。 |
| Rust | 首轮默认 debug 编译因磁盘空间耗尽中断；清理本任务生成的 target 后，禁用 debug/incremental 的编译指出本轮接口与旧测试适配尚未收束。已修正并等待最终统一编译/执行；此处不把测试编译发现当作执行通过。 |

### 保留的既有门禁不一致

`node quality/checks/check-native-command-parity.mjs` 失败，唯一报告为错误归一化源码模式不匹配。命令注册、名称与参数没有报告不一致。未改动的 checker 要求 `new AppResponseError(current, { cause: reason })` 的旧固定源码形状；未改动的 errors.ts 已有条件 cause 与 localIncidentId 处理。`git diff --quiet HEAD -- src/lib/errors.ts quality/checks/check-native-command-parity.mjs` 确认二者不是本轮改动。

`node scripts/check-storage-writers.mjs` 也未通过：service_bundle.rs 的一个已登记写入表达式摘要与 inventory 不同。额外只读对比确认 HEAD 和本轮的两个实际写入表达式及其摘要完全相同；完整扫描没有第二项差异或新增未登记 writer。因此保留该既有登记不一致，不改 inventory 或源码来制造通过。

用户明确决定“保留问题，完成其余工作后等待处理”。因此本轮不修改此检查、不修改 errors.ts、不跳过门禁或创建 commit。上面的更新诊断夹具失败与 writer 登记不一致同样保留。必要验证与提交是否可继续，由后续明确决定；不把 baseline 失败改写为通过。

原生安装版 Cmd+Q/应用菜单/Dock、真实 Agent/Provider 工具子树与完整准备中断矩阵未执行；源码、Node/Rust fixture 和浏览器不能替代这些证据。新 shutdown 协议涉及 App 与 Web/Tauri Bundle，旧 Bundle 会明确拒绝不支持的 action，不静默回退到自动强杀的旧 stop。

## 2026-09-30 退出方案重审（仅 Spec）

用户要求先明确 Spec 方案，产品施工及子 Agent 已暂停。本次只更新本 Change 的 proposal、design、orderly-exit-plan、两份 delta、coverage、tasks 和验证记录；没有继续修改产品代码，没有恢复子 Agent，没有推广 Current。

方案补齐 owner 的统一关闭策略、独立通知顺序、调用方等待与资源监督分离，以及错误、deadline、reader、Turn/lease 和 Drop 的一致行为。此前“新 close 接口已接通”不能证明这些完整调用链已成立。

| 本次方案检查 | 实际结果 |
| --- | --- |
| OpenSpec strict | node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate unify-managed-process-execution --strict --no-interactive：退出码 0，Change valid。 |
| delta 与 coverage 映射 | Python 按标题精确比较：managed-process-execution 17 个、application-exit 42 个，逐项匹配，无缺失、多余或重复。新增 E32–E42 明确为待实现/验收。 |
| Current 继承 | application-exit 的 Current Requirement 经显式 rename 后全部保留，原 Scenario 标题全部保留；Current 文件未改。 |
| 内部链接 | 扫描本 Change 全部 Markdown 本地链接：通过。 |
| Current coverage | node quality/run-test-plan.mjs coverage：退出码 0；只证明现有 Catalog/Current 映射，不证明本次 delta 已实现。 |
| 文档差异与产品冻结 | git diff --check 通过；本轮前后非 OpenSpec 的 tracked diff 摘要相同，产品施工保持暂停。 |

### 暂停时的实现实况

补充前一节 Rust 的实际进展：紧凑配置的 --no-run 后来通过；已执行受影响批次为 114 passed、3 failed、9 ignored。三个失败分别涉及 ACP fixture 未响应 initialize、finite 子进程退出结果断言、退出协调与更新所有权互斥。已有修正草稿尚未重跑；之后同一根因的 helper 关闭策略适配又暂停在中途，当前不能宣称编译或测试通过。

先前 Node、浏览器及 Rust 局部结果仍只属于其当时版本，不覆盖本次新增的全部 E32–E42 调用链。原生安装版和真实 Agent 验收仍未执行。本次没有运行产品测试来代替方案审阅。

用户已要求保留附带问题、完成其余工作后等待处理。本次继续保留 IPC、writer 登记和更新诊断夹具问题，不修复、不跳过失败门禁，不创建 commit。后续先审阅方案，再决定恢复施工及阻塞处理。

## 2026-09-30 按方案实施后的工程验证

用户明确要求“按照方案实施”后，完成本轮退出代码及关联调用链收束。这里交付的是既有所有者的正常/强制关闭行为，不是整个 managed-process-execution 全量迁移；Current 未推广，未安装或发布产物。

- Host 先建立关闭策略，按同一 requestId 监督整轮；独立 Project、Preview、ACP、有限命令和探测先发起再汇总。正常重试和明确 force 的 IPC 等待丢弃不丢失 Host 轮次，迟到结果不能改写新请求。
- finite/probe 的 Child、reader 与登记由原进程边界持有；错误、deadline、lease/Drop 不把正常关闭变成隐式 KILL。协议辅助进程仍由原 owner 通知；释放时转交实际 Child，不只留下 PID。
- Preview Bundle 增加正常 shutdown，pending 保留原记录；Tilt、Browser、Native、ACP 对 busy 和拒停保留所有权。ACP 明确 force 的锁等待、进程树与回收共用有界期限。
- 首次退出直接显示关闭进度；剩余资源是 notices，真实失败保留 diagnostics。强制中断风险只在 Human 明确选择 force 后确认。未打开 Project 不再与无关全局探测组合成拒绝条件。
- 旧 force_quit_after_failed_exit IPC、旧退出 AwaitingConfirmation 与 verify_project_exit_ownership 可达入口已清除；安装更新自己的 awaitingConfirmation 保持原授权语义。

| 检查 | 最终结果与边界 |
| --- | --- |
| Rust 编译发现 | 紧凑配置 cargo test -p sdable-desktop --lib --no-run 通过；后续定向 cargo test 也重新编译通过。保留既有 3 项 dead_code 警告。 |
| Rust 综合受影响批次 | 两次综合执行均为 149 passed、1 failed、7 ignored；唯一失败是新增 ACP 测试错误地依赖聚合 Display/诊断投影中的字符串叶节点。测试随后改为核对真实 Error::source 链，保留全部存活、busy、force 回收断言。生产逻辑没有为此改动。 |
| ACP 定向复验 | cargo test -p sdable-desktop --lib busy_child_does_not_delay_exit_intent_or_other_connection_eof -- --test-threads=1：1 passed、0 failed。与上述未变化的 149 项合计覆盖 150 个不同定向用例；这是分批证据，不把之前失败的综合记录改写成整批通过。 |
| Node 实际子进程与 Bundle 入口 | 最终重跑 node --test quality/cases/contracts/preview-startup.test.mjs runtime/service-bundle/process-group.test.mjs：15 passed、0 failed。包括真实 staged Bundle shutdown 的 pending record 与正常重试。 |
| 退出 UI | app-exit-progress.spec.ts：18 passed。包括 requestId 隔离、迟到事件/快照/取消、普通关闭、pending 与真实失败、force 二次确认。TypeScript 校验通过。 |
| 相关准备/更新 UI | 保留已运行的 12 passed、1 failed；未改动的更新诊断合并夹具仍失败，不混写为退出 UI 通过。 |
| Spec 与覆盖 | OpenSpec strict、17 个 P / 42 个 E 精确映射、Current Requirement/Scenario 继承、内部链接与 Current coverage 通过；不代表全部 delta 原生验收完成。 |
| 职责与格式 | Source size、product-copy、52 个本轮 Rust 文件 rustfmt、git diff --check 通过。仅格式化本次修改文件。 |
| 交付影响 | release-framework check 与 impact HEAD 通过，app / preview-web / preview-tauri 的影响与本地 intent 一致。pipe writer 仅从 process.rs 迁到 process/output.rs，既有 owner、mode 与写入摘要不变。 |
| 保留的失败门禁 | IPC 检查仍只有既有错误归一化源码模式不匹配；writer 检查仍只有既有 service_bundle.rs 摘要不一致。未修改对应旧断言、摘要或无关实现。 |

综合 Rust 使用以下范围和 --test-threads=1：control_plane::process、agents::adapter_process::closing_tests、agents::tests::json_rpc_probe、agents::tests::pi_authentication_probe、agent_runtime::acp_process、agent_runtime::connection_shutdown、preview_provider::tests、preview_browser::tests、native_preview::、workspace_tilt::、commands::preview_lifecycle、service_bundle::、control_plane::preview、control_plane::exit、commands::app_exit、commands::app_update、startup::initialization_tests、startup_preparation::、commands::project_execution_stop、commands::agent_availability。编译使用 CARGO_INCREMENTAL=0、CARGO_PROFILE_DEV_DEBUG=0、CARGO_PROFILE_TEST_DEBUG=0。

本地保留的临时输出为 .test-results/orderly-exit-rust-final.txt、orderly-exit-rust-verified.txt（两次失败综合批次）及 orderly-exit-acp-diagnostic-recheck.txt（定向通过）；它们不是正式 Run Store 产物，历史失败未删除。早先 114/3/9 和 129/2/7 批次也仍按前文记录。

额外只读观察：现有 crates/sdable-core/src/error.rs 的 diagnostic_source 会跳过 ErrorInput 包装，字符串 Message 叶节点因没有 source 而不进入 diagnostic_data.sources。原始 Error::source 链仍保留该原因；本轮正常退出使用 typed pending，相关 legacy 拒绝用例可在原链证明。该全局诊断投影问题不扩展为本轮修复，记录交由后续决定。

7 个 ignored 用例要求隔离原生构建、桌面焦点/凭据、真实 Tilt worker 或已准备容器；它们没有被当作通过。新版原生 Cmd+Q/菜单/Dock、真实 Agent Turn/工具子树、准备与保存中断完整矩阵尚未执行。正式运行中的 App 与数据保持原状。

按用户“保留问题，完成其余工作后等待处理”的决定，当前保留独立工作树和未提交改动，停止在门禁处理及独立验收之前。没有绕过失败门禁创建 commit，没有推广 Current、声明 Human Accept 或发布。


### 2026-10-01 收敛结果衔接

用户随后授权统一错误原因接口和相关 IPC／测试语义收敛。此前保留的 IPC 源码样式误判、更新复制断言位置及 Service writer 登记问题均已处理，且发现并补齐退出命令改名后遗漏的错误 Catalog 登记。最新 Host 关联测试共 174 个不同用例跨批通过，25 个浏览器消费用例通过；原始失败历史仍保留。

该轮新增了一个真实阻塞：ErrorInput 调用方适配改变了 Session 16→17 执行器引用的源码摘要，最终 Core 全量为 665 通过、1 失败、2 忽略。迁移身份边界是否纳入当前任务仍等待用户决定，尚未 commit。准确命令、失败历史及限制统一见 [错误收敛验证](../preserve-error-occurrence-identity/verification.md#causal-interface-and-semantic-verification-convergence--2026-09-30)。此前安装 App、真实 Provider／Agent及 Human 接受限制不变。

## 2026-10-01 Cursor Provider 正常关闭修复

本轮只修复已确认的 Cursor 关闭根因：EOF 结束输入后，当前 Cursor 仍运行；其正常关闭通知与预期退出结果属于 Cursor Provider。复用 ProviderLocalHooks 和原 AcpProcessOwners，不按显示名选择策略，也不建立第二生命周期。SIGTERM 及对应的 143/信号结果仅在 Cursor Provider；共享 owner 在同一未回收 Child 锁内调用扩展，成功通知只记录一次，等待、退役、诊断和显式重试仍由原 owner 处理。

变更位于独立工作树，基线为 91e14a207。正式运行的 App、原现场连接及原工作区未被替换。Rust 使用 CARGO_TARGET_DIR=.test-results/cargo-target，与正式运行产物隔离；新单元与集成用例均由 cfg(test) 发现，真实 Provider 用例默认 ignored，必须显式选择执行。

| 实际执行 | 结果与证明边界 |
| --- | --- |
| cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib agent_runtime::providers::cursor::closing_tests -- --nocapture | 5 passed。覆盖真实协议子进程的正常通知/143、最后使用方退役、其他四种 Provider 隔离、拒停后继续等待，以及未请求的 143 和其他失败状态保留诊断并显式重试。 |
| 同一 cargo 命令过滤 agent_runtime::acp_process | 最终 11 passed。含原 owner/tree 的 EOF、busy、围栏、明确 force 和异常重试，以及新增通知失败契约：故障注入保留原生 io::Error 至 SessionController，Child 继续存活，恢复通知后由原 owner 回收。此前未加该契约时的 10 项亦通过。 |
| 同一 cargo 命令过滤 agent_runtime::connection_shutdown_tests | 7 passed。覆盖生产 SessionController/Host 的当前和退役连接、Session close、正常 pending、明确 force 与准入恢复。 |
| 同一 cargo 命令过滤 agent_runtime::cursor_tests | 2 passed。既有鉴权顺序、缺失鉴权方法拒绝及 Session 打开行为保持。 |
| 同一 cargo 命令过滤 agent_runtime::providers::cursor::live_tests::idle_cursor_connection_closes_through_its_provider，并加 --ignored --exact --nocapture | 1 passed。显式设置 SDABLE_CURSOR_ACP_EXECUTABLE 和 SDABLE_CURSOR_NODE_RUNTIME，真实 Cursor 2026.09.02-c22c1a3 经生产 Host initialize/authenticate 后约 27.892 ms 正常关闭；pending=[]、recovered=[]、owner 数量为 0。关闭自动更新/项目配置，没有创建 Provider Session 或发送 Prompt。 |
| OpenSpec | node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate unify-managed-process-execution --strict --no-interactive 通过。 |
| active delta coverage | application-exit 46 个、managed-process-execution 17 个 Scenario 与 coverage-plan 标题逐项相等，无缺失或重复；本次替换的 ACP Requirement 保留全部 Current Scenario 标题；42 个既有 active Scenario 正文均未改动。 |
| Current coverage | node quality/run-test-plan.ts coverage 退出码 0，报告位于本地 .test-results/cursor-close-coverage.txt。另用 Catalog 的 projectScenarios 审查 1548 个 Current Scenario，受影响 application-exit / agent-connection 的维护项为 0；全仓 36 项既有维护问题保留如下。 |
| 基础检查 | 本次 8 个 Rust 文件 rustfmt --check、source size、git diff --check 全部通过；release framework 与 impact HEAD 通过，影响与本地变更标记均仅 app。共享 owner/transport 中无 Cursor、SIGTERM 或 143 规则。 |

实际分批执行共 25 个不同的非 live 用例和 1 个真实 Cursor 用例通过；没有把测试发现或编译成功计作执行通过。构建保留既有 3 项 dead_code 警告（commits 的 update_candidates/update_gates，以及 i18n 的两个 CODE 常量）。

首次新夹具执行为 4 passed / 1 failed：跨 Provider 测试误用不接纳 Codex/Claude 的 direct_acp_launch_config；改为明确的夹具 AcpLaunchConfig 后，第二次为 3 passed / 2 failed，原因是构造替换时漏传拒停/失败环境参数。补回参数后完整 5 项通过；未弱化失败断言，也没有为夹具问题修改生产逻辑。

全仓 Current 维护问题按 capability 归集为 application-settings 5、application-visual-system 16、behavior-catalog 7、principle-management 4、project-management 1、workspace-runtime 3。对应 openspec/specs、Catalog 定义及 projection 源码与任务基线一致；本次无新增缺口。它们不阻塞本次受影响 Scenario 验证，不做扩展调查或修复，也不把报告生成成功写成全仓覆盖无缺口。

通知失败测试在 Provider hook 边界注入原生错误，不冒充实际 OS 权限拒绝；真实 Cursor 证据仅覆盖空闲连接。未构建/安装新 App，未验证新版 Cmd+Q/菜单/Dock、活动 Prompt/工具清理、任意逃逸后代或其他操作系统。Current 未推广；工程提交、测试和本地发布归属标记均不等于 Human Accept、原生验收或发布。

## 2026-10-25 生命周期协调接口方案

基线 `22e8b5bc1`，分支 init；开始时仅有与本任务无关的未跟踪 `.sdable/`，未纳入改动。范围为本 Change 的方案、delta、覆盖计划与任务/验证记录；没有修改运行时代码、Current、持久格式、构建产物或运行中的 App。

方案复用既有 ExitCoordinator、TaskSupervisor、ShutdownBatch、资源 owner 及探测中断结果；新增 E47–E49 为 Proposed 验证计划。原有 46 个退出和 17 个进程 Scenario 的身份保留。

| 检查 | 实际结果与边界 |
| --- | --- |
| `OPENSPEC_TELEMETRY=0 node apps/desktop/.runtime/openspec/package/bin/openspec.js validate unify-managed-process-execution --strict --no-interactive` | 退出码 0，Change valid。只证明规范结构有效。 |
| delta / coverage-plan 精确映射检查 | 使用只读脚本提取两个 delta 的 Scenario 标题，与覆盖表按名称和编号核对：49 个退出 + 17 个进程 = 66/66，各一次，无缺失、多余或重复；通过 Git HEAD 对比确认原 63 个 Scenario 身份保留。E47–E49 仍为待实现计划。 |
| `node quality/run-test-plan.ts coverage` | 退出码 0，Current 矩阵可生成，无 stderr；不证明所有 Current 已绑定或测试通过，不覆盖本次 Proposed 实现。 |
| 新增/变更本地链接与路径检查 | 18 处本地链接均解析到实际文件；新方案不含个人绝对路径。只核对本轮引入的引用，不重写历史文档。 |
| `git diff --check` 与范围审查 | 通过；只有本 Change 的方案文件变化，运行时代码与 Current 无修改。提交前继续核对 staged diff。 |

两项只读脚本首次因沙箱禁止 shell here-document 临时文件而未启动；改为无需临时文件的参数传入后实际执行并通过。这是检查启动限制，不是产品测试结果。

本轮没有运行 Host/Core/前端产品测试或原生、真实 Agent 验收。前次两项 ACP 基线失败、Clippy 和 Catalog 行数问题仍按[探测修复验证记录](../settle-agent-discovery-on-exit/verification.md)保留，不重复调查、不据方案校验声称这些门禁通过。方案通过不等于接口实现、Current 推广或 Human Accept。


## 2026-10-25 生命周期协调接口实施

用户已明确授权依据 owner-lifecycle-plan 实施、验证后提交，并允许不做端到端验证。本次工程证据、实际 Cargo 过滤范围、真实 OpenCode 只读关闭、保留的基线失败及原生 App/真实 Agent Turn 未验证边界统一记录在 [owner-lifecycle-verification.md](owner-lifecycle-verification.md)。此前的方案检查不替代该实施证据。独立 CR、主 Agent 验收与提交分别收束；不推广 Current，不推断 Human Accept，不替换运行中的 App。
