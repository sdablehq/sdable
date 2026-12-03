# 第 1 批证据与限度

基线 `bc34a1fa7a18d2306ec637e2538c74a66b228f20`，分支 `codex/adopt-vitest`。本批只写本目录工程文档，未修改 Current、foundation Change、Catalog 或实现。已读 worktree AGENTS.md、product-principles、release-verification Current、相关 active Change 与源码入口。依赖安装由主 Agent 完成，本子 Agent 未安装或运行测试。

Context7：resolve Vitest 后使用 `/vitest-dev/vitest/v5.0.3`，四个独立概念查询（Projects/加载、fixture/provide、结果终态、repeats/retry）；没有 5.0.4 索引，后续以已安装 5.0.4 类型与真实执行确认。inventory 为 rg 文件发现与静态文本资源线索，不能证明无动态资源，也不能证明已执行。资源标签为复核提示，不可据此自动调度。

本子 Agent 已执行 OpenSpec CLI `validate adopt-vitest-native-execution --strict`，通过；`git diff --check` 通过（新文件尚未 staged，需主 Agent staged 后复核）。随后主 Agent 独立执行同一 Change 的 strict JSON 校验，通过；七个文件暂存后的 git diff --cached --check 通过，staged diff 只含本目录文档。后续执行闭环、实际测试通过、原生 App、真实 Agent、Human Accept、合并、发布均未完成。

主 Agent 本轮实际验证：Current Spec strict 通过，quality boundary 通过；coverage full missing 50 / stale 10，fast missing 0 / stale 0，Current 1676 Scenarios。以上由主 Agent 执行并报告，本子 Agent 没有重复运行或将既有缺口标为通过。

验收修正：运行框架改由 TypeScript AST 顶层 import 识别，全表重新核对；已迁移组退出旧入口，未迁移组保留原执行器直至轮到该组；共用 Node 残余最后删除。工程策略仅引用已登记的 catalog-integrity，结果完整性关联既有 Scenario。

框架重核结果：243 文件 = 157 node:test + 86 Playwright，四处误分类已修正；使用 pnpm 依赖目录中 TypeScript 4.9.5 的 parser 解析顶层 import；工作区声明的编译器仍为 7.0.2，Vitest 仍为 5.0.4，未更改依赖。Reporter 官方文档链接已实际打开确认：https://vitest.dev/api/advanced/reporters.html 。修正后 OpenSpec strict 校验通过；git diff --check 通过，仍需主 Agent staged 后复核新增文件。

主 Agent 另以 rg 重新枚举并与 inventory 比对：243 个文件，无遗漏、额外项或重复。独立全新上下文的 gpt-6.1-sol CR 复核归集、源码边界与 Spec 引用，未发现阻止本批提交的问题。该审查只覆盖本批工程文档，不是后续实现通过证明。

# 第 2 批施工验证与限度

用户已明确允许推进中绕过不完善的旧测试设计，逐项记录绕过和未执行范围；每批验证新执行路径必要契约，全部升级完成后补一次全量测试。既有 full coverage 50 missing / 10 stale 和 desktop.test.ts 两处类型基线问题保留。

主 Agent 实测安装 5.0.4：repeats:2/retry:0，先失败后两次成功的 test body 执行三次且都在 pid 59719；public onTestCaseResult 仅一次，state failed，diagnostic.repeatCount=2/retryCount=0，onTestRunEnd reason failed、exit 1。原生正确聚合失败，但不能证明既有独立进程/临时根/逐 attempt 事实。因此本批保留外层完整 step.repeat attempt，Vitest repeats/retry 固定 0，无按文件调度。该 probe 由主 Agent 执行，临时目录已清理。

第 2 批只迁移 Run store 最小契约组并证明完全相同 native step 的共享；部分重叠 filters 的原生 TestSpecification 合并在首个实际消费者迁入前完成（task 3.0），本批不宣称已支持。

## 实现与执行证据

- `pnpm test:vitest` 与 Catalog 的 `vitest` binding 消费同一 `quality/vitest.config.ts`。原生 quality project 以 `quality/**/*.vitest.test.ts` 命名约定发现本批迁移组，无逐文件 registry；原 `quality/cases/contracts/test-runner.test.ts` 已迁移为 `quality/runner/run-store.vitest.test.ts`，旧文件与 Node 绑定删除。未迁移 Node/Playwright 不匹配该 include。
- 真实 `startRun` 的隔离仓库先冻结安装依赖、原生配置、reporter、probe/helper 和真实 Run store 源码/所属 package；执行 cwd、provide 与 Vitest 包真实路径均核对在 frozen material 内。冻结后修改源 helper，本次执行仍使用冻结值。相同 step 的两个 Definition 只有一份实际执行，case.definitionIds 保留双关联。
- 正式负例 Run：真实断言失败、TSX transform failure、collection error 无原子 case、unhandled rejection 的 passing leaf 加 step 失败、native test timeout 原生 failed、空选择 incomplete、局部 retry 先失败后成功仍因聚合证据不满足独立 attempt 而 incomplete。collection/加载错误仅有明确 granularity=step 的失败回执，不伪造 framework case。
- 另一个纯成功正式 Run 同时执行完整重复 probe 与真实迁移后的 Run store 契约，两个 Definition 均 passed；repeat=2 保存两个独立 PID、临时根和逐 attempt 事实，并离线导出 v4 Allure。隔离副本以历史 v3/node-test 事实读取重建通过；历史来源 fixture 没有被改写。
- 同一冻结材料的 executeStep 真实取消与步骤时限测试等待 ignoreTERM 子进程就绪，再证明 worker/child 均不存在、temporary receipt 完成且 scratch 已删除；强杀不依赖 Vitest teardown。正常/失败 teardown 由本批 test.extend fixture 的 use/finally 管理。该验证是框架/Runner 进程验证，不是产品原生 App/Provider 验证。

施工 Agent 最后一次实际矩阵命令：`SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing helper> pnpm test:vitest`，安装 Vitest 5.0.4，2 files / 3 tests passed，121.75s。helper 是主 Agent 提供的既有 bundle-writer-lock，经正式冻结复制；未声称本次重建 native helper。随后只将 raw receipt 从 name/message/stack 和扁平计数改为保留官方原生 errors/diagnostic 对象，reader 从公共 diagnostic 读取 retryCount/repeatCount；该最终投影版本的生产控制面类型检查通过，完整矩阵由主 Agent 独立复验，不将修改前的结果冒称最终字节证明。测试隔离 scratch 在生命周期结束后删除；本记录是实际框架/Run 执行证据摘要，不是长期生产 Run 存档。

其他实际命令与结果：

- `pnpm build:shared` 通过；`tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false` 通过。
- `tsc -p quality/tsconfig.tests.json --noEmit --pretty false --incremental false` 仅剩已登记的 desktop.test.ts:121,122 两处 TS2345；本批新增类型错误已修正，不修复无关基线。
- `node --test quality/cases/contracts/allure-atomic.test.ts quality/cases/contracts/allure-report.test.ts`，20/20 passed，包括历史 v3/v4 node-test、离线 HTML 与不完整报告语义。
- OpenSpec `validate adopt-vitest-native-execution --strict --json` 通过；真实 Catalog validateDefinitions 无 diagnostics；coverage fast missing 0/stale 0，full missing 50/stale 10，与基线一致。
- 新夹具首轮缺少 Catalog 必填字段/supplemental 输入，及 provide 目录尾斜杠与 cwd 字符串不同，均已以证据定位并修正装配；执行器的失败事实没有被改成成功。root 复核发现通用 parsed.success 判定会影响 Cargo skipped，已限定为 Vitest，Rust/Playwright 语义保持。

## 持久契约检查与未验证层

Catalog schemaVersion 2 与 RunSummary schemaVersion 4 只扩展已有 adapter enum 的 vitest 字面量；definitions/steps、case/attempt、events/sequence 没有换形或改义，因此不提升数据版本、不增加迁移，也不改历史 bytes。CaseReceipt.framework 已改为独立 RecordedFramework 历史事实类型，保留 node-test 读取；这不是退役执行入口的兼容路径。

Vitest native test timeout 没有稳定独立 code（主 Agent 查安装 5.0.4 实现为普通 Error），因此保留原生 failed 与完整诊断；外层 step 时限仍为 timed-out，不从文案猜新身份。局部 retry/repeats 诊断非零即 incomplete，passing leaf 不足以证明独立 attempts；完整重跑仍由原 step.repeat 提供。

未执行全量旧测试、前端生产构建、原生 App、真实 Agent 或 Windows 进程树验证。按最新用户顺序，全量测试留 task 4.2；本批没有为了过旧架构/源码形状断言而修复旁路。不同 filters 部分重叠的原生 spec union 尚未实现，task 3.0 必须在首个实际消费者迁入前完成。本批工程收束、主 Agent 验收与 fresh CR 后才可提交，不代表 Ready、Human Accept、合并或发布。

## 独立 CR P2：原生选择与 skipped 投影

主 Agent 在最终 raw errors/diagnostic 版本独立完整实跑，2 files / 3 tests passed，113.95s；生产控制面类型、生成 schema、source boundary 与 OpenSpec 通过，测试类型仍只有 desktop.test.ts:121,122 两处基线。该轮结果发生在以下 CR 修正之前，不作为修正后完整矩阵证明。

独立 CR 归集为一项 P2：Vitest 将名字/行范围外的测试也报告为 skipped，原 reporter 无区别落入 case，导致外层 skipped 规则误判并误关联；名字零匹配原生 exit 0、全 skipped，也不能当作选中 case。无 diagnostic 或 skip note 不能区分显式 skip，因此未采用该启发式。

已核对安装 5.0.4 公共 Reporter.onTestRunStart 的 TestSpecification（project/moduleId/testIds/testLines/testNamePattern）、TestCase.id/fullName/location/parent 与 Vitest.getGlobalTestNamePattern。Context7 官方 v5.0.3 的 filtering、migration、testnamepattern 与 test-specification 文档明确名称按 ` > ` 拼接全名匹配；安装 5.0.4 实现与真实嵌套 probe 确认使用 String.match，而非推测 regex.test。施工前的原生公共 API probe 经 native glob/实际 baseline 得到 TestCase ID，再实跑 testIds/name/line 命中及不命中四组交集：组合命中仅 deep 执行，ID/name 不相交与 ID/line 不相交均全 skipped，suite 行加 name 仅 nested 执行。未使用私有 task 读写。

修正只在薄 reporter：持有本轮原生 specifications，按 project/moduleId 找到所属选择；testIds、resolved name pattern 与非空 testLines 是交集，suite 行通过公共 parent.location 包含后代。范围外结果不进入 case/计数；范围内显式 skip 按真实状态保留；原生非法行仍保留 module error。原生行选择会将命中的 skip mode 改为 run，这是框架真实行为，reporter 没有重写。零匹配落零 case，由既有 reader 判 incomplete。Node/Rust/Playwright 路径未修改，未新增文件发现/调度 registry。

修正后的 focused 命令 `pnpm --filter @sdable/quality test:vitest vitest-selection.vitest.test.ts`：1 file / 1 test passed，15.47s；该测试内部八轮真实 executeStep 覆盖名称正匹配、零匹配、深层嵌套全名、case 行、suite 行后代、line+name 交集、选中显式 skip、非法行 module error，并核对 raw count 与临时根清理。新文件 `quality/cases/runner/vitest-selection.vitest.test.ts` 只验证选择协议，其依赖使用隔离临时目录的现有安装链接，不冒称再次证明冻结材料；冻结闭环仍由前述独立完整矩阵覆盖。

修正后 `tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false` 通过；tests 项目只剩同两处 baseline TS2345。按主 Agent 授权，本次小投影修改不重跑完整两分钟矩阵，最终代码交主 Agent 与同一独立 CR 复核后工程收束。


第 2 批最终验收：主 Agent 独立重跑选择契约，1 file / 1 test passed（内部八轮真实 executeStep），2.54s；控制面类型检查再次通过。原独立 CR 在文件冻结后复审，确认 P2 消除，无剩余阻塞项，未重复运行测试。完整矩阵与最终 focused 证据边界如上，未将旧基线或未执行层改称通过。主工作区仍为干净的 init / a24fccdb729f1292dd2aca312a99d27c199d81f9；本批仅在 codex/adopt-vitest 独立 worktree 收束。

