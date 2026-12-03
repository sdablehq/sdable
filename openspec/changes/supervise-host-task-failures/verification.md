# Verification

> 2026-10-26 部分推广：本轮执行防御删减已按用户授权进入 Current，范围与证据见收口记录。对应两项 Requirement 不再作为 active delta；本文此前的 Proposed／未推广描述属于当时记录，其余历史提案仍保持 Proposed。

日期：2026-10-08。状态：Proposed；当前施工基线为 `8efc5771c0ba356e5653717c04b244d6d4c70692`，分支 `codex/supervise-host-task-failures`。B 实现与独立 CR 修正已完成，按本轮授权以工程提交收束，并允许在本地 init 合入。7 Requirement / 19 Scenario 不等同于整体成立；未推广 Current、推断 Human Accept 或发布。

## 独立上下文审查与工程收束

用户于 2026-10-08 授权独立上下文 subagent CR，无本次改动自身问题后提交并合入；仅暂不把非 B 路径 fixture 失败及 Codex 未调用 leave 的验收前置失败作为本轮合入阻塞。两项原失败不改记 passed，不授权修复或继续调查。

三个全新 gpt-6.1-sol 审查上下文分别覆盖监督与资源、领域与生命周期、请求与诊断及门禁。初审核对 190 个候选文件 SHA，归集 5 个 B P2：成功 Turn 被独立队列失败覆盖、更新返回后维护未恢复、Ready 投影失败阻断后续启动、文本凭据脱敏遗漏、旧日志覆盖当前处理失败。统一修复清单、责任及关联路径见 design。复查补出的转义引号和诊断事件投递 panic 均收敛在同一诊断 owner；最终有界复查无新增 finding。

| 验证 | 原始证据 | 实际结果 |
| --- | --- | --- |
| 诊断缺陷复现 | `B-cr-diagnostics-repro.log` | 6 运行、4 通过、2 失败：纯字母凭据仍落盘，后续 handling 在读取时被旧记录覆盖。 |
| 诊断修复与队列复现 | `B-cr-diagnostics-and-queue-repro.log`；nextest `019905aa-af41-45e1-8fa9-e4d3009f5360` | 9 运行、8 通过、1 失败：诊断 8 项通过；队列准入 30508 实际覆盖成功 Turn。该红测在准入分支失败，未执行到 SQLite 写锁分支。 |
| 新回归初次编译 | `B-cr-corrections.log` | 未执行测试；新增测试漏导入 Duration 及引用 Core 私有字段，已改为既有公开诊断读取。 |
| 最终 owner 回归 | `B-cr-corrections-retry.log`；nextest `f3636e62-fb9c-4cf8-9776-28300f5339a5` | **44/44 passed**。实际 ExitCoordinator 拒绝、SQLite writer lock、Completed/Pending 回读、真实本地日志及 App 诊断读取；维护恢复、投影 Err/panic 与成功路径通过。1004 个未选用例不算执行。 |

`B-independent-cr-final.json` 固定修复后 194 个本次候选文件的 SHA。生产差量随后冻结到正式 Catalog 与隔离原生构建；这些独立层次的最终结果另列，不把上述 MockRuntime/SQLite/任务 owner 验证称为真实 Updater 或 Provider 验收。

### CR 最终静态与 Spec 检查

- `B-openspec-cr-final.json`：strict 1/1、0 issue。
- `B-proposed-coverage-cr-final.json`：7 Requirement、19 Scenario、19 行，缺失、多余、重复及失效链接为 0；`B-current-coverage-cr-final.md` 生成退出 0。
- `B-rustfmt-cr-scoped.log`：173 个本次 Rust 文件逐个显式检查，通过。首次命令自动遍历了未修改的子模块，报出非 B 格式差异，保留于 `B-rustfmt-cr-final.log`；未修改这些范围外文件，也未跳过任何本次 Rust 文件。
- 初次 Catalog 调用把 Definition ID core 误作测试集名称，在参数校验即拒绝，未运行测试；`B-cr-final-catalog.log` 保留。改用已有默认测试集和明确六个 Definition，正式运行 ID 为 `2026-10-08T14-40-03-034Z-f9210a99`；最终实际结果见下节。

### CR 修复后的最终原生材料

`B-native-cr-final.log` 实际退出 0，`B-native-cr-final-passed/host-task-failures-native.json` 为 passed。随机 identity 为 `com.sdable.desktop.hosttaskstest.16cb306996be4018989bb6770532fd58`；PID 34181 与重启 PID 38858 均 code=0、signal=null，使用同一隔离 AppData。真实 WebView 请求失败 40104 与后台 panic 90801 保留原 errorId；独立读取可用，同目录重启没有重复执行诊断任务。

实际二进制 SHA256 为 `68d65bb9ae8ca1343ddf031f630b1719cb4ff2da0e09a7abf23b30fa6b916d1d`，与本地记录的 buildIdentity 相同。`retained-build-identity.json` 保存 3796 个保留源文件的运行后清单，并逐项对比原生执行前独立审查记录中的 194 个候选文件：**194 项 SHA 全部一致**。这是明确文件范围的前后比对，不冒称整个构建材料在构建前已经全量取证；其后只修改内部验证文档。

该结果覆盖最终 CR 生产修复所在的真实 debug App；没有执行真实 Updater 安装、App 内 Agent/Provider、活动业务故障、错误详情 UI 点击或 App abort。此前所有通过与失败材料继续保留。

### CR 最终正式 Catalog

`2026-10-08T14-40-03-034Z-f9210a99` 已完成，原始日志为 `B-cr-final-catalog-retry.log`，artifactDigest 为 `9e8e80c66c7212bb20701e8bfbe74567e56c467a0e97703c2c6adaab4a602a63`。采用一个 startRun、六个明确 Definition、workers=2；没有跳过、放宽或改写失败用例。

| Definition | 最终实际结果 |
| --- | --- |
| source-size | 6 passed |
| typecheck | 10 passed |
| native-parity | 14 passed |
| core | **failed**；Core Rust 747 passed、2 skipped；Host 984 run、983 passed、1 failed、64 skipped。Catalog 的 1731 passed 含 runtime 步骤，不能当作 Rust 用例数。Host 失败后该 Definition 后续步骤未执行。 |
| host-task-boundaries | 11 passed：runtime、9 个真实 rustc/Clippy 正反例及生产 Clippy；未增加宽泛例外。 |
| frontend-build | 3 passed，含最终 chunk 门禁。 |