# 第 3.0 批施工验证与限度

本批仍只修改 `codex/adopt-vitest` 的授权 worktree；没有迁移下一批测试、改 Catalog 声明、改 Current、改 Rust/Node 遗留执行规则或创建 commit。安装 Vitest 5.0.4 的真实公开 API 与 Context7 `/vitest-dev/vitest/v5.0.3` advanced 文档对照后，采用 `parseCLI`、原生 CLI alias metadata、`getRelevantTestSpecifications`、`collectTests`、`createSpecification({testIds})` 与 `runTestSpecifications`。支持范围是 design 的 single-step/repeat=1/continue、相同执行条件与 CPU/memory、无 lock/Provider demand；不同 project/exclude/native options 不合组。未新建 runner、pool、scheduler 或文件 registry。

## 最终 focused 与静态验证

施工 Agent 实跑 `pnpm test:vitest quality/cases/runner/vitest-selection.vitest.test.ts`：1 file / 5 tests passed，8.96s。其中是多轮真实 `executeStep` 子进程，不是 reporter mocks，覆盖：

- solo 名称/嵌套名称、case/suite line、name+line 交集、显式 skip、名称空选择、原生非法 line module failure。
- 同一次原生 union 的精确 case→selection refs；不同选择的独有 case 不互相关联。
- 一个 module 的 collection failure 或无关断言失败不阻止完整有效选择通过；同一原生 run 的 unhandled/global 错误阻止全部成员通过。
- group 的非法 line 与名称零匹配均 incomplete，而 solo 非法 line 仍是 native failed。该终态差异明确保留，不为诊断措辞额外执行 module 或手工解析行号。
- missing stdout expectation、非预期 expected exit、真正未知原生 exitCode=17、立即退出且缺失终态均不能被 passing case 投影覆盖。
- global teardown 抛错后只写一个延迟 end，所有成员 failed，原 `close marker` 诊断仍在执行原始日志；原生 close 仅提供 logger/exitCode 的额外错误保持全局失败。
- 配置默认 name pattern 与显式选择覆盖仍按原生语义生效；`-p/--project`、`-t/--testNamePattern` 使用原生 metadata 收敛，不复制别名规则。
- 等待真实 NDJSON case 发布后取消 shared group，两个 selection 均 cancelled，保留同一个已发布 case 的双引用；finally 等待实际子进程完成后才清理临时根。

主 Agent 随后独立执行当前 `pnpm --filter @sdable/quality test:vitest vitest-selection.vitest.test.ts`，1 file / 5 tests passed，8.25s。此信息由主 Agent 返回，施工 Agent 没有冒称自己重复执行。

最终控制面 `node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false` 通过；tests 项目同命令仅剩 `apps/desktop/src/lib/desktop.test.ts:121,122` 两处既有 TS2345，本批没有修复或跳过它们。主 Agent 也独立完成控制面类型检查，exit 0。

OpenSpec `validate adopt-vitest-native-execution --strict --json` 通过，明确沿用 `skip_specs: true` 的工程替换边界；`node quality/checks/check-quality-boundary.ts` 通过。`inspectRunSelection` 实际重算 fast missing 0/stale 0（1553 selected Scenarios），full missing 50/stale 10（Current 1676）；与基线一致。`node quality/run-test-plan.ts coverage` 成功渲染当前矩阵；该命令不是全量测试通过证据。

## 正式 Run 与阶段证据

两轮完整执行契约命令均为 `SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing helper> pnpm test:vitest quality/cases/runner/vitest-execution.vitest.test.ts`。第二轮 3 tests 中原第 2 批的 2 tests passed，新 overlap test 的取消前提未满足而 failed（235.08s），不能把这一轮整体说成通过：正式 overlap 的六个原子 case、精确 refs、无笛卡尔积、一次执行、Allure、清理检查已通过，后续取消时没有等待原生 reporter 发布先前完成的 case，导致预期共享 case 数 0≠1。

更早一轮新增取消 fixture 把同步冻结时间算入 15s worker marker 等候期限，超时后提前清理尚运行的 scratch，制造两个次生 ENOENT。已先等 material 发布再启动 worker 等候，并在所有取消/进程等待异常路径 finally cancel/abort + await completion/pending，消除测试装配的生命周期错误；后续一轮未再出现这两个次生错误。最终改为等待真实原生 case NDJSON 行后才取消，不把 body marker 当作 receipt 已发布。

第 2 批 fault matrix 的期望语义保留，验证路径在本批重组：正式 `startRun` 选择两个成功共享 Definition；断言、TSX/collection 加载、unhandled、native timeout、empty、retry 每项通过同一已冻结材料上的独立 `executeStep` 跑。理由是 unhandled 属同一次原生 run 的全局错误，新原生合组不能要求其其他成员通过。不再宣称本轮每项 fault 都单独经过完整 startRun；正式冻结、共享、独立 attempts、进程清理、v3/v4 Allure 历史由原契约另行证明。

最后正式 overlap 定向命令为 `SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing helper> pnpm test:vitest quality/cases/runner/vitest-execution.vitest.test.ts --testNamePattern='native overlapping selections'`：1 file / 1 test passed、2 tests 未选中 skipped，115.44s，exit 0。该契约使用真实 startRun，按 native name/line 交集执行一次并持久六个真实 case，另验证 empty、line-empty 与 collection 失败各有独立 step-granularity 事实；同锁/Provider、不同资源/timeout/env/expected/conditions/project、multi-step/repeat/stop 不合组，展开后的等价 env 可以合组。第二个正式 Run 仅在发布 shared case 后取消，已证明所有组成员 cancelled 并共享同一次已完成 case，不重新 dispatch。

本批没有执行全量旧测试、正式前端产物构建、native App、真实 Agent 或 Windows 进程树验证；全部升级后全量验证仍留 task 4.2。既有 native helper 只作为已提供能力冻结复制，未声称新构建 helper。工程验收与独立 CR/commit 由主 Agent 后续完成，不代表 Ready、Human Accept、合并或发布。

附带只读发现：`quality/contracts/workbench-api.md` 的现有 adapter 枚举说明仍未列 vitest；这是第 2 批已存在的说明滞后，不影响本批 runtime/schema 验证。本批不改其文件所有权外内容，留最终旧协议/文档收束时核对；没有将该文档滞后当作产品行为权威。

主 Agent 最终静态验收补充：控制面 tsc、`generate-types --check`、OpenSpec strict、`check-quality-boundary.ts` 均 exit 0；tests 类型仍只有上述 desktop.test.ts:121,122 两处 TS2345。额外 `node quality/checks/check-source-size.ts` exit 1：`Rust behavior source must use semantic modules instead of include!: apps/desktop/host/src/lib.rs:650`。主 Agent 已最小核对该 Host 文件无 diff，HEAD 同一行同字节，属于 `managed_accept_boundary_fixture` cfg 分支的既有 include；与本批改动无关系，按用户授权保留失败/绕过，没有扩查根因或修改 Host。该附加 source-size 检查不能被列为通过。

## 主 Agent 正式复验失败后的通知链诊断（尚未收束）

主 Agent 独立正式命令 `SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing helper> pnpm --filter @sdable/quality test:vitest vitest-execution.vitest.test.ts --testNamePattern='native overlapping selections'`，15:30:14 开始，127.74s，exit 1：等待真实 shared case NDJSON 超过 15s。material 与 waiting body marker 两项前置均已通过；不能再归因材料冻结，也不能把早先施工通过冒称独立验收通过。该次失败时 fixture 没有输出 Run/receipt 诊断，准确运行原因仍待证明。

施工 Agent 只在本批 fixture 加入失败前/取消收束后的 summary state/outcome/results/caseResults/timings、原始 cases receipt 与 stdout/stderr 尾部快照，仍在 finally cancel+await completion 后删除 scratch。相同正式命令复跑 1 passed / 2 未选中，113.05s；没有复现该次独立失败，故不能从此次通过断言根因消除。

已沿真实安装版本追踪：Vitest 5.0.4 `run.Cm2sd7-x.js` 的 `updateTask → sendTasksUpdateThrottled → onTaskUpdate RPC`，主进程 `TestRun.updated → test-finished → onTestCaseResult`。原生 throttle 的条件是 `now-last >100`；pending timer 恰在 100ms 边界回调时，既不发送，又因 pendingCall 保持非空不重新安排定时器；没有后续原生事件时，缓冲可以留到 run 完成。对安装函数原样提取的确定性 clock/timer probe：t=1000 发送，1050 排 timer，1100 回调后 calls=[1000]、pendingTimers=0，1201 新事件才 calls=[1000,1201]。这是安装实现的可复现通知条件，不等同于已经证明该次独立失败的实际因果。

另做真实 executeStep 子进程对照，有 body-completed/waiting 磁盘 marker 的 6 次及完全相同空 shared body 的 12 次均已收到真实 case NDJSON；取消后 status=cancelled、cleanup.complete=true、stderr 为空，未复现丢失。临时 probe 根已在 await pending 后删除；该对照使用安装依赖链接，不冒称冻结材料验证。

官方 v5.0.3 Test Annotations/Test Context 文档说明 `await context.annotate` 是可等待、传递给 reporter 的原生操作；安装 5.0.4 该路径在 artifact/annotation RPC 前调用 `finishSendTasksUpdate`。这提供了可选择的原生观察边界，但目前尚未采用，也没有修改第三方 runner、延长等候或写入伪 case。准确独立失败根本原因尚未确认；本批仍不得进入“已最终验收通过”的状态。


主 Agent 同意将取消夹具收敛到明确的原生观察边界：`await context.annotate` 后仍等待真实 shared NDJSON，再取消已获准入的组；不改生产 reporter/throttle，也不延长 15s 等候。三个额外真实 executeStep probe 已证明该原生操作返回并发布 waiting marker 时 shared receipt 实际存在，随后取消保留双 refs、cleanup.complete=true。准确独立失败是否命中 100ms 节流条件仍未证明，前述失败和未复现记录保持。本次修正的是测试观察前提，未发布正文结果不在此取消测试的证明范围；不是声称第三方通知问题已修复。

该最小夹具修改后，施工 Agent 执行 `pnpm --filter @sdable/quality test:vitest vitest-selection.vitest.test.ts`：1 file / 5 tests passed，15:46:30 开始，9.06s；随后正式命令 `SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing helper> pnpm --filter @sdable/quality test:vitest vitest-execution.vitest.test.ts --testNamePattern='native overlapping selections'`：1 file / 1 test passed、2 未选中，15:46:32 开始，113.85s，exit 0。生产执行器没有变化，失败前/取消收束后的诊断与 finally 等待清理保留。控制面类型再次通过，tests 类型仍只有两处已登记 TS2345，diff 检查通过。此前独立失败和实际原因未确认的记录保留；本次通过证明明确观察边界下已发布 case 的分组取消保留，不证明第三方节流问题已修复。最终主 Agent 独立复验与 fresh CR 仍待完成，文件现已冻结，施工 Agent 未 commit。

## 最终全矩阵发现的 known no-tests 回归

主 Agent 执行 `SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing helper> pnpm --filter @sdable/quality test:vitest vitest-execution.vitest.test.ts vitest-selection.vitest.test.ts --maxWorkers=1`，15:51:02 开始，200.17s，1 failed / 7 passed，exit 1。正式 overlap 与全部 focused 均通过；第一个正式 fault/cleanup/repeat/report matrix 在 does-not-exist 项失败：expected incomplete，actual failed，cases=[]、exitCode=1、cleanup.complete=true，message=`Vitest reported unexpected exit code 1`。该轮不得称为最终全矩阵通过；准确的早期取消失败原因仍未确认，没有与本次已确认的空发现回归混为一项。

本次确认的根因在同一原生入口：`TestsNotFoundError` 被合成为没有 case/error 的 passed 终态，而原生已设 exitCode=1；关闭前保护因此把它重新归为未知全局失败。最小修正保留该已知原生失败终态 reason=failed，不伪造原子 case 或 error；reader 对零 case/无执行错误的终态继续判断 incomplete。未知退出保护、global/unhandled/close 错误、stdout expectation 和清理失败规则未放宽。