该 Catalog 的唯一失败仍是用户明确豁免的 `commands::change_execution::tests::compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence`；没有新的 B 失败。outcome 保持 failed、进程退出 1、limitations=[]，不将授权合入等同于套件全部通过。真实 Agent run6/run7 的前置失败单独保留，不重复调查。

194 项工程差量通过独立上下文 review、44 项 owner 回归和最终原生验证；源文件 SHA 与审查记录保持一致，其后仅更新本 Change 内部文档。提交审查确认无未合并项、范围外路径、Current 或额外 fixture 差量。B 两份备份及其他 10 份 stash 原样保留。此工程提交和本轮授权合入不代表 19 个 Proposed Scenario 整体成立、Current 推广、Human Accept 或发布。

## 当前范围与保存边界

唯一施工目录为用户指定的 4511 隔离工作树。交接的现有 B 修改保留，两个已解决冲突已在索引标记解决；没有再次 apply/drop stash。B 的 `0a67b171f41a328e290e0364666f34f6e603a541` 与 `546d7fdb298aadd4f44efe1c02d2e7a3b568643f` 及其他 stash 均保留。生产施工均在 4511；主工作树仅用于本轮授权合入，A 的 7138 工作树未编辑。

共享接口复用既有 `blocking::run`、ExitCoordinator、TaskOutcome、原 Action/Turn/Service/process owner 和错误封装。新增 init 的 AppUpdate、配置命令、Candidate gate、Startup Test、npm Registry 子进程和 staging lease 已接入同一监督边界。具体同因清单及责任分配见 [design.md](design.md)。

本次未修改 Current、持久业务 payload 或数据版本。独立源码 review、编译、邻近测试、实际子进程、Tauri MockRuntime、打包 App 和真实 Agent 各自承担有限证据，不相互替代。当前工程工具与 worktree 是外部施工边界，不是 SDable 已自托管或 Human 已确认的事实。

## 新 init 上的实际执行

Cargo 通过现有 `resolveApplicationBuildContext({ repositoryRoot, args: ["--env", "test"] })` 与 `buildContextEnvironment` 准备配置；CLI 为 `node tooling/build/src/application-build-context.ts --env test run ...`。测试 profile 使用 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`。完整 Core、Host 与前端使用原 Catalog；独立 live/native 保留自身准备。

| 检查 | 证据 | 实际结果与边界 |
| --- | --- | --- |
| Runtime | `B-init2-runtime.log` | 退出 0；使用新 init 的 npm Registry sidecar 构建生产者，未改 lockfile。 |
| Cargo check lib/tests | `B-init2-cargo-check.log`、`B-init2-cargo-check-retry.log` | 首次因 native release fixture 少传 ComponentDeliveryConfiguration 失败；修正 fixture 后退出 0。既有 warning 保留。 |
| 新 init owner 定向 | nextest `06174173-2bdf-4aff-bb7e-7a2eefdbc595`，`B-init2-owner-tests.log` | 36 运行、35 通过、1 个 Connector fixture 失败；AppUpdate 与真实 Node 子进程 staging lease 测试通过。 |
| owner fixture 纠正与补选 | nextest `6001bb79-e023-4aa6-9c20-753839c1b8b9`，`B-init2-owner-correction-tests.log` | 4/4；适配既有 npm Registry sidecar fixture，并执行先前未被 filter 选中的 3 个 Startup Test。不是单次 36/36。 |
| native 准入与更新自等待 | `B-native-admission-repro2.log`、`B-native-admission-corrected.log` | 实际 MockRuntime 初次 3 项中 2 失败；在原 ExitCoordinator 与任务生命周期修正后，native 9/9。保留拒绝新 producer、必要 continuation 仍被等待及更新协调不自等待的断言。 |
| 降级诊断来源身份 | `B-minimal-transport-repro2.log`、`B-minimal-transport-corrected.log`；nextest `92e51063-d356-48d3-b7c1-7cdd3ea6e442` | 实际 runtime_failure → Diagnostics 消费回归先失败，preview 被覆盖为 session；修正原 Core owner 后 11/11。包含正常 transport、历史未知数据、处理失败与不重访 Display。首次测试编译引用私有模块的失败也保留。 |
| 集成 Host 失败纠正 | `B-host-catalog-corrections.log` | 27/27；恢复裸 MCP handler 既有 30503 首次分类，保持已分类 command envelope；容量测试转到原 sweep owner，indicator 保留实际拒绝/回收/重连断言。完整 Catalog 的原 5 失败没有被改写为通过。 |
| OpenSpec strict | `B-openspec-final.json` | 最终复核 1/1、0 issue；仅证明结构。 |
| Proposed matrix | `B-proposed-coverage-final.json` | 最终复核 7 Requirement、19 Scenario、19 行，缺失/多余/重复/失效链接为 0。 |
| Current coverage | `B-current-coverage-final.md` | 最终复核退出 0；不证明 Proposed 场景实际执行。 |
| scoped rustfmt | `B-rustfmt-final-current.log` | 最终 169 个本次拥有的 Rust 文件检查通过；没有仓库级格式化。 |

### 正式 Catalog：2026-10-08T12-39-29-972Z-9e448cd4

同一 `startRun` 选择 source-size、typecheck、native-parity、core、host-task-boundaries、frontend-build；workers=2，材料已冻结，artifactDigest 为 `8aa6c220d8ed41d97cdc8791930818e7d182edee7e9abda521710e6201e7354a`。结果存于 `.test-results/runs/<runId>/`；没有并发另开 Catalog 绕过 writer lease。

| Definition | 结果 |
| --- | --- |
| source-size | 6 passed |
| typecheck | 10 passed |
| native-parity | 14 passed |
| core | 整体 failed；Core Rust 746 passed、2 skipped；Host 972 run、967 passed、5 failed、64 skipped。Catalog 1714 passed 包含 runtime 步骤，不能当作 Rust 通过数。Host 失败后 Core definition 后续步骤未执行。 |
| host-task-boundaries | 11 passed：runtime、9 个实际 rustc/Clippy 正反例、生产 Clippy；没有放宽例外。 |
| frontend-build | 3 passed，含最终 chunk 门禁。 |

交接中的 22 个 Core 失败本轮未重现，未修复无关 storage/history 模块。新 Host 的 5 个失败统一归组并保留：两个 MCP 来源分类回归、一个私有缓存测试责任适配、一个 indicator 文案约束适配，均在 B 范围修正并通过上述 27 项；剩余 `commands::change_execution::tests::compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence` 因 macOS 路径形式差异触发 ManagedPathOutsideRoot。该 fixture 和清理实现均非 B 差量，尚无干净基线复现；用户最新决定为本轮暂不修复、不将它作为合入阻塞；原失败保留，不改生产路径策略或断言。

冻结发生在最后的 Core 降级诊断、MCP 分类和验收 fixture 修正之前；这些后续结果属于单独材料。不得将该次 formal Catalog 宣称为最终源码全套通过。

### 独立 CR 之前的静态与边界复核

正式 Catalog `2026-10-08T13-34-19-033Z-4d054f49` 实际退出 0、outcome=passed、limitations=[]；artifactDigest 为 `0efa772b68811098b2e181dc6cdf9a2d7d5f1b4067a6499ad552798de48f9323`。最后的 Core 错误来源、MCP 分类、native admission 和验收 fixture 均在此次冻结材料内：source-size 6、typecheck 10、native-parity 14、host-task-boundaries 11 全部通过；后者包含 runtime、9 个真实编译正反例及生产 Clippy。该运行未选择完整 core 或 frontend，不将它记为完整 Host 通过；frontend 继续引用前次未受影响材料的实际结果。

该轮结束时仅更新验证记录；其后的独立 CR 修复及复验见上方，不沿用为最终源码全套证明。当时 Git diff --check 通过，HEAD 仍为 `8efc5771c`；190 个本次候选文件保留，无 unmerged。两份 B stash 及其他 stash 均未变，Current 与额外范围的 change_execution/tests.rs 均没有差量。

## 真实 Codex ACP/MCP

- run5 实际 1/1、47.20 秒通过；`B-host-failure-live-run5.log` 与 `B-host-failure-live-run5-evidence.json`。MCP success=0、普通 command failure=30501、已分类 command panic=90801 保持同 errorId/isError；只排除明确 ApprovalReview 后为 3 工具、2 失败。第二会话 handler 已进入，调用方离开后原 owner 结算同一 30501，未重放，最终 process owners=0。
- run6 在最新 MCP/诊断修正后实际失败，155.14 秒；`B-host-failure-live-run6.log`。前三次调用仍通过；第二 Turn 在 13.877 秒正常返回文本、未调用 leave，120 秒时 workerFinished=true、leaveCount=0。caller-departure 的前置调用未发生，不能归为 Host 已接纳后失去结果，也不能用延长等待解决。
- run7 实际失败，50.28 秒；`B-host-failure-live-run7.log` 与对应 diagnostics 中 `mcp-discovery.jsonl` / `leaving-observation.jsonl` 保留。第二 Session 的 initialize 与 tools/list 均成功，目标工具存在；Turn 于 11.737 秒正常返回文本、leaveCount=0，11.759 秒记录 `preconditionUnmet=true / turnReturnedWithoutHandler` 并失败。该失败发生在 Host 接纳之前，当前没有证据归于 B 缺陷；Provider 未执行调用的原因尚未确认，停止进一步调查和修复。曾准备但未执行的最终回答片段观测已精确撤回，不保留凭据、prompt、参数或 raw trace。
- 裸 MCP handler panic 的原身份为 30503；live fixture 的 90801 来自 command_response 内的首次分类并透传，两者不冲突。

run3 超时、run4 编译失败、run5 成功与 run6/run7 失败分别保留，不能只选成功运行宣称稳定通过。该 live 使用真实 Codex ACP/MCP，但不是它在打包 App 内运行。

## 新 init 原生 App 验证

前两次均已真实构建随机身份 debug App，但验收在 WebView API 前置条件处失败：`B-native-init2.log` 的全局 Tauri 对象不可用，`B-native-init2-corrected.log` 改调用入口后仍无 internals。两次失败时未记录 URL，不能断言 blank 页面已复现。

对第二个保留包的独立隔离克隆观测确认实际 URL 为 tauri://localhost，两个 API 都存在；从 interactive/root 尚未挂载到 complete/root 已挂载的变化可见，实际正常退出 code=0、signal=null。锁定 WebDriver 建立 session 只等待窗口 label，没有证明页面/Tauri 已就绪；构建 cfg(custom_protocol) 与真实 URL 排除本次包走 devUrl。原入口猜测不足以解释失败。

当前脚本已在原 start 边界等待实际页面与 API 就绪，保存有界状态变化及最后 metadata；保留 Host/WebView identity 与 AppData 交叉断言。失败清理接收唯一 owned App 的实际正常退出结果，不再只写 marker 就离开。第三次 `B-native-init2-ready.log` 已实际退出 0、status=passed。随机 identifier 为 `com.sdable.desktop.hosttaskstest.ced0cd7019174ddea4c833e220291e56`，PID 592 与重启 PID 5103 均 code=0/signal=null。原始材料保留于 `sdable-host-tasks-native-B7SbzX`，通过结果、identity/exit、WebView readiness、无重放和诊断证据已复制至 `.test-results/B-native-init2-passed/`。

实际 executable SHA256 为 `821a9a55a337430753d6b6153200bdb67a88c5628762eaae6c5786d8cae0f9a4`，与本次诊断 buildIdentity 一致。请求失败 40104、后台 panic 90801 及原 errorId 可由本地读取与 StartupDiagnostic 回读；独立查询和同 AppData 重启后诊断 count=1、空业务清单不变。3794 文件源清单为运行后保留记录，不是构建前冻结证明；与当时当前树的差异仅随机 Tauri 包配置、内部验证文档和最新 live 测试观测，实际生产 Host/Core 修改已在该原生材料内。该通过仍不证明 App 内真实 Agent/Provider、活动业务故障、UI 点击或 abort。

仅清理本轮已完成的隔离包中经身份、lsof 与 df 核对的独立 Cargo 中间缓存，保留原包、源码、二进制与全部证据。清理记录为 `B-native-init2-cache-cleanup.json`、`B-native-init2-corrected-cache-cleanup.json`、`B-native-init2-passed-cache-cleanup.json`；du 没有作为实际可回收容量。原始 jA9k0d 历史包与证据也保留。

## 剩余门禁与边界

CR 最终原生限定验证已通过；完整 Host 复验仅保留一个已豁免的非 B fixture 失败，Core definition 后续步骤因该失败未运行；最新真实 Agent 第二会话的验收前置失败仍保留。用户于 2026-10-08 明确要求进行一轮独立上下文 subagent CR，无本次改动自身问题后合入，并暂不把既有路径 fixture 失败及真实 Agent 未调用 leave 的验收前置失败作为本轮合入阻塞。两项原失败继续保留；该决定不把结果改记为 passed，不授权扩展修复，也不代表全部 Proposed Scenario、Current 或 Human Accept 成立。 独立 CR 已按完整差量归集并修复本次引入问题，最终有界复查无新增 finding；仅这两项按用户范围决定保留。此前自动审批拒绝属于历史，本轮没有新的自动审批拒绝。

原生活动业务/Provider 故障、错误详情 UI 点击、App abort 等更广组合仍明确未验证，见 [coverage.md](coverage.md)；工程 commit 即便随后完成，也不代表全部 Proposed Scenario 成立。

## 历史：第二次 init 合入前

以下保留此前原文。其 Current、当前、待授权、未运行均属于对应历史材料，不覆盖上面的 8efc5771c 实际结果。

日期：2026-10-08。状态：Proposed；实现与分层验证继续收口，**尚无本阶段代码 commit**。本阶段分支为 `codex/supervise-host-task-failures`，基线为已包含 A 的 `77e22b08587291fc5375d129c320cf7592225636`。7 个 Requirement、19 个 Scenario 尚未整体成立；未进行 Current 推广、Human Accept 或发布。

## Current Scope and Integration

用户已授权原七文件、必要共享接口、原 142 个 B 候选改动的审查修正，以及本次隔离资源的启动、停止和回收。2026-10-07 的审批拒绝保留在历史节，不是本次实施授权的缺口。A 从已审查 Git 提交进入基线，B 候选经原快照恢复和冲突审查；快照 `546d7fdb298aadd4f44efe1c02d2e7a3b568643f` 保留。

原进程、reader、延期 Child 回收、原生控制租约及 App 退出均已接入原 owner 的持续结果接收。受理拒绝保留或完整返还已有资源；停止等待不作为实际进程结束的证明。Bundle 使用租约随原进程保留至实际结果接收和回收。Action→Turn、Candidate Gate、Ready、ImplementChange、Connector 维护以及必要清理继续使用原领域身份与保存边界，没有新增业务状态库或自动重放。

独立复核确认并在共享责任边界修复了两项缺口：

- 普通 Err 被装入通用结果后，结算再次 Err／panic 会丢失原错误身份。现在任务生产者必须返回 `TaskOutcome`，在调用结算处理器前保留原 `ScopedError`；既有 handling_failed 只附加次生错误。原回归先实际失败，再修复并验证。
- 原生命令的普通序列化 Err 曾走 Tauri 字符串错误路径。同步与异步 autoref 分发现在使用相同结构化投影入口，保留既有错误身份与已提交事实；普通 Err、投影 panic 和消费回复后的回调 panic 分别有实际 Tauri MockRuntime 证据。

本阶段未修改 Current、持久业务 payload 或数据版本，未接管或重新运行原用户业务 Change。编译、邻近测试、真实子进程、Tauri MockRuntime、打包 App 和真实 Provider 的证据分别记录。

## Current Execution Evidence

Cargo 使用现有 `prepareApplicationBuildContext(..., ["--env", "test"])` 准备构建配置，并设置 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`。完整套件和前端仍使用原 Catalog；独立 live 和原生路径保留自身准备。