focused 新增真实单个 missing file 与有效 group 中某 selection missing file，保留 name-empty、solo 非法 line failed 与 group line-empty incomplete 的差别；同时真实测试原生通过 case 下 exitCode=1/17 仍被拒绝，不能把任意 code=1 当成可忽略。按主 Agent 安排，本次只验证 affected focused 并冻结，不重复昂贵 overlap；随后由主 Agent 独立执行受影响的正式第一个矩阵与 focused。修正后施工 Agent 执行 `pnpm --filter @sdable/quality test:vitest vitest-selection.vitest.test.ts --maxWorkers=1`：1 file / 5 tests passed，15:57:51 开始，8.64s，exit 0。控制面类型再次通过，tests 项目仅保留 desktop.test.ts:121,122 两处既有 TS2345；diff 检查通过。文件现已冻结，待主 Agent 独立正式矩阵/focused 验收与 fresh CR，施工 Agent 未 commit。

## 第 3.0 批接手验收与工程收束

原主上下文在最终修正后已经实际执行 affected focused：5/5 passed（16:01:51 开始，10.59s），及正式 `native facts survive` 矩阵：1 passed / 2 未选中（117.67s），均 exit 0。新主上下文只读核对原始命令结果与当前 diff，保留先前正式 overlap 通过与失败记录，没有将历史失败清零。

接手后独立执行 `pnpm --filter @sdable/quality test:vitest vitest-selection.vitest.test.ts --maxWorkers=1`：1 file / 5 tests passed（16:08:42 开始，8.87s），exit 0；控制面 `tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false`、生成契约检查、OpenSpec strict、质量工程边界与 diff 检查通过。没有新改生产代码，故未重复已经通过的昂贵正式矩阵。

随后 fresh `gpt-6.1-sol` 独立 CR 静态检查全部 12 个文件与相关调用方，未发现明确可复现的阻塞性缺陷，结论为可提交。其结论采用上述实际验证与阶段证据，没有冒称重新执行测试。取消的观察边界、早期偶发失败根本原因未确认、两处既有 TS2345、Host include 门禁、full coverage missing 50 / stale 10，以及全量/native App/真实 Agent/Windows 未验证限制全部保持。3.0 的工程收束不等于最终迁移完成、Ready、Human Accept、合并或发布。

# 第 3.1 批施工验证与限度

本批在授权独立 worktree 的 codex/adopt-vitest / 657809c91 基础上施工，未 commit，待主 Agent 验收与 fresh CR。61 个文件迁为 Vitest 原生 import/发现，保留所有断言；另两项真实文件/进程候选留 3.3，详见 design。没有推进 React、资源或最终退役批次。

实际命令与结果：

- `pnpm install --offline --ignore-scripts` exit 0，三个新增 owner 依赖更新 lock；提示 connector dist bin 尚未构建、peer dependency warning，未因此改产品或构建产物。三个 owner 的 `createRequire(package.json).resolve("vitest")` 与 package version 均解析真实安装的 5.0.4。
- `pnpm --filter @sdable/quality test:vitest --project=apps/desktop --project=connectors/codex --project=previews/tauri --project=quality --exclude='**/vitest-execution.vitest.test.ts' --exclude='**/vitest-selection.vitest.test.ts' --exclude='**/run-store.vitest.test.ts' --maxWorkers=4`：61 files / 268 tests passed，16:15:14 开始，2.83s，exit 0。排除的三文件属于已验证框架契约组，不是本批迁移内容。
- `pnpm --filter @sdable/codex-acp test`：1 file / 4 tests passed，95ms，exit 0，证明包入口也使用同一原生配置。
- `node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false` exit 0；对应 tests 配置 exit 1，仅 `apps/desktop/src/lib/desktop.vitest.test.ts:121,122` 原有 TS2345，文件改名后错误身份未变，未改断言/skip 制造通过。
- 真实 `loadCatalog/validateDefinitions` diagnostics=[]；逐项展开所有剩余 Node args/glob，没有 `.vitest.test.ts` 命中。共有 18 个 Vitest steps（包含原框架契约组），Definition 的非 steps 字段与 coverage 不变。`inspectRunSelection` 重算 fast missing 0/stale 0，full missing 50/stale 10。
- `pnpm exec openspec validate adopt-vitest-native-execution --strict --json` exit 0（skip_specs 工程替换）；`node quality/checks/check-quality-boundary.ts` exit 0；`git diff --check` exit 0。

正式实际 consumer 通过既有 `startRun` 执行 full 范围下显式 `definitionIds:["copy"]`，report=false、1 worker、budget cpu=1/workers=1/memoryMb=1024，helperPath 使用主 Agent 刚核对可执行的既有 bundle-writer-lock，并由冻结复制，不声称本次重建 native helper。Run `2026-10-14T08-17-17-451Z-d1fa6319` 从 08:17:17.451Z 到 08:17:54.722Z，outcome=passed、completed=1/total=1、limitations=[]；copy 实际 1784ms、2 passed cases。原始 summary、material、receipt 保留在该 worktree `.test-results/runs/`。冻结完成前未修改源码/文档。

全量旧测试、React/资源迁移、完整 Core/Host、前端正式构建、native App、真实 Agent、Windows 未执行，仍留后续任务；已知 Host include 门禁与 full coverage 缺口不改称通过。测试/工程收束不等于 Ready、Human Accept、合并或发布。

主 Agent 独立验收补充（由主 Agent 返回）：16:18:39 开始实跑本批同一选择，61 files / 268 tests passed，3.02s；控制面 node tsc passed。主 Agent 独立比较 Catalog 移除 steps 后的全部内容与 HEAD 完全一致，确认 Definition 身份、coverage、条件、资源及 testSets 没有改变；剩余 Node args 实际 glob 未命中已迁移文件。施工 Agent 没有冒称自行重复这些命令。此时文件冻结，等待 fresh 独立 CR，未 commit。

## 第 3.1 批 fresh CR 构建入口遗漏修正（待主 Agent 验收）

fresh CR 发现 `connectors/codex/scripts/build-codex-acp.ts` 仍在 digest 与构建测试命令中引用已删除 `ContextObservation.test.ts`。这是本批迁移遗漏：真实 digest 在缓存命中判断前 ENOENT，build/package 路径均受影响；先前 61/268 与包 4/4 通过没有覆盖该消费者，不能将 CR 失败抹去。

本次只修改该脚本及本 Change design/verification。摘要改读 `ContextObservation.vitest.test.ts`，纳入 `quality/vitest.config.ts` 和根 `pnpm-lock.yaml`；构建内测试直接 `pnpm test`，复用 connector package 已有原生 project 配置。Context7 先 resolve 后 query 官方 v5.0.3 文档的 project/config CLI 用法，安装版本仍为 5.0.4，真实执行如下：

- `pnpm --filter @sdable/codex-acp test`：16:25:21 开始，1 file / 4 tests passed，113ms，exit 0。
- 从 `connectors/codex` 执行构建内完全相同的 `pnpm test`：16:25:49 开始，1 file / 4 tests passed，106ms，exit 0。
- `node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false` exit 0。
- 临时内存 probe 从实际脚本提取 `digestBuildInputs` 参数并调用真实函数：恢复旧路径即复现 ENOENT；使用修正后的 12 个真实输入成功计算 `3acd9974aa4e972a8594466c0ac09c64a1dc0e1b1852ce3b9ad00b48e91630fe`。这是实际读取/hash 边界，不是新增静态源码断言测试。首次 probe 误在 connector cwd 导入根相对模块，ERR_MODULE_NOT_FOUND；更正 cwd 后成功，不归为产品缺陷。
- 全仓只读核对 61 个删除旧测试名的非 Markdown 消费者：除本脚本外，`quality/cases/runner/execution.test.ts:380` 仍用旧 `change-detail-presentation.test.ts` 断言 Node 分文件共享；主 Agent 确认该旧架构断言留 3.3/4.1 owner 迁移，本批不修、不称其通过。`quality-boundary.test.ts` 是虚拟 fixture 路径，archive preview-plan 是历史材料，另两项命中仅为不同文件名子串，不机械修改。
- `git diff --check` exit 0。

没有执行需要 upstream npm ci 的完整 connector build/package，也没有证明构建产物或缓存命中端到端；本次只提供真实输入摘要及构建内相同测试入口证据。先前所有全量/native App/真实 Agent/Windows 和既有失败限制保持。文件冻结，施工 Agent 未 commit；主 Agent 独立验收与 fresh CR 待执行。

## 第 3.1 批主 Agent 最终验收与 fresh 复核

修正后主 Agent 从 connector cwd 独立执行构建内相同的 `pnpm test`，16:26:56 开始，1 file / 4 tests passed，108ms，exit 0；控制面与 connector owner 自身 `tsc --noEmit --incremental false` 均 exit 0。主 Agent 完成 61 个新旧文件逐项比较，除 clipboard 与 Cua 的已审查 mock/cleanup 适配外，仅测试 import 改变；未改断言。

另一全新 gpt-6.1-sol 独立 CR 只读复核后无阻塞 finding，确认原 P1 在摘要与构建执行两端均消除，并实际读取全部 12 项摘要输入成功。Catalog 非 steps 内容保持，4 项无显式 Catalog 绑定在基线也不存在，仍由原生发现执行，没有冒增 Scenario 证据。CR 没有冒称重跑测试或完整 upstream build/package。先前失败、全量、native App、真实 Agent、Windows 与既有 TS2345/Host/coverage 限度保留。本批工程提交不代表整体迁移完成、Ready、Human Accept、合并或发布。

# 第 3.2 批施工验证与限度（待主 Agent 验收）

在独立 worktree 的 codex/adopt-vitest / b1856817b 上完成本批，未 commit。22 个候选复核后实际迁移 19 个；3 个真实进程/构建候选留 3.3，详见 design。18 Node/SSR 原位置改用 .vitest.test.ts，startup 使用 .browser.vitest.test.tsx 原生 Chromium。8 处手工测试 esbuild 加载全部删除，不删除正式产品构建。Catalog 全部非 steps 内容与 HEAD 对比完全相等；首个框架契约 Vitest step 仍只有原 3 文件。两个既有原生 fixture 只补新配置输入复制，选择失败附 result/receipt 诊断，不改 reporter/reader/runner 协议。

## 实际执行与阶段结果