| 检查 | 实际证据 | 结果与边界 |
| --- | --- | --- |
| OpenSpec strict | `openspec ... validate supervise-host-task-failures --strict --no-interactive --json` | 已执行 1/1 通过、0 issue；只证明规范结构。最终文档更新后还需复核。 |
| Proposed matrix | 三份 delta 与 coverage 逐行核对 | 7 Requirement、19 Scenario、19 行，无缺失或多余，本地链接有效；最终文档更新后还需复核。 |
| Current coverage | `node quality/run-test-plan.ts coverage` | 本轮退出 0；`.test-results/B-current-coverage-2026-10-08.md` 共 1,561 行。此报告不证明 Proposed 场景执行通过。 |
| 集成 owner 定向回归 | nextest `7eff6cc8-4b50-451c-981a-f80e7ecc8813`，日志 `.test-results/B-integrated-owner-tests.log` | **107 运行、103 通过、4 失败**；保留原失败，不合并改写运行总数。已通过 TaskSupervisor、实际进程与 reader、租约、Action handoff、原领域恢复及真实 SIGABRT 后的新进程回读等。 |
| 四项 fixture 修正及补选 | nextest `b21fb2a9-6c1c-4133-b37b-457dfd2fa847`，日志 `.test-results/B-fixture-correction-tests.log` | **5/5 通过**：四项原失败和先前未选中的 Provider checkpoint 原身份用例。生产语义与断言未放宽。 |
| frontend Catalog | `2026-10-08T11-08-24-933Z-5990184f` | **通过，3 项**，包括实际产物 chunk 门禁。 |
| 集成 Catalog | `2026-10-08T11-17-38-334Z-97967220` | source-size **6 通过**、typecheck **10 通过**、native-parity **14 通过**；同一运行整体失败，具体见下两行。 |
| Core 与后续完整 Host | 同一集成 Catalog 的 `core` | **失败**：Catalog 725 passed 含 runtime 步骤；实际 Core 724 passed、22 failed、2 skipped。22 个失败名称与历史列表完全相同，未另建干净基线归因。原 Runner 随后停止，完整 Host 与余下步骤没有执行。 |
| Host 编译与 Clippy 边界 | 同一集成 Catalog 的 `host-task-boundaries` | runtime 准备通过；9 个 case 均在 before hook 失败，生产 Clippy 尚未进入。已在测试 owner 复用应用配置准备，主库与复制源码分别设置配置；正式重跑待结果。 |
| 打包 debug App | `env SDABLE_HOST_TASK_FAILURES_NATIVE=1 CARGO_BUILD_JOBS=2 node quality/checks/verify-host-task-failures-native.ts` | **退出 0、status passed**；真实 WebView IPC、App 后台 panic、诊断读取、独立查询、正常退出和同隔离数据目录重启均通过。详细范围见下节。 |
| 真实 Codex ACP/MCP | `cargo test --locked --offline -p sdable-desktop --lib agent_runtime::host_failure_live_tests::codex_host_command_failures_keep_identity_and_settle_after_client_leaves -- --exact --ignored --nocapture` | **第三轮仍失败**：前三次业务工具的成功、普通 Err、panic、code/errorId/isError、ACP 两项失败和无重放均通过；第二 session 的 leave 调用未在 120 秒进入 Host handler。整体不能记为通过，正在有界归因。 |