- 通过 Context7 resolve Vitest，使用官方 /vitest-dev/vitest/v5.0.3 分别查询 Browser projects/provider、custom commands/frame/screenshot；安装版本按本地 types 与真实执行确认为 5.0.4。没有 5.0.4 文档 ID，不冒称该文档版本。
- pnpm --filter @sdable/quality add -D @vitest/browser-playwright@5.0.4 exit 0；首次隐式 peer 安装了 Playwright 1.63 alpha，现有机器无其 chromium_headless_shell-1243，Browser 退出 1。随后 pnpm --filter @sdable/quality add -D playwright@1.62.1 exit 0，最终明确使用现有 1.62.1 / chromium-1234，lock 中无 1.63。两轮安装均提示 connector dist bin 尚未构建与 peer warning，本批没有因此构建或改产品。quality/package.json 原有依赖顺序已恢复，只有两个新增 dependency。
- quality createRequire.resolve 真实解析 vitest 5.0.4、@vitest/browser-playwright 5.0.4、playwright 1.62.1、@vitejs/plugin-react 6.0.5、react/react-dom 19.2.8。首次直接 resolve plugin-react/package.json 因 exports 未开放该 subpath 失败；改用公开包入口与真实包目录读取版本成功，没有新增 alias/hoist。
- 首次六文件 SSR/mock 实跑发现 chat-governance 6 条旧源码 regex 与 draft 2 条旧断言/路径失败。随后 18 文件原生首轮 106 passed / 17 failed；包脚本 cwd=quality 导致部分旧相对路径失败，另 entity 手工 esbuild 当时尚未删除。已统一原生 setupFiles 的 provide/inject repositoryRoot，并删除补充发现的 entity bundle，未改产品或旧断言。
- 一次 Python 构造测试 filters 的正则转义错误产生空字符串，误启动宽选择；通过 ps 定位后向自身 Vitest 进程发送 SIGINT 并等待结束，不能计作通过。后续脚本使用 inventory 的明确行选择，并 assert 恰好 18 个存在路径。
- 最终 18 文件命令为 pnpm --filter @sdable/quality test:vitest <18 个本批 Node 路径> --project=quality --maxWorkers=4 --reporter=json --outputFile=.test-results/batch32-final-node.json，完整实际展开命令见 .test-results/batch32-final-node.log。实际 18 files、129 registered tests、113 passed / 16 failed；change-deletion 另有 1 个 collection 失败（无执行 case）。这一轮 exit 1，不能称全绿。断言与失败清单见下文。
- pnpm --filter @sdable/quality test:vitest startup-error-presentation --project=quality-browser --reporter=json --outputFile=.test-results/batch32-final-browser.json exit 0，真实 Chromium 1/1 passed。保留原 800×600 布局、长诊断、复制拒绝与重试、inline secret 清理、execution revision 与新 identity reset 断言。此前 browser2 为总 30s timeout，browser3/4/5 通过 5s locator 诊断定位到 body screenshot：fixed dialog 不撑开 body，body 元素不满足可见性。改用原 Page.screenshot API 后 browser6 与 final 均通过；最终删除临时 5s 默认等待，保留失败阶段及原 cause 的日志。没有降为 SSR/jsdom。
- 原样从 HEAD 临时恢复 19 个旧 .test.ts，执行 node --test --test-reporter=tap <19 旧路径>，finally 删除临时旧入口。结果 131 tests / 108 passed / 23 failed，857.60ms，exit 1，证据 .test-results/batch32-head-node.log。该对照包含旧 bundle 解析失败、源码形状与旧路径失败；不能据此宣称新暴露的每条运行时失败都已有同一旧执行证据。
- node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false 多轮 exit 0；对应 tests 配置最终 exit 1，仅 desktop.vitest.test.ts:121,122 两处已登记 TS2345。直接 TSX 导入最初暴露参数属性和旧部分 fixture 的完整 props 类型，已在 tests 编译配置与测试边界收束，保留原运行时 fixture 字段。没有修改生产 TSX。
- 真实 loadCatalog/validateDefinitions diagnostics=[]；Node args 实际 glob 展开未命中 .vitest.test.*；inspectRunSelection 重算 fast missing 0/stale 0、full missing 50/stale 10。node quality/run-test-plan.ts coverage 成功生成矩阵；这不是全量测试通过证明。
- OpenSpec validate adopt-vitest-native-execution --strict --json、check-quality-boundary.ts、git diff --check 均通过；skip_specs 工程替换保持。Host include! source-size 既有门禁本批未重跑或修复，仍保留原已知失败。
- 全仓旧路径审计仅剩 execution.test.ts:380 的既有 Node 分文件共享断言（留 3.3/4.1）及 archive implementation-results.json 历史证据；没有对历史材料机械改名。本批 native 文件不再 import node:test/esbuild/pathToFileURL 或 data URL bundle。一个可选 TS AST 断言审计 probe 因安装 TypeScript 7 未提供预期 ScriptTarget API 失败；没有以该 probe 冒称自动断言等价通过，主 Agent 仍需 diff 审查。

## 本批配置失败的根因与回归验证

首次现有 vitest-selection 定向全组为 4 passed / 1 failed（29.79s）；compiled IDs 的真实 case 列表和 refs 正确，但 default/override selection status 为 incomplete。两轮最小诊断实跑保留 result 与原始 NDJSON：selectionModules 有额外 23 个 module，而最终 modules 只有目标 1 个。

已确认原因是本批新增的冗余 exclude 覆盖 Vitest 默认 node_modules 排除，宽 collection 因质量包 dependency symlink 收入额外模块；不是 reporter/reader 错判，也不是产品缺陷。Node include 只匹配 .ts，本来就不匹配 browser .tsx，因此删除该 exclude 即可恢复原生默认。没有增加过滤特判或改 3.0 协议。修正后 pnpm --filter @sdable/quality test:vitest vitest-selection.vitest.test.ts --maxWorkers=1，16:55:47 开始，1 file / 5 tests passed，10.17s，exit 0。

共享配置的正式 fixture 消费者定向命令为 SDABLE_TEST_BUNDLE_WRITER_LOCK=<existing executable helper> pnpm --filter @sdable/quality test:vitest vitest-execution.vitest.test.ts --testNamePattern='native facts survive' --maxWorkers=1，16:53:03 开始，1 passed / 2 未选中，121.26s，exit 0。该测试已有精确 file filter，因此修正前也未受宽 collection 影响；不能以其通过覆盖前述选择失败。本批没有重复昂贵 overlap 契约。

## 保留的旧设计/源码形状失败

| 文件 | 实际失败与影响 |
| --- | --- |
| authority-summary-pages | 1 case：旧 src/features/projects 路径 ENOENT；未验证该旧路径断言。 |
| change-deletion | collection：../../.. + path 缺 slash，实际 quality/..apps/... ENOENT；该文件未执行 case，不冒称 deletion coverage 通过。 |
| chat-governance | 6 cases：mutate_durable_turn、durableCorrectionAvailable、showPlanConfirmation、MCP approval shape、latestAgentTurn、agentConfigurationRequired 源码 regex 与当前实现不符。HEAD 对照同样失败，未扩查产品。 |
| draft-branch-confirmation | 2 cases：旧 ok(error) 不成立（当前 owner 使用 reportError）；旧 src/i18n 路径 ENOENT。HEAD 同样失败。 |
| entity-read-projection | 2 cases：删除旧 bundle 后真实 consumer 暴露原 fixture 缺 actionExecutions 的 TypeError；conversationAvailable 源码 regex 不符。前者在旧 HEAD 先被 bundle ./src 解析失败遮住，不能称旧运行已证明同一 TypeError。未补 payload 字段或改产品。 |
| error-projection | 1 case：SubagentDelegationConversation.tsx 源码形状检查失败；HEAD 同样失败。 |
| preview-lifecycle | 3 cases：旧生命周期函数形状、旧 src-tauri 路径、旧依赖步骤 regex；HEAD 同样失败。 |
| settings-startup | 1 case：旧 connect_agent_target 调用形状 regex；HEAD 同样失败。 |

这些失败按用户授权记录后绕过，全部产品断言保留（仅删除随旧 entity bundle 消失的 bundle 已产出检查），后续全量验证仍须报告，不能重标 passed。其他 10 个文件通过，真实 Chromium 通过。没有对这些旁支产品行为作根因修复。

## 正式冻结材料与真实 React/Browser 回执

helper 先经 X_OK 核对，使用主工作区现有 bundle-writer-lock 由既有 freeze 流程复制；没有声明本批构建 helper。

第一轮真实 startRun 选择 full + definitionIds:[markdown-rendering]、report=false、1 worker、budget cpu=1/workers=1/memoryMb=1024，Run 2026-10-14T08-50-43-527Z-7e7aef88 outcome=passed、6 cases passed、limitations=[]、prepare 45980ms、execute 3480ms。随后在同一冻结 material 通过既有 executeStep 跑真实 ChangeLifecycleActions TSX（1 passed）及 Browser（1 passed），均 cleanup.complete=true；两者单独的结果不冒称正式 Catalog Scenario 全套通过。

最终删除冗余 exclude 后重新冻结最终配置，Run 2026-10-14T08-57-18-930Z-b7764eff，08:57:18.930Z 开始、prepare 37445ms、execute 1833ms、cleanup 6ms；outcome=passed、实际 6 cases passed、limitations=[]。同一最终 material 经 executeStep 的 batch32-react 实际 1 passed（503ms），batch32-browser 实际 1 passed（1024ms），均 cleanup.complete=true。原 summary/material/cases receipt 与 batch32-react-verification.json、batch32-browser-verification.json 保留在该 Run。浏览器启动与组件/scss 加载真实来自冻结材料，未回指源码工作区。

本批未执行全量旧测试、完整 Core/Host、正式前端构建/native App、真实 Agent、Windows。Browser Mode 是真实 Chromium 测试，仍不能替代 installed native App、真实 Agent 或 Human 验收。3.2 未勾选，等待主 Agent 验收与 fresh CR；施工 Agent 未 commit，不代表 Ready、Human Accept、合并或发布。

## 第 3.2 批主 Agent 最终验收与 fresh CR

主 Agent 独立执行本批 18 文件：129 registered tests，113 passed / 16 failed，另 change-deletion collection ENOENT，exit 1；文件与失败清单和施工最终记录完全一致，未将旧问题改标通过。原始 JSON/log 保留为 .test-results/batch32-parent-node.*。真实 Chromium 独立复验 1/1 passed，原生选择契约 5/5 passed（18:20:28 开始，11.11s）；控制面 tsc exit 0。主 Agent 另核对最终冻结 Run 的真实 TSX/Browser 回执，独立比较 Catalog 非 steps 内容完全相等、旧 Node glob 无原生测试重叠。

全新 gpt-6.1-sol 只读 CR 未发现阻止提交的明确迁移回归，确认 19 个旧入口替换、浏览器 40 项断言保留、8 处手工加载退出、原生 mock/React root 清理与冻结配置消费者接线成立。该 CR 没有冒称重复运行矩阵。所有既有失败、完整 Core/Host、正式构建、native App、真实 Agent、Windows 未验证限制继续保留。任务允许记录旧设计失败后继续升级；本批工程提交不代表全绿、Ready、Human Accept、合并或发布。

## 第 3.3a 批施工与有界证据（待 fresh CR）

在 codex/adopt-vitest / 8dd28602d 的独立 worktree 实施冻结输入与构建准备 owner 收敛。三个旧 Node 测试原位置替换为 Vitest 文件；execution.test.ts 只给既有内部 connector fixture 声明相邻依赖并补 Current 检查，其完整迁移留后批。没有修改 3.0 原生选择/reporter 协议，没有推进 3.3b/4，没有任务分支 commit，等待主 Agent 与 fresh CR。

实际验证：

- Context7 先 resolve Vitest，再查询官方 /vitest-dev/vitest/v5.0.3 的 context.onTestFinished。真实执行版本 5.0.4，沿用现有安装，未重新安装或改变 lock。
- 从主工作区只读核对并复制既有 cargo-nextest 到本 worktree .test-results/tools/cargo-nextest；真实 --version 为 0.9.146 (8af696ddc 2026-09-21)，匹配 tools.json。这是既有 pinned 工具的字节复制，不是重建或新下载器。
- pnpm --filter @sdable/quality test:vitest application-build.vitest.test.ts artifact-current.vitest.test.ts material-cache.vitest.test.ts --project=quality --maxWorkers=1：18:29:54 开始，3 files / 6 tests passed，6.28s，exit 0。首轮 5 passed / 1 failed 是本批新增测试误写 Current 缺失错误文案；按既有“无法核对运行材料”契约修正测试，未改变生产错误语义。测试实际覆盖 owner 文件可执行 mode、原路径、缺失、字节变化后 Current 失效及冻结执行不漂移；Cargo case 实际编译并验证私有 target 的 build-script 输出。
- node --test --test-name-pattern='internal connector|nextest JUnit reports' quality/cases/runner/execution.test.ts：2/2 passed，1885.27ms。nextest 真实 Rust fixture 含成功/断言失败两个 leaf，结果分别 passed/failed；connector 实际子进程读取显式声明的冻结 dep.txt，源依赖改变后 Current 失效。没有把假 executable 当作真实 Rust 证据。
- node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --pretty false --incremental false：exit 0；tests 对应配置 exit 1，只有 desktop.vitest.test.ts:121/122 两处既有 TS2345。主 Agent 返回独立复验：18:32:55 开始，三文件6/6 passed，4.57s，--maxWorkers=2；control tsc exit 0。
- 真实 loadCatalog/validateDefinitions diagnostics=[]；剩余 Node args 真实 glob 与原生文件重叠=[]；inspectRunSelection fast missing 0/stale 0，full missing 50/stale 10。node quality/run-test-plan.ts coverage 成功生成矩阵，不等于全量通过。OpenSpec strict、check-quality-boundary.ts、git diff --check 均通过。material.ts 376 行、application-build.ts 68 行、execution.test.ts 792 行，没有触发900行门禁。

正式 Run 与原始材料：