Catalog 的 `summary.json`、stdout、stderr 和冻结材料在 `.test-results/runs/<runId>/`。集成运行 artifactDigest 为 `024ccae293a520eb8d8313c03c61a6d8350165248c3546939ce538a6dff420fd`。后续定向结果不能替代冻结材料的整套通过。

## Native App Evidence

保留结果位于 `.test-results/B-native-2026-10-08/`；原始临时构建目录名为 `sdable-host-tasks-native-jA9k0d`。本次 App identifier 为 `com.sdable.desktop.hosttaskstest.346d40b1c38f4e57a2466e1567388587`，可执行文件 SHA-256 为 `45978a4bf9d3ba9cfb2d4483be74ad35d0a6c3ed3c5b9fd61a5694b1ad2e2c76`，与实际诊断内 buildIdentity 相同。

- 首次进程 64897，重启进程 70015；两次实际退出均为 code 0、signal null。两次身份指向同一个随机隔离 AppData。
- 真实 WebView IPC 请求返回原生失败 40104；App owner 的受控后台 panic 返回 90801，StartupDiagnostic 与本地结构化记录保持同一 errorId 和原进程关联。
- 失败后独立查询仍可用；正常退出后重启能读到同一诊断，后台发生记录只有一次，空业务清单保持不变，没有重放故障工作。
- `retained-build-identity.json` 是运行后对保留构建源码的清单和二进制摘要，明确不是构建前冻结证明；实际执行证据是原 JSON、进程身份、IPC 和退出结果。

此 App 未运行真实 Agent 或原生 Preview Provider，未建立活动业务 Turn／Action，未执行错误详情 UI 点击，也未执行 App abort。真实 SIGABRT 恢复来自独立 Rust 子进程测试，不能替代这些原生场景；真实 Codex 证据也不等于它在此 App 内运行。

## Corrections and Failed Attempts Retained

- 合并后的最初 Cargo 缺少上游新增的 `SDABLE_APPLICATION_CONFIG`；改由现有构建上下文准备。Node 内部启动 Cargo 的边界测试同样遗漏该准备，现已修正测试初始化；旧 hook 日志只保留通用失败，未假称其含原始 Cargo 错误。
- 首次 frontend 入口缺少缓存依赖 ajv；离线 frozen install 未改 lockfile。运行 `2026-10-08T10-26-08-601Z-f86eda19` 因冻结期间文件集合变化未执行构建；后续稳定材料运行通过。
- 并行另启 typecheck 运行 `2026-10-08T11-08-24-933Z-855ab112` 遇到 Service operation 准入等待超时，未执行测试。后续使用原 startRun 批量选择入口，未新建调度或规避 writer lease。
- 集成编译发现的测试私有 Turn API、Connector 命令 root 与 DirectorySnapshot 构造问题，均在本次所属调用／fixture 边界修正，没有扩大可见性或改业务读取规则。
- 107 项中的 Connector fixture 先进入合法 await_decision 再取消退出；Candidate 写入失败从额外 SQL trigger 改为真实 BEGIN IMMEDIATE 锁并保留数据不变量；普通序列化测试使用原 descriptor.scenario；提交后 panic 测试以原 SQLite 事实和重新注册的 SessionController 回读，因为原 ProjectGuard 在 panic Drop 中会关闭句柄。四项修正后的实际结果为上述 5/5。
- 普通 Err 后处理失败回归及普通 native 序列化 Err 回归均先实际失败；修复后通过，原记录仍保留。后处理不再替换主错误，也没有补造完成事实。
- Codex live 首轮失败未保留 panic 文件；第二轮保留诊断并因将审批活动计入工具而断言 6 对 3 失败。第三轮全部 parts 元数据显示三项明确的 approvalReview 和三项 execute，严格排除仅 approvalReview 后前三工具断言通过；随后 leave 场景超时。日志为 `.test-results/B-host-failure-live-run3.log`，诊断目录名为 `B-host-failure-live-evidence.json.diagnostics-1253-1791459172240910000`。不保留凭据、请求正文或原始 Provider trace。

## Remaining Gates and Authority

完整 Core 仍失败，完整 Host 未执行；真实 Agent 的调用方离开链路尚未通过，Host 编译正反例与生产 Clippy 正在重跑。各 Scenario 的其余原生／恢复缺口保留在 [coverage.md](coverage.md)，不能从少量成功路径推断 19 个 Scenario 均成立。

用户已收到基于 AGENTS.md 的范围决策请求：保持 B 范围并保留受阻现场，或另行授权归集修复 22 个 Core 失败。当前没有该授权，未修改这些存储／历史模块，未跳过门禁或创建工程 commit。旧自动审批阻塞仅为历史；没有把它冒作当前失败原因。

## Historical Evidence from 2026-10-07

以下原记录属于当时材料，包括失败、授权缺口和未验证范围。其“当前”“待授权”“未执行”均指 2026-10-07，不覆盖上述 2026-10-08 的更新。保留原文用于追溯，不作为最新状态：

### Scope and Authority

已修改请求执行／投影、App 结果接收、原 Action／Turn 等 owner 的失败结算、应用组件、MCP／ACP reader、本地有界诊断、退出接线和工程门禁。未修改 Current、持久业务 payload 或数据版本，未接管或重跑原用户业务 Change。独立源码审查、单元测试、Tauri MockRuntime、TCP fixture、Catalog 和原生／真实 Agent 是不同证据层。

7 个新增 Requirement 和 19 个 Scenario 仍保留为 Proposed。详细定位及部分证据见 [coverage.md](coverage.md)。Current 推广、Definition 确认、Human Accept、合并和发布均未发生。

### Executed Checks