- 真实 startRun full + definitionIds:[copy]、report=false、1 worker、budget cpu=1/workers=1/memoryMb=1024，helper 使用已核对的主工作区 bundle-writer-lock 并冻结当前字节；未声称本批重建。Run 2026-10-14T10-33-23-669Z-1ba9012d，10:33:23.669Z 至 10:34:10.602Z，outcome=passed、copy 2 cases passed、limitations=[]、prepare 44896ms、execute 1923ms、cleanup 5ms。在同一真实冻结 material 通过 executeStep 执行本批三项原生测试：6 cases passed、cleanup.complete=true。summary/material/receipts 与 batch33a-native-material.json 留在 .test-results/runs/该Run。后者是正式材料的 focused Step 证据，不冒称 application-configuration/test-workbench 整个 Definition 已通过。
- 隔离小 Catalog 的正式声明工具 Run 2026-10-14T10-34-22-513Z-0f5d9e52 outcome=passed，Definition declared-tool 实际2201ms、limitations=[]。material.artifacts.runtime 有 file-copy 路径 .test-results/tools/cargo-nextest，保留其真实消费者位置，digest=7a558b157d164ab4fb6cb1a48cbac5a57b7b8ad99f5d3492eb6eda64faf91df0。真实 nextest 在该 material/source/consumer 编译并运行 declared-tool-consumer::declared_tool_runs_real_rust，1 passed / 0 skipped；stderr/declared-tool-01.log 保留真实编译和leaf输出。该 Run 使用 process adapter，其正式receipt是step粒度，不能冒称 Rust adapter leaf receipt；真实 adapter leaf 由前述 execution 定向测试证明。
- 同一隔离小 Catalog 的 Run 2026-10-14T10-34-25-261Z-55792204 outcome=failed，missing-owner 结果 environment-unavailable，reason=Missing prerequisite file .test-results/tools/missing，duration=0；这是预期拒绝证明，不改标 passed。两个 Run 的目录均在 .test-results/batch33a-formal-source/.test-results/runs/，完整命令脚本为 .test-results/batch33a-formal.mjs，汇总 .test-results/batch33a-formal.json。临时夹具装配阶段缺fast测试集、supplemental策略输入及有效policy、继承父Cargo workspace、Current probe未传实际helper身份的失败均已纠正；原始失败Run保留，不作为产品缺陷或通过证据。

测试使用 Vitest 原生 onTestFinished 清理临时目录与环境；最终冻结 Step cleanup.complete=true。没有新增 registry/schema/持久版本，conditions.files 仍是产物准入而非按需build请求。外部 Provider 相邻依赖闭包未被证明，本批不冻结外部父目录。完整Core/Host、全量旧测试、native App、真实Agent、Windows未执行；既有Host lib.rs include门禁、React16失败+1 collection、full coverage缺口与两处TS2345保持。工程验证不代表 Ready、Human Accept、合并或发布，3.3整体保持未勾选。

### 3.3a 主 Agent 最终验收与独立 CR

主 Agent 已独立核对正式 Run/focused Step 的原始结果、声明 nextest 的 file-copy artifact 和缺失输入的 environment-unavailable；Catalog 去 steps 后仅 test-workbench.conditions.files 增加 .test-results/tools/cargo-nextest，其余字段与 HEAD 严格相等。全新 gpt-6.1-sol 静态 CR 未发现阻止提交的明确回归，确认实际消费者、显式文件冻结/Current/模式边界和三项旧执行入口退出。CR 未重跑矩阵或冒称独立重读全部原始材料；相关执行证明来自上述实际命令与主 Agent 核对。所有既有失败、外部 Provider 闭包及未验证层保持。工程提交不等于全量迁移完成或 Human Accept。

## 第 3.3b 批施工冻结与实际证据（待主 Agent 验收/fresh CR）

基于 d856db74f 的独立 codex/adopt-vitest worktree，23 个文件实际清单见 inventory 末节。没有修改主工作区、SDK 产品、Runner 3.0 协议或 3.3a 冻结逻辑。施工 Agent 未 commit，3.3 整体保持未完成。

- Context7 先 resolve Vitest，再查询官方 /vitest-dev/vitest/v5.0.3 的 context.onTestFinished；安装实际为 5.0.4，不冒称有 5.0.4 文档。真实类型/执行复核原生清理和 options。
- 首次 pnpm install --offline --ignore-scripts exit 0，暴露 optional Browser peer 被重新选择为 Playwright 1.63 alpha。随后保留 HEAD 已验收 1.62.1 的 snapshot，仅加入 tooling/build importer 的 Vitest 5.0.4；pnpm install --offline --ignore-scripts --frozen-lockfile exit 0（280ms）。最终 lock diff 只有 3 行 importer 新增，没有 snapshot 版本漂移。首次安装仍有既有 connector dist bin 缺失及 peer warning，没有为此扩建产品。首次测试与重新安装存在时间接近，不当作最终稳定依赖证明；最终矩阵另跑。
- quality、tooling/build、previews/tauri 的 createRequire(package.json).resolve("vitest") 均解析实际 5.0.4。control tsc 和 tooling/build/tsconfig.node.json tsc exit 0。最终 quality/tsconfig.tests.json exit 1，仅 desktop.vitest.test.ts:121/122 两处已知 TS2345；原始记录 .test-results/batch33b-final-tests-typecheck.log。
- 首轮 .test-results/batch33b-native.json 与稳定依赖但旧 shim 的 batch33b-final-native.json 均为 23 files / 108 tests，105 passed / 2 failed / 1 skipped。真实原始展开命令/log 与 JSON 保留，不能重标通过。
- HEAD 两文件原样临时恢复并执行 node --test --test-reporter=tap，finally 删除临时旧入口：10 tests / 9 passed / 1 failed，3359.76ms，exit 1，batch33b-baseline.log。module-errors 同一 get_accept_progress 断言失败；SDK 两 case 通过。相同 pnpm exec node 环境只选 SDK staging rejects，1/1 passed，batch33b-baseline-pnpm.log。因此 SDK 不能称旧基线失败。
- SDK 差异根因及修法见 design 末节。直接官方 CLI 对照 2/2 passed（18:47:20，2.42s），batch33b-sdk-direct-cli.log。三路解析 probe 的首轮括号笔误只产生诊断失败，未作为证明；修正后 Node、直接 CLI、shim 均执行 probe。Vitest 默认未展示 console，改为显式路径 JSON：batch33b-probe-direct.json 的 NODE_PATH=null、existingCandidates=[]；batch33b-probe-shim.json 包含 pnpm 注入路径，existingCandidates 指向真实 @ubjs/node@0.31.0-3。原命令和结果见 batch33b-resolution-probe-final.log、batch33b-resolution-probe-paths.log。临时 probe 测试入口已删除，正式冻结 source 核对不含该文件。
- 最终官方 CLI 包入口矩阵：pnpm --filter @sdable/quality test:vitest <本批23真实路径> --maxWorkers=3 --reporter=json --outputFile=.test-results/batch33b-final-native-cli.json，完整命令见同名 log；18:48:55.947 开始、约32.72s，23 files / 108 registered tests，106 passed / 1 failed / 1 skipped，exit 1。SDK 2/2、Vite build 2/2、历史 producer/SQL、npm/Verdaccio 等实际执行。唯一失败是 module-errors 的 native AST 声明范围 get_accept_progress 旧断言，真实 Cargo owner已返回；与 HEAD 同一失败，不调查或修复产品。Tilt 仍因 stage Tilt before this artifact check 而 skipped，没有新增 skip 或修改断言制造通过。
- pnpm --filter @sdable/codex-acp test 使用同一官方 Node CLI：18:49:22 开始，4/4 passed，159ms，batch33b-connector.log。更新 project 后既有 vitest-selection 5/5 passed（18:44:05，12.80s），batch33b-selection.log；未重复昂贵 3.0 矩阵。所有当前包 Vitest 启动器审计仅 root 转发、quality 与 connector 两个 direct CLI，无剩余包 shim 消费者。
- loadCatalog/validateDefinitions diagnostics=[]；Catalog 去 steps 后与 HEAD 严格相等，真实 Node glob overlap=[]；inspectRunSelection fast missing0/stale0、full missing50/stale10，batch33b-catalog.json。首次检查脚本读取大 Catalog 超出 execFileSync 默认 maxBuffer 导致 ENOBUFS；仅将诊断脚本 buffer 调整到4MiB后复核通过，没有产品改动。node quality/run-test-plan.ts coverage 成功生成矩阵，非全量通过证明。OpenSpec strict、quality source boundary、git diff --check 通过；旧可执行路径引用审计无命中，历史文档/producer字节保留。

正式冻结 Run 与同材料 consumer：

- .test-results/batch33b-native-material.mjs 经既有 startRun 选择 full + definitionIds:[copy]，report=false、workers=1、budget cpu1/workers1/memory1024；helper 使用只读核对的主工作区既有 bundle-writer-lock 字节，不声明本批重建。
- Run 2026-10-14T10-49-23-297Z-3a387ca4：10:49:23.297Z 开始，outcome=passed、copy 实际2 cases passed、limitations=[]，prepare44814ms、execute2507ms、cleanup6ms。summary/material/receipts 均保留。
- 同一 material 通过既有 executeStep 选择 application-build-context6、build-frontend2、stage-cua-sdk2、session-history-provenance2、storage-native-historical-producer1：真实13 cases passed，cleanup.complete=true。原结果与输出保留在该 Run 的 batch33b-native-material.json；外部原命令汇总为 .test-results/batch33b-native-material.log。SDK 缺失/版本变更/不支持条件均在第二case原断言中执行；Vite实际构建、sqlite3历史SQL、native历史producer实际消费冻结材料，没有回指源码工作区。此 focused Step 不冒称整个 application-configuration/catalog/release-framework Definition 已通过。

既有 Host lib.rs include门禁、React16失败+1 collection、full coverage50missing/10stale、desktop两TS2345保持。未执行完整 Core/Host、全部剩余旧测试、installed native App、真实 Agent 或 Windows；测试原生迁移与正式材料 consumer 证据不能替代这些层。未发生 Ready、Human Accept、合并或发布，等待主 Agent独立验收与 fresh CR。

### 3.3b 主 Agent 独立验收

主 Agent 反馈独立官方 CLI 矩阵于18:52:11.934开始，实际23文件、108 tests / 106 passed / 1 failed / 1 skipped，与施工最终完全一致；原始 .test-results/batch33b-parent-native-cli.json。唯一失败仍为 get_accept_progress 的 native AST scope in ERROR_CODES 旧断言，不是 SDK 迁移回归，也未重标通过。主 Agent 独立 control tsc exit0、Catalog去steps后与HEAD严格相等，并直接读取正式Run summary及同材料13cases全部passed、cleanup.complete=true。施工冻结等待fresh CR；没有继续修改测试或推进后批，尚未commit。

### 3.3b 独立 CR 与工程收束

全新 gpt-6.1-sol 只读 CR 逐项比对 23 个迁移文件与 HEAD，未发现阻止提交的明确回归；确认原断言、fixture 和历史验证未削弱，旧执行入口退出，原生清理与有限 timeout、owner 依赖/配置/Catalog 接线成立，lock 无 snapshot 漂移。共同入口直接调用官方 vitest.mjs，没有修改 SDK 产品或 license fixture。CR 为静态审查，没有冒称复跑测试或正式 Run。主 Agent 已完成上述独立执行与原始回执核对，并审查本批 staged diff 后提交；106 passed / 1 failed / 1 skipped、完整 Core/Host、native App、真实 Agent、Windows 等边界继续保留，工程提交不是全量迁移完成或 Human Accept。

## 第 3.3c 批施工冻结与实际证据（待主 Agent / fresh CR）

基线 ec4f7a76b，隔离worktree。23个旧Node入口同位置替换，原断言保留，未修改产品SDK、Core/Host或共享Runner协议。施工Agent不commit，3.3仍未完成。