Rust 构建使用本 worktree 的目标目录及 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`。Catalog 使用其原有冻结材料、工具和结果记录；下列证据属于各自运行材料，不把后续定向测试移作整套通过。

| 检查 | 实际命令／范围 | 结果与限制 |
| --- | --- | --- |
| OpenSpec | `node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate supervise-host-task-failures --strict --no-interactive --json` | 1/1 通过，0 issue；仅证明 delta 结构。 |
| Proposed coverage 与内部链接 | 逐项核对三个 delta 和 coverage 表 | 7 Requirement、19 Scenario、19 行，缺失／多余为 0；本 Change 本地链接无失效。 |
| Catalog 结构 | `validateCatalog(loadCatalog())`；同时执行 `validateDefinitions(catalog)` | 42 Definition、2 Test Set、1,559 Current Scenario；结构无 issue，既有 36 项映射需维护。 |
| Current coverage | `node quality/run-test-plan.ts coverage` | 报告共 1,561 行（含表头），保存在 `.test-results/host-task-current-coverage.md`；不含 Proposed 执行结论。 |
| Host 编译及最后定向测试 | `cargo test -p sdable-desktop --lib --offline --` 后选择 E1/E2/E3/E4、startup initialization、startup-test execution 模块 | 最新 30/30 通过：包含同步／Future poll／worker／投影异常、原身份、诊断不可写、处理再失败、退出准入和维护重启竞争。 |
| Session 原记录与恢复 | `cargo test -p sdable-desktop --lib --offline agent_runtime::session_controller::project_stores::tests` | 6/6 通过：原 Turn、提交后保护、失败保存仍为退出事实、真实 Dispatched 后重启恢复和重复打开不重放。 |
| Ready 原 owner | `cargo test -p sdable-desktop --lib commands::ready_request::tests --offline` | 4/4 通过，含写锁失败、原身份与明确剩余结算。 |
| queue／subagent／启动／drain／退出批次 | 已编译 Host 测试二进制的模块选择，非全套 | 此次较早组合为 38 通过、1 失败；唯一失败是新 Ready fixture 的非法 trigger，改用写锁后按上一行重跑 4/4。queue 4、subagent 4、startup preparation 6、drain 3、退出批次 1 均在该次执行通过。不把重复测试相加生成虚假覆盖总数。 |
| ImplementChange／scoped probe | `cargo test -p sdable-desktop --lib --offline -- commands::implement_change_execution::tests agents::catalog::availability::tests` | 最终 9/9 通过（ImplementChange 5、scoped probe 4）。初次 ImplementChange 为 4 通过、1 新 fixture 失败；改为合法写锁注入后保留原回执不变断言。 |
| Tilt reader | Host 测试二进制选择 `workspace_tilt::shutdown::tests::stopped_child_retains_tilt_owner_while_its_reader_is_pending` | 1/1 通过；证明该局部 reader 未结束时不释放 owner，不替代完整进程适配。 |
| Core 错误契约 | `cargo test -p sdable-core --lib --offline error::tests` | 修正新 `90806` 未登记 domain 后，18/18 通过。 |
| native-parity Catalog | `node quality/run-test-plan.ts native-parity --no-report` | 通过；14 项含 AST 检查、Node 6 项和 Rust 7 项。运行 `2026-10-07T12-32-18-083Z-32359895`。 |
| typecheck Catalog | `node quality/run-test-plan.ts typecheck --no-report` | 通过，10 个步骤；运行 `2026-10-07T11-38-22-211Z-6e7cebee`。 |
| host-task-boundaries Catalog | `node quality/run-test-plan.ts host-task-boundaries --no-report` | **失败**：runtime 准备及 8 个真实编译正反例通过，生产 Clippy 失败；运行 `2026-10-07T12-08-44-542Z-2ddcdf07`。其冻结材料当时有 14 个拒绝点，后续 native acceptance harness 两处已改为 App owner 接收。 |
| 当前生产 Clippy | `cargo clippy -p sdable-desktop --lib --no-deps --offline --message-format=json -- -D clippy::disallowed_methods -D unused_must_use -D unfulfilled_lint_expectations` | **失败：12 个 disallowed_methods**，均位于下文待授权的进程族；没有增加例外放行。诊断为 `.test-results/host-task-clippy-current.jsonl`。 |
| Core Catalog 首次 | `node quality/run-test-plan.ts core --no-report` | 未执行：缺少 runner 所需 `cargo-nextest`；运行 `2026-10-07T12-15-33-551Z-c63959e7`。 |
| Core Catalog 配置已有工具后 | 同一命令，使用原工具入口 `SDABLE_NEXTEST_PATH` 指向已存在的 nextest 0.9.146 | **失败**：Core 723 通过、23 失败、2 跳过；运行 `2026-10-07T12-22-50-021Z-00b458ae`。Catalog 合计 724 个 passed 含前置 runtime 构建步骤。Core 失败后未执行后续完整 Host 和其余步骤。 |
| frontend-build Catalog | `node quality/run-test-plan.ts frontend-build --no-report` | **失败**：`pnpm build` 与 quality 产物边界通过，`desktop-AYw3L3ei.js` 为 513.47 kB，超过 500 kB；运行 `2026-10-07T12-15-39-484Z-07bdeac4`。未调整预算或展开相邻优化。 |
| 格式与源码范围 | 只对本次拥有的 Rust 文件运行 `rustfmt --check`，关闭 children 递归 | 首次检查 124 文件发现 10 个需要格式整理，仅格式化这些文件。最终 124 文件复核和 git diff --check 通过；已修改行为文件均小于 900 物理行，独立 Rust 测试首行 cfg 均合规。 |
| 独立源码审查 | 独立 reviewer 按请求、owner、退出和诊断责任复核；最后一轮只读检查最终小改动 | 早期发现的 Action 覆盖、永久 pending-save 第二状态、报告递归与维护重启竞争已在原责任边界处理；最后一轮未发现新增问题。审查未代替测试，亦非 SDable 正式 reviewer/Accept 记录。 |

所有 Catalog 运行的 `summary.json`、stdout、stderr 与材料身份保存在本 worktree 的 `.test-results/runs/<runId>/`。没有把 A 的执行结果作为 B 的证据。

#### Failure Corrections During This Run

- 新 Ready 和 ImplementChange 的写入失败 fixture 起初使用额外 SQLite trigger，严格 layout 读取器因此拒绝重开。这是测试来源违反既有格式，不是需要放宽生产读取器的理由。统一改用真实 `BEGIN IMMEDIATE` 写锁，保留原数据不变量断言；没有修改生产 schema 或绕过校验。
- 新 Session 恢复 fixture 起初重复调用已由 `load_project` 执行的恢复；随后又确认 Running 的阶段仍是 Dispatching。修正为通过生产 `mark_session_turn_dispatched` 建立真实发送事实，再验证自动恢复持久结果和第二次打开完全一致。原失败和修正后的 6/6 均保留。
- Core Catalog 新增的 `error::tests::catalog_codes_are_unique_localized_and_domain_owned` 失败来自 B 新建 `90806` 的未知 `agentRuntime` domain。改为同一 9xxxx 错误码所属的现有 `system` 域；错误组 18/18 通过。未重新宣称整个 Core Catalog 通过。
- App 诊断 scenario 现从原错误数据投影；Provider 已结束后，阶段查询失败附到 `handling_failed`，不取代业务主错误。缩小范围后的修正已执行，相关最终测试包括在 30/30 中。

### Remaining Implementation and Approval Boundary

以下原生产文件未被待授权批次修改，Clippy 保留其拒绝：

| 文件（相对 Host `src/`） | 当前待适配点 |
| --- | --- |
| `control_plane/process/output.rs` | 5 个异步输出／输入／reader 调度点；原 owner 接收完整结果，受理拒绝不能丢弃已持有资源。 |
| `control_plane/process/ownership.rs` | 1 个延期 Child 回收点；必须保留原注册和真实完成／失败事实。 |
| `agents/adapter_process.rs` | 2 个输出 reader 线程。 |
| `preview_browser.rs` | 1 个独立协议线程。 |
| `native_preview/channel.rs` | 1 个原生 channel 线程。 |
| `native_preview/indicator.rs` | 1 个 indicator 线程。 |
| `commands/preview_agent_session.rs` | 1 个连接 Drop 后的 blocking 清理。 |

共享 `control_plane/process/tasks.rs` 仍是本次未接入的草稿：没有任务生产者，受理拒绝时不能安全返还捕获的旧资源。App exit 等待这一空集合不证明进程监督成立。必须在继续实施前完成原 owner 的受理／保留语义，或删除草稿及其空接线；不得直接投入使用。`hostResponseProjectionFailed` 和随草稿保留的 `processTaskFailed` 目录项也仍需按最小模型收束。

自动审批两次拒绝上述进程源码批次，理由是其涉及外部 Child、reader、注册与回收，而可确认的用户授权不足；后来又拒绝包含多个生产路径和删除草稿的收尾命令。被拒命令均未执行。随后仅完成获准的窄范围错误投影、单字段域修正、测试和记录；进程及草稿收束仍等待直接答复。一次测试替换脚本也因可能截断后续测试被拒，已改为只追加新测试的安全操作，无既有测试被删除。

A 在独立工作区仍未提交 `control_plane/blocking.rs` 与 `clippy.toml`（只读核对 HEAD 为 `6ca6b5a0a`）；B 未复制其脏文件，未声明 A/B 接口或配置完成集成。B 保留确有 owner 等待的有限 blocking 子步骤，并把集成留为未完成项。

### Not Executed or Not Established

- 完整 Host 套件未执行：现有 `core` Catalog 在 Core 失败处停止；未另建 runner、跳过失败或直接绕过 Catalog 跑全套。
- 打包 App、原生错误详情、真实关闭／重启、持久执行后 abort／强制终止恢复未执行。当前 worktree 没有 `apps/desktop/.runtime/preview-tauri/preview-tauri/cua-driver` 或本次打包 App；原生验收相关环境也未配置。
- 真实 Agent/Provider 的工具失败、断连后回读、不重放未执行。MCP TCP 与 Tauri MockRuntime 的成功不能替代这一证据。
- 完整 Action/Preview 及 Action→Turn handoff 的原生端到端故障注入不足；已实现源码和局部持久测试不能据此判定全部 Scenario 成立。
- Rust 编译正反例没有证明“任务最终完成”，消费式终结接口的实际重复消费证据也尚不完整。显式 `let _`/`drop` 的语言限制已记录。
- 前端 chunk 门禁和下列未触及失败仅记录，不扩大到存储／历史重构，也没有放宽测试、忽略失败或提高阈值。
- 当前没有工程代码 commit：与任务相关的生产门禁仍失败，且后续生产适配存在审批阻塞。没有 staged／commit 成功的声明。

### Other Core Failures Retained

本次 Core Catalog 的另外 22 个失败落在未修改的 history/storage 路径。它们未通过本任务单独重建基线归因，因此这里只记录观察，不把“没有触及文件”单独当作无关性的证明。其具体错误可由上述 Core run 的 `stderr/core-02.log` 与 `summary.json` 回读；没有修改这些测试或生产模块。

- `change_history::producers::tests::existing_action_records_type_without_recreating_historical_start_or_actor`
- `storage_compatibility::project_layout_v4::tests::four_to_five_preserves_proven_requester_and_ready_source_without_reassignment`
- `storage_compatibility::project_layout_v5::tests::adjacent_conversion_preserves_history_and_reads_unknown_facts_after_restart`
- `storage_compatibility::project_layout_v7::tests::baseline_preserves_business_rows_sequences_and_original_delete_result`
- `storage_compatibility::project_layout_v7::tests::commit_interruption_rolls_back_tables_clear_and_version_then_retries`
- `storage_compatibility::project_layout_v7::tests::fresh_database_has_current_relations_without_old_migration_or_history`
- `storage_compatibility::project_layout_v7::tests::publication_retry_and_lost_completed_response_do_not_clear_new_history`
- `storage_compatibility::project_layout_v7::tests::unknown_history_version_type_or_extra_fields_refuse_clear_and_keep_source`
- `storage_compatibility::tests::abort_upgrade::abort_changed_executor_preserves_attempt_then_prepares_new_request_and_reopens`
- `storage_compatibility::tests::branch_session_sources_upgrade_and_restore_as_one_project_collection`
- `storage_compatibility::tests::completed_backup_restore_uses_receipt_and_snapshot_not_historical_executor_bytes`
- `storage_compatibility::tests::existing_feature_collection_plans_only_session_upgrade`
- `storage_compatibility::tests::historical_producers::historical_audit_variants_do_not_block_versioned_preparation_or_rewrite_rows`
- `storage_compatibility::tests::historical_producers::old_audit_checksums_can_resume_pending_plans_with_the_same_step_contract`
- `storage_compatibility::tests::historical_producers::old_producer_outputs_prepare_read_and_reopen_without_rewriting_history`
- `storage_compatibility::tests::interrupted_between_collection_moves_is_fenced_and_resumes_original_plan`
- `storage_compatibility::tests::missing_project_json_bootstrap_requires_a_known_raw_collection_source`
- `storage_compatibility::tests::pending_receipt_restores_original_project_plan_before_any_store_open`
- `storage_compatibility::tests::project_baseline_upgrades_then_reopens_without_repeating_migration`
- `storage_compatibility::tests::project_preparation_reports_work_before_it_starts_and_can_stop_before_publication`
- `storage_compatibility::tests::project_restore_republishes_old_backup_with_fresh_tokens_and_preserves_displaced_data`
- `storage_compatibility::tests::publication_metadata::published_metadata_upgrade_resumes_and_restore_preserves_original_bytes`

## 2026-10-26 执行底层删减

基线：`2bf13fc0c3ebf81758fcc7c36c1f661e7c4d79f9`（init）。本轮对应用户授权的大删除与“不防御低频生产问题、不增加防回归代码”。Current 未推广，未执行 Human Accept、合并或发布。

### 实施与证据边界

- TaskSupervisor 删除 Any/downcast、Phase、启动握手、二次结算任务、永久 fault 准入状态及接收器／诊断层递归 panic 兜底。一个已拥有任务执行工作并调用原 owner 回调；阻塞工作仍等待线程真实完成。
- ManagedExecution 和 receipt 批次删除重复捕获、Drop 补写及其专用接口／无消费者 fixture。普通 Result、原错误身份、handling_failed 和实际必要保存保留。内部 panic 可能留下未终结 Action，不承诺自动补齐回执；已有恢复继续按已提交事实工作。
- 普通 CommandExecutor 不再使用没有取消生产者的轮询。真实请求取消和业务检查继续使用原控制路径。Accept 回执刷新回到三个实际 Accept 调用位置，不在通用步骤读取特殊状态。
- Review 列表／详情、Draft 创建／更新、Preview Evidence admission、Definition revision／interaction 和 Agent workspace/context 的有限同步工作复用 `blocking::run`。无新增 Runtime、重试、扫描、白名单或门禁。
- 删除六个只验证已撤回低频承诺的 supervisor 测试；普通主次错误测试删除其两种再次 panic 分支，保留普通错误分支。阻塞工作测试保留期限内不假报完成与真实完成接收，删除只在测试内部进行的 supervisor abort。没有隐藏失败、跳过保留测试或修改其业务断言。

### 实际检查

| 检查 | 结果 | 范围与限制 |
| --- | --- | --- |
| Host 定向测试编译与执行 | **99 passed / 3 failed / 0 ignored** | `node tooling/build/src/application-build-context.ts run cargo test --locked --offline -p sdable-desktop --lib -- control_plane::task_supervisor control_plane::managed_execution control_plane::process::command_execution control_plane::process::output control_plane::blocking control_plane::action_dispatch_tests commands::evidence_review commands::definition_revision commands::change_draft commands::candidate_gate commands::session_context_materials`；102 项，非完整 Host Catalog。 |
| 未修改基线复跑三个失败 | **同样 3 failed** | 隔离基线工作树、同构建配置与依赖，仅读取现有 runtime 构建材料；只运行三个失败名，未修改基线源码。证明下列失败先于本轮。 |
| 生产 Clippy | **failed：5 errors** | `cargo clippy --locked --offline -p sdable-desktop --lib --no-deps -- -D clippy::disallowed_methods -D unused_must_use -D unfulfilled_lint_expectations`；未放宽规则。 |
| 基线 Clippy | **同样 5 errors** | 同一未修改基线复跑，错误位置与种类一致。 |
| OpenSpec strict | **1 passed / 0 issue** | `node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate supervise-host-task-failures --strict --no-interactive --json`。 |
| Current Scenario coverage | **矩阵生成成功，覆盖不完整** | `node quality/run-test-plan.ts coverage`；2330 个 Current Scenario，1980 有 Definition 映射、350 无映射；本轮 Current 与 Catalog 未改，既有缺口保留。active delta 的定向映射见 coverage.md。 |
| 本次 Rust 格式／diff | **passed** | 只检查本次修改文件；最大行为文件 706 物理行。Rust 实现及测试净删 633 行。 |

三个基线测试失败：

1. `commands::evidence_review_submission::tests::submission_rejects_a_stopped_change_and_allows_resumption`：40502，恢复后的测试输入没有 working Ready request 与 active implementation objective。
2. `control_plane::managed_execution::tests::startup_completion_failure_remains_inside_recovery_before_failure_receipt`：90508，`plan(vec![])` 缺少 Startup 必需依赖，尚未进入被测结算路径。
3. `control_plane::managed_execution::tests::committed_startup_is_not_resettled_after_publication_failure`：同上，尚未进入提交／发布路径。

五个基线 Clippy 错误：`agent_runtime/connection_shutdown.rs:40` 的 spawn_blocking、`control_plane/process/effect.rs:58` 的 block_in_place，以及 `commands/app_exit/owners.rs:7`、`control_plane/mod.rs` 的 observe_diagnostic/update 上三处既有未满足 lint expectation。mod.rs 因删除前面的接口发生行号位移，方法及标注未改。

首轮编译曾暴露本次 owned State 交接与 Tauri async command 参数签名错误，已改用 owned AppHandle 并完成上述测试编译；不将失败编译计为通过。定向运行后仅删除无消费者 fixture helper、调整格式和文档；未改变已运行的生产语义。原始临时日志：`/tmp/sdable-delete-focused.log`、`/tmp/sdable-delete-baseline-tests.log`、`/tmp/sdable-delete-clippy.log`、`/tmp/sdable-delete-baseline-clippy.log`、`/tmp/sdable-delete-coverage.md`。

未验证：原生 App、真实 Agent/Provider、完整 Core/Host Catalog、前端构建与跨平台；既有 fixture／真实子进程测试不替代这些证据。上述三个用例的后续业务分支仍因前置 fixture 失败未执行。旁支问题仅记录，不扩张为修复。本次 commit 只收束工程改动，不能声称所有测试或门禁全绿。