- frozen-lockfile离线安装exit0、13.1s；lock仅service-runtime importer增加3行，无snapshot重选；既有connector dist bin warning保留。
- 首轮遗漏build-app-runtime准备顺序，Host编译缺notices/MCP runtime，首轮矩阵116registered/77passed/30failed，另9个compiler用例hook失败未执行。batch33c-native.json/log及batch33c-host-build.log保留，缺Host不称旧基线。首次未设jobs的Cargo已自然exit101，无存活cargo/rustc，未全机kill。
- 按既有owner先运行application-build-context --env test run node apps/desktop/scripts/build-app-runtime.ts exit0；再CARGO_BUILD_JOBS=2经同owner执行cargo build --manifest-path apps/desktop/host/Cargo.toml --no-default-features --jobs 2，exit0、1m40s。batch33c-app-runtime.log及batch33c-host-build-final.log保留。真实Host来自当前worktree，未复制主工作区Host。
- 最终官方CLI矩阵命令见batch33c-final-native.log，CARGO_BUILD_JOBS=2、当前worktree writer helper、maxWorkers2；2026-10-14T11:08:31.582Z开始、90.90s，23files/116tests/115passed/1failed/0skip，exit1。

| 文件 | passed | failed |
| --- | ---: | ---: |
| `packages/service-runtime/src/process-group.vitest.test.ts` | 2 | 0 |
| `quality/fixtures/fake-cua-sdk.vitest.test.ts` | 0 | 1 |
| `quality/cases/contracts/host-task-boundaries.vitest.test.ts` | 9 | 0 |
| `quality/cases/contracts/native-capabilities.vitest.test.ts` | 6 | 0 |
| `quality/cases/contracts/native-channel-lifecycle.vitest.test.ts` | 6 | 0 |
| `quality/cases/contracts/preview-runtime-resources.vitest.test.ts` | 2 | 0 |
| `quality/cases/contracts/preview-startup.vitest.test.ts` | 11 | 0 |
| `quality/cases/contracts/preview-window-identity.vitest.test.ts` | 8 | 0 |
| `quality/cases/contracts/tauri-application-identity.vitest.test.ts` | 4 | 0 |
| `quality/cases/contracts/tauri-preview-window-management.vitest.test.ts` | 11 | 0 |
| `quality/cases/runtime/preview-tauri/error-diagnostics.vitest.test.ts` | 12 | 0 |
| `quality/cases/runtime/preview-tauri/preview-agent-indicator.vitest.test.ts` | 4 | 0 |
| `quality/cases/runtime/preview-tauri/provider-writer-lock.vitest.test.ts` | 1 | 0 |
| `quality/cases/runtime/service-bundle/environment.vitest.test.ts` | 6 | 0 |
| `quality/cases/runtime/service-bundle/host-cascade-exit.vitest.test.ts` | 1 | 0 |
| `quality/cases/runtime/service-bundle/managed-json.vitest.test.ts` | 3 | 0 |
| `quality/cases/runtime/service-bundle/native.vitest.test.ts` | 3 | 0 |
| `quality/cases/runtime/service-bundle/operation.vitest.test.ts` | 5 | 0 |
| `quality/cases/runtime/service-bundle/publication.vitest.test.ts` | 2 | 0 |
| `quality/cases/runtime/service-bundle/shell.vitest.test.ts` | 5 | 0 |
| `quality/cases/runtime/service-bundle/state.vitest.test.ts` | 2 | 0 |
| `quality/cases/runtime/service-bundle/storage-formats.vitest.test.ts` | 2 | 0 |
| `quality/cases/runtime/service-bundle/storage-maintenance.vitest.test.ts` | 10 | 0 |

唯一失败为fakeSDK消费者读取observation.json，但原fixture写process.json的ENOENT。原样HEAD旧Node入口临时恢复执行node --test，同一1/1失败（batch33c-fake-baseline.log），finally删除；按授权记录，不修旁支、不改断言。native-channel首轮5s超时，显式有限60s后单独5/6，首case仍timeout；原样HEAD只选该SDKcase31.1s通过（batch33c-channel-baseline.log）。最终稳定完整矩阵6/6通过，保留早期非最终负载诊断，不宣称SDK根因修复。

真实SDK/daemon、Host compiler/Clippy9例及拷贝E0382、Host资源启动停止、TERM-resistant/foreign identity/新generation恢复均实际执行。control tsc exit0；tests tsc exit1仅desktop:121/122两处旧TS2345，batch33c-control-typecheck.log和batch33c-final-tests-typecheck.log保留。Catalog diagnostics=[]、非steps与HEAD严格相等，真实Node glob overlap=[]；fast missing0/stale0，full missing50/stale10，见batch33c-catalog.json/selection-audit.json。coverage成功生成矩阵，不是全量通过。OpenSpec strict、quality/checks/check-quality-boundary.ts、diff --check通过。首次误写scripts/check-quality-boundary.ts产生MODULE_NOT_FOUND，正确入口已重跑通过。最大本批测试387行，无900行触发。

### 正式冻结资源代表

首次Run 2026-10-14T11-08-56-618Z-88be2195因施工Agent并行文档编辑和临时旧基线入口触发Source file set changed while freezing material，保护正确拒绝，无case，原始summary/log保留。随后停止源码/文档编辑并删除临时旧入口后重跑。

最终Run 2026-10-14T11-11-02-419Z-a5e70a77，11:11:02.419Z至11:11:42.736Z，现有startRun full+[copy]、workers1、report=false、budget cpu1/workers1/memory1024，outcome=passed、copy2cases passed、limitations=[]，prepare38006ms/execute2196ms/cleanup6ms。既有主工作区writer helper字节经freeze复制，不声明本批重建helper。

同一material通过现有executeStep执行error-diagnostics/operation/storage-maintenance/process-group/provider-writer-lock五文件，真实30cases passed、cleanup.complete=true/errors=[]。Run目录保留summary/material/receipts与batch33c-native-material.json；脚本与命令见.test-results/batch33c-native-material.mjs、batch33c-native-material-final.log。成功、body失败释放、timeout不执行、跨进程lease、staging及显式retry/存储失败恢复由原断言执行。此focused Step不是整个Core/Host/preview-window-native Definition证明，也不是冻结Host证明；Host CLI/compiler证据单列为当前worktree矩阵。冻结source核对不含临时旧native-channel入口。

完成后进程审计无本批SDK/daemon/compiler临时路径对应残留，未停他人进程。历史producer字节未改。完整Core/Host全套、全部剩余旧测试、installed native App、真实Agent、Windows未执行；既有include门禁、React16失败+1collection、full coverage缺口和两处TS2345保留。工程验证不代表Ready、Human Accept、合并或发布。

### 3.3c 主 Agent 独立资源复验与准备缺口

主Agent于19:12:01.093开始独立执行preview-startup、service-bundle/operation、managed-json三文件19/19passed（batch33c-parent-resources.json），control tsc exit0，Catalog非steps严格相等，独立读取最终23文件115/116原JSON。

window-management实际两处调用preparedResource，preview-window-native Definition没有Host build step或condition，原Node路径同样如此，是既有独立Definition准备缺口；工作区已准备Host的通过不能证明该Definition独立冻结全套可执行。本批不新增脚本名猜测或准备协议，最终full保留真实影响。

### 3.3c 独立 CR 与工程收束

全新 gpt-6.1-sol 只读 CR 比对全部23个迁移文件，未发现阻止本批提交的明确可达回归；原断言、真实owner、资源生命周期与失败清理保持，Catalog非steps与HEAD严格相等，lock仅增加importer三行。CR为静态审查，未重跑昂贵矩阵。主Agent另直接读取正式Run/focused Step的30cases passed与完整清理，并逐字节比较五个执行测试、quality/vitest.config.ts、service-runtime/package.json及lock与冻结source相等。主Agent在上述独立19/19、控制面tsc及原始材料核对后审查staged diff并提交；fakeSDK旧失败、独立Definition准备缺口、旧类型/coverage失败及未执行层继续保留，未宣称全绿、Ready、Human Accept、合并或发布。

## 第 3.3d 批施工与冻结准备（待主 Agent / fresh CR）

基线 a63b60b45，唯一写入隔离worktree，六文件及实际native-host消费者范围见inventory。Context7先resolve Vitest，再查官方v5.0.3的test options/context.onTestFinished逆序清理及CLI no-file-parallelism；安装5.0.4，不冒称存在对应版本文档。

首轮原生矩阵六文件8registered/3passed/0failed/5skipped，MCP schema当前源码匹配成立，无需旧Node失败对照。npm真实HTTP包括redirect/direct-source/alias/offline/cache缺失/显式恢复断言；MCP实际生产sidecars构建、stdio discovery/annotations/error传播与内存schema验证均执行。原生三文件5case默认skip是显式授权边界，不代表native App/真实Agent通过。

首次tests tsc发现Vitest skip布尔投影、hook返回boolean及新增once import的接线错误，均在测试所属边界修正；最终tests tsc仅保留desktop.vitest.test.ts:121/122两处既有TS2345，control tsc exit0。原始日志batch33d-tests-typecheck.log和batch33d-final-tests-typecheck.log保留，不修无关产品。初次Catalog诊断脚本误把loadCatalog封装当catalog，已改读其catalog字段，非产品失败。

最终Catalog diagnostics=[]，非steps与HEAD严格相等，真实旧Node glob与迁移文件overlap=[]；fast missing0/stale0，full missing50/stale10，见batch33d-catalog.json和selection-audit.json。coverage成功生成矩阵，非全量通过证明。OpenSpec strict、quality source boundary通过。正式冻结前暂停源码与Change文档写入；正式Run和Host编译结果由后续原始回执及父级验收补记，不能提前声明通过。

完整Core/Host、installed native App、真实Agent、Windows及全量旧测试未执行；历史include/React/coverage/两处TS2345边界继续保留。工程施工不代表Ready、Human Accept、合并或发布。

### 3.3d 主 Agent 验收与正式执行证据

施工静稳复验于2026-10-14T11:26:50.379Z开始，3.402s，六文件8registered/3passed/5skip/0failed（batch33d-stable-native.json）；父级独立同六文件矩阵也为3passed/5skip/0failed（batch33d-parent-native.json，11:25:39.482Z），control tsc exit0。当前worktree Host经application-build-context --env test执行cargo check --manifest-path apps/desktop/host/Cargo.toml --no-default-features --jobs 2，exit0、1m59s，33既有warnings保留。

正式Run 2026-10-14T11-24-54-918Z-13e1eccb，11:24:54.918Z至11:25:38.878Z，copy2cases passed、limitations=[]；同material由既有executeStep执行npm/MCP三文件3cases passed、5512ms、cleanup27ms、complete=true/errors=[]，原始结果保留在Run目录batch33d-native-material.json。父级亲读summary与该Step，并独立逐字节比较六测试、native-host、config、Catalog九项与material/source完全相等；当前和frozen均不含旧六入口。Catalog非steps由父级与HEAD严格比较相等。该focused Step不是完整Definition、installed native App或真实Agent证明。

另一次施工矩阵batch33d-final-native.json在11:23:45出现MCPannotations60000ms timeout，恰与Host编译及父级矩阵并行，原因尚未确认；不能把时间关联说成已证实根因或旧基线失败。原断言和timeout未改，父级矩阵、冻结消费者及后续静稳复跑均通过，保留该次失败原始材料。后续全量仍需观察，不能以复跑抹去失败。

本批完成父级验收，正在fresh独立CR；既有全量coverage、类型、React和include门禁失败继续保留，原生opt-in跳过不等于验收通过。

### 3.3d 独立 CR 与工程收束

全新 gpt-6.1-sol 静态CR逐行比对六个迁移测试、Host消费者、Catalog和Change文档，未发现明确可达且阻止提交的回归。原断言与opt-in保持，资源按取得顺序注册并逆序清理，MCP仍为生产owner构建和真实stdio，Host一次官方CLI串行发现三个文件，无旧聚合入口。CR没有重复昂贵测试或执行真实前台；MCP超时原因未确认、既有类型与coverage缺口保留。主Agent在上述独立执行及材料核对后审查staged diff并形成仅本批工程commit，不代表合并、Ready、Human Accept或发布。

## 第 3.3f 批维护生成器施工（待父级验收 / fresh CR）

基线 e46cf731c，唯一写入隔离 worktree。prompt、application 适用性/源校验/不可变后缀与 Catalog step 统一关闭旧 Node producer。新材料为 hash.vitest.test.mjs，绑定原生 quality project；旧生成绑定显式不适用，历史材料不删除或迁移。service/live 同位置替换，业务原断言保持，onTestFinished 逆序清理。类型扫描保留旧历史生成材料豁免并新增原生后缀，不将旧材料收入新发现。

Context7 先 resolve Vitest，再查官方 v5.0.3 的原生 import/include/lifecycle（安装实际 5.0.4，不冒称有对应版本文档）。临时仓库复用当前官方配置、setup、browser-command imports和实际 quality owner 依赖；官方 vitest.mjs 直启，不借 shim、alias、hoist、bundle 或 registry。真实生成源码执行、旧后缀 no files、旧 Node 输出拒绝已加入所属契约，非产品新 Scenario。

- 初始两文件矩阵通过；加入类型扫描及退役协议契约后 batch33f-final-native.json/log 为 3 files / 34 registered / 33 passed / 1 live 默认 skip / 0 failed。后续稳定复跑 batch33f-stable-native.json/log 同样 33/34 passed、1 skip、0 failed。服务实际执行 26 cases，类型检查契约 7 cases。
- control 正确入口 quality/tsconfig.node.json exit0（batch33f-control-typecheck-final.log / batch33f-final-control.log）；首次误写不存在 tsconfig.control.json，原失败保留。测试类型检查最终仅 desktop.vitest.test.ts:121/122 两处既有 TS2345，batch33f-final-tests.log；本批曾在 counterexample.error 已缩窄为 undefined 后读 message 产生 TS2339，已在诊断字段接线修正，未触及产品。
- Catalog diagnostics=[]、去 steps 后与 HEAD 严格相等、真实旧 Node glob overlap=[]，batch33f-catalog.json / audit.log。fast missing0/stale0，full missing50/stale10及其他原生材料/环境限制保留，selection-audit.json。coverage、OpenSpec strict、quality source boundary与 diff check 通过，不代表全量测试通过。
- 第一次维护 live 自动审批拒绝：认为可能外传仓库派生材料，授权未明确 payload/destination。随后无网络注入 invokeAgent 审计实际 prompt（batch33f-payload-audit.json/log）：2207 bytes，仅合成 demo/Double values Scenario，definitions=[]；自有文件为合成 Spec/lib/test/Catalog/fake lock helper与工程配置复制，quality/node_modules 为运行依赖 link，非 prompt 内容，无主产品源码/Spec、凭据或用户材料。带同一证据通过原 exec 审批渠道重试获准，没有更换工具绕过。
- 初始父级把施工 Agent 模型要求误用于 live，gpt-6.1-sol 两次实际调用均被 Provider 400 invalid_request_error 拒绝：The 'gpt-6.1-sol' model is not supported when using Codex with a ChatGPT account. batch33f-live.log 与 batch33f-final-live.log 保留，未生成新源码或取得三段执行证据。第二次请求在父级纠正到达前已启动。最终 live 恢复原有 gpt-6-sol，生产默认保持，不引入模型 fallback；本施工 Agent 模型要求与产品 live 消费者模型明确分开。prompt/task 落盘仅是验收证据，不改生产 Agent 协议。

正式冻结与原模型真实 Agent 结果后续按原始回执补记。fake lock helper不证明原生WriterLease。完整Core/Host、installed native App、Windows及所有剩余旧测试未执行；既有React/include/coverage/类型边界保留。尚未commit，不代表Ready、Human Accept、合并或发布。

### 3.3f 原模型真实 Agent 验收

保持原 `gpt-6-sol` 模型，经同一 exec 审批渠道启动官方 CLI：`SDABLE_MAINTENANCE_LIVE=1 node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project=quality quality/cases/maintenance/live.vitest.test.ts --maxWorkers=1 --reporter=verbose`。2026-10-14 19:41:10 本地开始，42.80s，1/1 passed，batch33f-original-model-live.log。维护 task `f2e60d6c-ce58-48ca-9645-d8abb669efe2` completed，生成 `quality/generated/724e6984351c2a1d7f3e17b2da54583ad878c31bd3452d03369d4d226f677233.vitest.test.mjs`，命名 Vitest test与真实 double(2)==4断言。

独立官方 CLI 三段：原实现1/1 passed、exit0；将 double 改为返回5后1/1 failed、exit1，原始错误 `5 !== 4`；恢复乘2后1/1 passed、exit0。fixture `sdable-maintenance-9eScog` 保留，prompt.txt、agent-output.json、task.json、execution.json与 positive.log/negative.log/restored.log 原始证据另保存 `.test-results/batch33f-live-evidence/`。反例失败是预期证伪，未重标通过。该证据证明本批维护生成/原生执行闭环，不证明真实产品 Scenario、原生 WriterLease或installed App。先前6.1模型两次400及第一次审批拒绝仍保留。

本批所有源码与文档写入现暂停，随后通过既有 startRun 冻结copy材料并用同material执行维护service；原始Run回执由父级补记，不能以此段提前声明freeze通过。


### 3.3f 父级验收与独立 CR

父级独立执行维护 service 与类型发现原生测试，33/33 passed（.test-results/batch33f-parent-mechanical.json）；quality/tsconfig.node.json 的 tsc --noEmit exit0。排除 steps 后，Catalog 与 e46cf731c 完全一致。正式 Run 2026-10-14T11-42-47-674Z-56edd113 的 copy Definition passed、limitations=[]；同一 material 执行维护 service 26/26 passed，cleanup.complete=true、errors=[]。父级读取原始结果，并逐字节核对 agent/application、maintenance fixture/service/live、typecheck 实现与测试、Vitest config、Catalog 共9个文件均与该 material/source 相同。

真实 Agent task f2e60d6c-ce58-48ca-9645-d8abb669efe2 使用原测试模型 gpt-6-sol，生成 724e6984351c2a1d7f3e17b2da54583ad878c31bd3452d03369d4d226f677233.vitest.test.mjs。父级核对 .test-results/batch33f-live-evidence 内全部 manifest 摘要与原始日志：positive 1/1 passed exit0；counterexample 以 5 !== 4 的真实断言失败 exit1；restored 1/1 passed exit0。前两次错误指定 gpt-6.1-sol 的 Provider 400 记录不改写为通过。独立 fresh gpt-6.1-sol CR 无 actionable findings；未重复调用 Provider。该证据限于合成 Scenario 的真实生成与 Vitest 执行，不证明原生 WriterLease、installed App、Human Accept 或全量测试。主 Agent 完成 staged diff 审查后进行本批工程提交。


## 第3.3e / 4.1 尾批施工与冻结准备（待父级 / fresh CR）

基线7c6945777，唯一隔离worktree施工。最后19旧Node入口同位置替换，Current Catalog 7个末尾Node step及schema/生成类型同步退出；nodeFiles、Node并发override、node-reporter、sharedNodeFiles/stepUnits、旧counts.tests与NODE_TEST_CONTEXT接线删除。历史Recorded类型与Run schema独立保留；没有升级schemaVersion或修改历史producer字节。没有产品行为改动或新增Scenario，Catalog非steps与HEAD严格相等。

首次统一写入自动审批拒绝，理由称未见明确全仓迁移/删除授权及批量正则风险；该命令未执行、没有改动。随后只读核验直接user既有授权，仍通过原exec审批渠道重试，并收窄为显式19文件清单、旧文本与匹配次数断言、当前clean隔离worktree下有限补丁，获准后执行。未换工具绕过审批。

Context7先resolve Vitest再query官方v5.0.3 test options/onTestFinished逆序清理（安装5.0.4，不冒称有对应版本文档）；Playwright另先resolve再query官方CLI，实际本机包确认@playwright/test/cli.js。每个资源清理由原owner原生hook执行；没有新registry或fallback。execution测试从792行收至697物理行，没有900行触发。包依赖/lock不变。

- 首轮显式19文件：167 registered / 161 passed / 6 failed / 0 skipped，batch33e-initial-native.json/log，原始结果保留。
- 其中2条Playwright fixture失败为临时symlink目录调用pnpm .bin shim，相对路径落到不存在的邻接node_modules/.pnpm。沿最近fixture责任边界改为已支持的Node直接官方CLI；原真实assertion与同step独立output tree断言保持，focused两条passed，另外34条未选择（batch33e-playwright-fixture.json/log）。没有改生产Playwright adapter兜底。
- 最终19文件官方CLI于2026-10-14T12:04:21.719Z开始：167 registered / 163 passed / 4 failed / 0 skipped，exit1；完整参数和日志由batch33e-focused.mjs、batch33e-final-native.json/log保存。4个失败：enum-mapping独立rustc fixture编译返回1；preview-fixtures的library-empty/evidence-long读取根src/fixtures路径ENOENT；test-catalog将完整ScenarioBasis与Current强制相等，遇到既有project-window变更差异。三份原样HEAD旧Node源码在同目录临时入口按名称过滤实际执行，分别复现1/2/1失败，finally删除临时入口；batch33e-baseline-*.log保留。未改旧断言、补Catalog快照或修无关产品。
- 受影响原生4文件矩阵首次exit0、39/39 passed，开始11:57:25.557Z，batch33e-native-contracts.json/log。maintenance service26case、native-execution3case、selection5case、scenario-evidence5case；native-execution合计238.18s，既有单case180s未提高。包含真实fault matrix、stdout expectation失败但native leaves成功、独立attempt、取消/强杀清理、v3旧Node历史重建，以及维护旧绑定拒绝；不是仅synthetic reporter证明。中途只读ps确认第二fixture Run在推进，未重跑刷绿。
- control tsc初次发现source-inputs去glob后root未使用，tests另发现旧unitLeaves import未使用；所属接线已修正。最终quality/tsconfig.node.json通过，quality/tsconfig.tests.json仅保留desktop.vitest.test.ts:121/122两处旧TS2345。batch33e-control-{initial,final}.log、batch33e-tests-{initial,final}.log保留。原有两个错误未重标通过。
- generate-types.ts --check、OpenSpec strict、quality source boundary、diff --check通过。首次直接运行coverage-report.ts只导入模块没有输出，已改用正式run-test-plan.ts coverage入口生成1676 Scenario矩阵；不把空输出当coverage证明。Catalog diagnostics=[]，非steps与HEAD严格相等，无当前node-test binding和旧Node glob overlap；fast missing0/stale0，full missing50/stale10，batch33e-catalog.json/selection-audit.json/audit.log。coverage成功生成不代表全量通过。

历史保留清单与Playwright/browser esbuild装配边界见inventory。真实Agent不重复Provider调用，沿用3.3f合成Scenario真实生成及退出码0/1/0的正例、反例、恢复闭环；不证明本批产品Scenario、原生WriterLease或installed native App。完整Core/Host/全仓Catalog与Windows未执行，旧React/include/coverage/typecheck失败继续保留。没有提交、合并、Ready或Human Accept。

正式冻结前完成本段文档和源码写入。拟直接执行真实test-workbench Definition，消费其既有nextest条件声明，不引入猜测准备；exactRunId、原始summary/material/receipt由后续实际结果交付父级，不能提前声明formal通过。施工此后停写，父级统一独立验收、fresh CR及工程commit，最后再启动全量。

### 3.3e / 4.1 父级验收与独立 CR

父级于2026-10-14T12:09:33.738Z独立执行Catalog repository、run-store、workbench execution-options三个文件，13/13 passed（batch33e-parent-native.json/log）；control tsc exit0（batch33e-parent-control.log）。父级亲读19文件167/163passed/4failed与共同合同39/39原始JSON；4个已在原样旧Node源码复现的失败保持失败，不改断言或产品。

正式Run 2026-10-14T12-07-30-167Z-bab1b2ad直接执行现有test-workbench Definition，5 steps全部passed，149个framework case与1个process step结果全部passed，limitations=[]；prepare35758ms、execute51585ms、cleanup33ms。父级逐字节核对36个当前改动非Markdown文件与material/source相同，20个删除入口在冻结source均不存在；5个outer execution temporary记录retained=false且实际目录均不存在，5个step.finished.cleanup均为空。施工方另核对全部42个现存文件（含文档），完整清单见batch33e-byte-audit.json。没有把工作区执行替代冻结执行。

父级独立枚举初始inventory的157个node:test文件，旧路径存在0、新路径存在157、缺项0；当前Catalog node-test adapter为0，去steps后的所有Catalog字段与7c6945777严格相等。当前脚本/配置无node --test、node-reporter、Node并发参数和分文件共享入口；历史reader、旧协议拒绝/污染fixture以及独立Playwright/browser owner边界按inventory保留。

全新gpt-6.1-sol只读CR逐一比对19组新旧文件及全部尾批diff，无actionable findings。CR未重复昂贵套件、真实Provider或native App；catalog第一步180s总预算与既有native-execution两个case合计238s之间的风险留待最终全量实际执行，不提前提高timeout或重标通过。父级在独立验收、原始材料核对与fresh CR后审查staged diff并作本批工程提交。

3.3及4.1工程替换完成，4.2最终全量尚未运行。已有类型、coverage、旧测试失败和未验证层继续保留；本批commit不代表Ready、Human Accept、合并或发布。

## 4.2 Catalog 聚合预算修正的有限验证

首次冻结 full Run `2026-10-14T12-22-42-907Z-1c81d86d` 保留原始超时：catalog 第一 step 为 timed-out，durationMs=196050（含清理）；原生执行长 case 已 passed，durationMs=115773，control case 已 passed，durationMs=388，第二个长 case 未完成即耗尽外层 180000ms。该失败属于本迁移的聚合预算接线缺口，不能归为旧无关失败。

仅将 catalog Definition.timeoutMs 从 180000 调为 600000；两个原有 180000ms case 上限及执行机制不变。施工只做 validateDefinitions、元数据唯一差异断言与 git diff --check，不争抢仍在执行的冻结 full Run 资源。新预算的真实 catalog 首步复验、剩余已知失败归集与 fresh 独立 CR 由父级在该轮结束后执行；当前不得声明全量通过、Ready 或 Human Accept。原 Run 材料保持原样。


## 4.2 最终全量执行记录

### 全仓原生 Vitest

主 Agent 在尾批提交 `a6a6ff4f6` 后执行官方 CLI，使用本 worktree 已准备的 WriterLock helper、`CARGO_BUILD_JOBS=2` 与 `--maxWorkers=2`。命令主体为 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --maxWorkers=2 --reporter=json --outputFile=.test-results/final-vitest-all.json`，原始 stderr/stdout 为 `.test-results/final-vitest-all.log`。

2026-10-14T12:16:10.418Z 至 12:20:54.822Z，退出码 1。JSON 包含 159 个文件结果（框架的 numTotalTestSuites 为 160，不能据此写成 160 个文件），839 个已登记测试中 810 passed、22 failed、7 skipped；另有 change-deletion 收集阶段 ENOENT。两个原生执行长合同分别以 121375ms、131203ms passed，control case passed；原生 Chromium 的 startup-error-presentation 也实际 passed。

父级用文件路径与完整测试名对照前批原始 JSON，22 个失败均有既有记录，新增失败身份为 0；完整对应保存在 `.test-results/final-native-analysis.json`。这不表示 22 个根因都已在旧 Node 路径复现：entity-read-projection 的 actionExecutions TypeError 是移除旧加载阻塞后才可观察到的失败，仍保留该证据限度。既有 16 个 React/源码契约失败、module-errors 注册检查、fake Cua observation ENOENT，以及尾批 enum/preview-fixtures/Catalog basis 四项失败均未修改断言。change-deletion 的 `quality/..apps/desktop/host/src/commands/change_draft.rs` 路径错误也保持失败。

7 个 skipped 分别为维护 live 1 项、Tilt staging 1 项，以及 native Cua/directory 5 项。维护 live 的独立真实 Agent 正例、反例和恢复已在 3.3f 验证；本次默认矩阵的 skipped 不改写为 passed。

### 完整 Catalog 的冻结执行

主 Agent 通过既有 `startRun` 入口运行 full selection，50 个 Definition，workers=2、cpu=2、Run timeout=90min，report=false，使用本 worktree WriterLock helper。90min 是现有 Run 配置参数，不改变任何 Definition 或 case 的上限；完整 Core、Host 选择和前端构建均由该单一 Catalog 入口调度。未设置额外 native/live opt-in。

Run `2026-10-14T12-22-42-907Z-1c81d86d` 冻结 clean `a6a6ff4f63549f3f0b295485ffdfe1d2aaf5d704`，2026-10-14T12:22:42.907Z 至 12:52:12.176Z，最终 outcome=failed、50/50 完成状态判定。运行期间工作区的预算修正没有进入该冻结材料，原 catalog 180000ms 超时保持原样。

| Definition 状态 | 数量 |
| --- | ---: |
| passed | 13 |
| failed | 19 |
| timed-out | 1 |
| incomplete | 2 |
| environment-unavailable | 14 |
| unimplemented | 1 |

原始 `summary.json`、`events.jsonl`、framework cases 与 stdout/stderr 保存在该 Run 目录；`.test-results/final-catalog-result.json` 是父级派生汇总。CaseResult 条目为 1385 passed、139 failed、2 incomplete、1 timed-out、2 skipped，其中 granularity=case 1512 条、step 17 条；这些条目不等于独立产品 Scenario 数或所有测试均已执行。

- `test-workbench` 的 5 个 steps 全部通过，149 framework cases 与 1 process-step 结果均 passed。
- Core nextest 实际执行 817 个测试：811 passed、6 failed，另有 2 skipped。失败后按既有规则停止该 Definition 后续 steps，因此完整 Host 套件和 Core Definition 内后续测试没有执行。
- `host-task-boundaries` 的 9 个原生契约测试通过，但后续 Clippy 失败；不能把契约通过写成整个 Definition 通过。
- `session-runtime-live` 实际选中的 Host stdio MCP 集成 1/1 passed，包含注入工具 panic 的错误处理；1156 个 Host 测试因选择条件未运行。这不是完整 Host 套件或真实 Provider 验收。
- `frontend-build` 的 `pnpm build` 在类型检查阶段失败，未进入桌面前端打包；后续 dist 边界和 chunks 检查未执行。

父级核对全部 53 个 step.finished 的 cleanup 均为空；43 个 execution.temporary 均 finished、retained=false，实际临时目录均不存在，Run cargo-target 也已由原 owner 清理。prepareMs=39300、cleanupMs=21937。未删除原始失败材料或把重试结果覆盖到该 Run。

### 失败归集及范围边界

| 归组 | 现象与原始证据 | 与本次迁移的关系和处理 |
| --- | --- | --- |
| Catalog 首 step 预算 | 原 180000ms 外层计时截断两个顺序长合同；该 Run 的 catalog 首步 timed-out | 已确认迁移接线缺口，仅改该 Definition.timeoutMs 为 600000；新材料实际复验单独记录，原 Run 不改写 |
| 已记录测试与类型问题 | 上述 22 个 Vitest 失败和 1 个 collection error；desktop.vitest.test.ts:121/122 的两个 TS2345 同时阻塞 typecheck 与 frontend-build；Host lib.rs:650 的 include! 阻塞 source-size | 保留前批记录和本轮原始失败，不修产品或弱化旧断言 |
| 本轮 Core 失败 | acceptance click_basis、projection accept_progress 两项；project_layout_v7 两项、project_layout_v9 一项、agent_history unified_v1_preflight 一项，共 6 个，完整名称和断言见 stderr/core-02.log | 本迁移未改 Core/Host Rust 源码；未执行旧 HEAD 全套对照，根本原因尚未确认，不冒称已证明全部是旧基线，不扩展修复 |
| 本轮 Host 门禁失败 | check-host-execution-boundaries.ts:78 在 forbidden_action_store 未取得预期 clippy::disallowed_methods；control_plane/mod.rs:394、434 的 unfulfilled_lint_expectations 使 Clippy 失败 | 相关检查及 Rust 路径未改；保留实际失败，未继续根因调查或放宽门禁 |
| Playwright 执行环境 | application-configuration 22、accept-interaction 52、lifecycle-guide-browser 22、project-window 11，共 107 条 failed 都是指定 chromium_headless_shell-1234 二进制不存在；change-history-browser 与 preview-browser 因根目录 pnpm exec playwright 找不到命令而 incomplete | 7 个原有 Playwright bindings 未变，根 package 与 quality 的原 Playwright 依赖归属未变；工作区和冻结材料均只有 quality/node_modules 提供 CLI。记录环境/入口证据，不修改范围外 Playwright 配置，不把 107 次启动失败说成 107 个产品回归 |
| 环境未具备与未实现 | 14 个 environment-unavailable 包含缺少打包 App、preview capture 以及未设置的 native/Provider/live prerequisite；preview-container-live 没有可执行实现 | 没有自动开启前台 native 或未声明的 live 路径；这些状态不算通过，原 summary 保留逐项原因 |

OpenSpec strict、generated types --check 与 quality source boundary 检查通过；control TypeScript 检查在尾批及父级复验中通过。正式 coverage 入口生成 1676 Scenario 矩阵；fast missing=0/stale=0，full missing=50/stale=10，`.test-results/final-selection-audit.json` 保留原始范围。coverage 生成成功和 source boundary 通过不等于 full coverage、类型检查、构建或 dist 边界全绿。

维护生成器的真实 Agent 证据仍限于 3.3f 合成 Scenario 的实际生成与退出码 0/1/0；installed native App、完整 Host 套件、各 Provider 产品路径与 Windows 均未由本次结果证明。预算复验、最终 fresh CR 与工程提交在后续记录，不把工程替换等同于 Ready、Human Accept、Current 推广、合并或发布。


### 4.2 新预算的正式复验与父级验收

Run `2026-10-14T12-53-01-765Z-4d6c57ad` 通过同一 `startRun({ selection: "full", definitionIds: ["catalog"] })` 入口执行当前冻结材料，2026-10-14T12:53:01.765Z 至 12:58:47.265Z。Run workers=2、cpu=2、memoryMb=2048、timeout=15min；Catalog 声明为 600000ms，两个长 case 的原 180000ms 上限不变。原始结果在该 Run 目录，汇总为 `.test-results/final-catalog-budget-result.json`。

- 首 step 的 9 个 framework cases 全部 passed，实际 step durationMs=226839，已超过原 180000ms，低于新 600000ms；两个长合同分别 110528ms、103942ms passed。
- 第二 step 的 8 个 cases 全部 passed，2506ms。
- 第三 step 为 27 passed、1 failed，75845ms；唯一失败仍是 `v2 Catalog owns the complete textual Scenario basis and editable Test Sets` 的既有 deep-equal 断言。该失败已在尾批原样旧 Node 源码复现，本次没有修改它。第四 step 因前序失败未执行。
- 整个定向 Run 保持 outcome=failed、44 passed/1 failed，limitations=[]；不得把首 step 修复成功写成整个 Definition 或全量通过。3 个执行临时目录均 finished、retained=false 且实际不存在，3 个 step cleanup 均为空，cleanupMs=111。

主 Agent 独立核对 `.test-results/final-catalog-budget-audit.json`：把当前 catalog.timeoutMs 还原为 180000 后，整个 Catalog 与 `a6a6ff4f6` 深度相等；不存在其他字段变化。Catalog、Vitest config、execution/step、三个 Vitest adapter、selection 及三个直接受影响的测试文件，共 11 项当前源码与新 Run 的 material/source 逐字节相等。新旧两次正式 Run 联合证明预算不足的原因被处理；既有断言、取消/强杀、case 上限及失败回执没有被放宽。

全量尝试与本轮确认的迁移预算修正均已完成实际验证。最终 fresh CR 与工程收束见下节；完整 Host、前端正式产物、旧测试债务、环境缺口及产品验收边界继续按上文保留。


### 4.2 最终独立 CR 与工程收束

全新独立 gpt-6.1-sol CR 核对最终4文件差异、新旧冻结 Run 的终态事件、预算审计与文档，未发现 actionable findings。确认唯一执行变更为 catalog 每 step 外层预算 180000→600000，case 上限与执行控制未改；首步 9/9 passed 证明预算问题被处理，定向 Run 的 44 passed/1 failed 与全量所有失败、环境缺口和未执行层均保持。CR 未修改文件、重复昂贵测试或执行额外 Provider/native 验证。

主 Agent 在最终文档补齐后再次执行 OpenSpec strict，exit0，并完成 diff --check；随后仅暂存本批 Catalog 与 design/tasks/verification 四文件、审查 staged diff，以独立工程 commit 收束。3.0 至 4.2 的迁移工程工作完成；原始157个 Node 可执行入口已替换，旧执行控制面退役，历史读取及范围外 Playwright 保持既定边界。此前已记录问题与本轮未确认根因的其他失败继续保留，未合并、推广 Current、标记 Ready/Human Accept 或发布。
