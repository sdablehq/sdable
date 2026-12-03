# 执行权威与最小闭环

## 第一性原理归集

现象是 JS/TS 加载、发现与资源选择知识散布在测试、Catalog、Runner 与维护生成器。触发条件包括 JSX 导入、跨包构建输出、未知 CLI 参数、有共享文件的 Definition 和可靠性重复。已确认的最早可控制边界是执行器与包/资源 owner 的职责重叠：source-inputs.nodeFiles 解释 Node CLI，execution.stepUnits/sharedNodeFiles 重新分文件，step.commandFor 重组 Node 命令，acp-plan-activity 自建 esbuild 加载器，maintenance 继续生产旧协议。它们是替换对象；没有声称所有历史失败共享同一根因。

material.ts 当前没有 snapshotConnectorCommand。实际 externalBindings 只登记 executable 文件身份与摘要；内部 runtime 文件验证冻结单文件，外部路径保留 realpath/digest，不能证明相邻依赖闭包已冻结。runtimePaths 与 application-build.needsApplicationBuild 又从脚本名字推断准备需求。闭包由当前包/资源 owner 声明，冻结层消费并验证，不在调用端补目录特判。

## 原生方案与边界

Context7 先 resolve-library-id，选择官方 `/vitest-dev/vitest/v5.0.3`（没有 5.0.4 文档 ID），分别查询 Projects/加载、fixtures/provide、reporter/终态与 repeats/retry。资料支持原生 Projects 的 include/name/environment、TS 加载、test.extend 清理、provide/inject 的可序列化值，以及 onTestRunEnd(testModules, unhandledErrors, reason) 与 module.errors()。安装版本为 5.0.4，具体 API 必须在该版本类型与真实执行中再次验证；检索片段含 main 来源，不当作固定版本保证。

- [Projects](https://vitest.dev/guide/projects)：使用原生项目作为环境/依赖边界。根 `pnpm test:vitest` 与 Catalog 执行同一配置，选择只传原生 project/file/name filters；include 不复制 Catalog 文件列表。Playwright spec 明确不进入 Vitest 项目。
- [Test context](https://vitest.dev/guide/test-context)：无状态数据构造复用现有 helper，测试资源分配与 teardown 使用 test.extend。配置值通过 provide/inject；不得传进程句柄或把全局 setup 变成跨资源状态库。
- [Reporter](https://vitest.dev/api/advanced/reporters.html)：以 framework case/module/errors/run-end 原始事实投影到现有 Run store。collection error 可以没有 case；不能伪造失败 case，也不能因为零 case 与 exit 0 就通过。

现有 build context 的语义 owner 为 tooling/build/src/application-build-context.ts，quality/fixtures/application-configuration.ts 只复制输入。构建准备应保留该 owner 的解析/固化，不以 Vitest fixtures 重新实现配置优先级。真实 sidecar/Provider/磁盘操作仍由包 owner 实现；fixture 仅管理测试生命周期。资源身份可 provide，资源实例不得序列化跨 worker。

## 测试依赖与包解析

Vitest 当前仅声明于 quality/devDependencies。apps/packages/tooling 邻近测试从源码位置 import vitest 时，其 TypeScript 与真实 Node/Vite 包解析不能假定找到 quality 的依赖。quality/tsconfig.tests.json 纳入跨包测试但没有 paths，生产 tsconfig 排除测试。每个迁移组需按包 owner 声明实际测试依赖，并独立验证源码位置解析、测试 typecheck 与真实 Vitest 执行；禁止靠 root 临时 bundle、别名或隐式 hoist 掩盖缺依赖。生产构建继续证明测试 runtime 不进入正式产物。

## 第 2 批纵向闭环

第 2 批接通原生项目/reporter 的最小真实纵向闭环，并迁移该闭环的契约测试。每组替换时先删除该组旧可达绑定、加载与调度入口，再使用 Vitest；同一测试不得双轨或失败后 fallback。未迁移组继续原执行器直到轮到该组，共用 node-test adapter、CLI parser 与 Node reporter 在最后消费者迁完后由第 4 批删除，不故意使既有 Definition 失效。维护生成器在其所属组同步替换；切换后不能继续产生旧绑定。

入口从冻结目录启动且所有 package resolution、配置、fixture、helper、构建产物来自本次材料。需真实 Run 覆盖成功、断言失败、TS/JSX 加载失败、collection error 无 case、unhandled error、empty selection、test timeout、整轮取消、强杀 worker 后进程树和临时根清理。保留材料、命令、case/module 结果、终态、清理与报告重建证据。不得只跑 reporter unit fixture。

Vitest 负责内部 worker 调度；跨 Rust/Playwright/JS 的预算与资源租约继续由外层协调。禁止每个文件一个 SDable execution。关联多个 Definition/Scenario 的同一实际 case 只执行并持久一次，保留多对多关联；不能把关联复制成测试数量。

## 重复与失败

当前 step.repeat 是完整步骤的新进程。Vitest repeats 是用例附加执行，Context7 返回 main 源码显示总执行次数 repeats + 1；安装 5.0.4 类型存在 repeats/repeatCount/retryCount。次数语义、逐次结果可见性与进程生命周期仍需真实执行证明；retry 固定 0。active Scenario 要求独立 attempts，不能直接 `repeats = repeat`。先证明每次独立资源、逐次真实结果与先失败后成功仍失败，才能删除外层 JS repeat；如 native repeats 无法满足独立新进程语义，保留外层完整执行 attempt 仅承载该语义（不得重新按文件调度），或先提产品 delta 交用户确认。不能隐式放松隔离换性能。

Vitest teardown 在正常失败和取消中验证；强杀不能依赖 teardown。现有 step 的所属进程组终止、native-cleanup 与 temporary-storage 的清理确认语义必须保留在外层最小协调边界，Windows 未证明进程树回收仍保留限制。主错误与清理失败分别保留，不让清理成功覆盖断言失败。

## 持久契约与版本检查

| 契约 | 生产者 → 消费者 | 本批后续检查 |
| --- | --- | --- |
| Catalog schemaVersion 2、steps.adapter enum | contracts/catalog.schema.json → generate-types.ts/schema.generated.ts → repository、maintenance/application、runner、workbench | 已迁移组的旧 node-test 绑定必须移除并拒绝复活；共用 adapter 在最后消费者迁完后统一退役。新配置形状/语义若变化需版本提升及明确转换支持决策，不默认兼容读取；不修改历史 Catalog 快照 |
| RunSummary schemaVersion 4、definitions 快照 | run-store.ts 与 runner/execution.ts → Allure、workbench、schemas | summary 的 steps.adapter 仍是 enum，新增 vitest 须同步 schema；framework 本身是开放 string，新增值单独不要求提升版本，但嵌入定义/attempt/终态改变可能需要版本，须在第 2 批给实证 |
| CaseResult.framework 类型 | runner/types.ts 借用当前 TestStep.adapter → reporters/allure-atomic.ts | 历史 node-test 需独立历史读取类型，不能因当前 adapter 删除拒读旧 Run；不改历史 case identity/historyId |
| events schemaVersion 4、sequence | run-store.ts → reporters/allure-results.ts、工作台 | 现 reader 接受 3/4；先核对是否只添加事实或改变语义。版本影响由生产与读取共同验证，不以类型编译成功代替历史重建 |

历史证据读取允许已退役 framework 字面量，等于解释历史事实，不是可执行兼容分支。迁移范围内旧 Node synthetic 测试源码/命令改为 Vitest；固定历史 producer 文件及已发布 Run fixtures 保留原字节、只读取或复制后执行所属历史验证。


## 第 3.0 批：原生选择合并与调度边界

安装 Vitest 5.0.4 没有 `collectTestSpecifications`。实际公开 API 是 `parseCLI`、`getRelevantTestSpecifications`/`globTestSpecifications`、`collectTests`、`project.createSpecification` 与 `runTestSpecifications`；Context7 官方 v5.0.3 对应文档与本地类型、真实 probe 共同核对。`createCLI().globalCommand.options` 提供原生 canonical/alias 元数据，`parseCLI` 同时返回 `t/testNamePattern`、`p/project`，不能把 alias 当成独立执行选项。使用该元数据消除别名键，不复制 CLI parser。

Catalog 所有 Vitest 执行经冻结 `adapters/vitest-entry.ts` 这个 Node API 子进程入口；根 CLI 继续消费相同 `quality/vitest.config.ts`、原生项目/include/filters。入口以 `parseCLI` 解析，原生 `exclude → cliExclude` 装配保持项目/config 排除规则的加法语义。没有文件 registry、每文件 SDable execution、自建 worker/pool/scheduler。未迁移 Node 与 Rust 路径保留原机制直到所属迁移批次，不为本批重构。

当前允许合组的 Definition 必须同时满足：

- 恰好一个 Vitest step、`repeat=1`、Run `failurePolicy=continue`；没有尚未执行的前置/后置步骤。
- 展开后的 env、expected、conditions、capabilities、implementation、timeout 完全相同；原生非 name/file/line 选择 options 相同，其中 project/exclude 仍必须相同。parameters 只通过已展开 args/env 参与，不要求无关参数文本相同。
- CPU/memory 声明完全相同，且 `providerCalls=0`、`providerSlots=0`、`locks=[]`。相同锁声明不能证明多个 module 在原生内部并行安全，相同调用额度也不能证明部分重叠选择的独有 cases 可以共用一次额度。

组仅作为现有 scheduler 的一次准入，继承相同资源 demand；准入前不 collect 或运行测试。scheduler 持有资源直到所有成员事实投影完毕。多步骤、repeat、stop、锁或 Provider 资源一律独立执行，不因相同文件/参数跨定义共享；不调整现有 Definition 声明来扩大复用。外层 repeat 仍是独立进程、临时根与 attempt，不借 Vitest repeats 聚合替代。

单选择由原生 `start(filters)` 执行。多选择先以原生 `getRelevantTestSpecifications` 获得每个选择的项目、module、pool、line/name 条件，再一次 `collectTests` 收集 module 联集；用既有 reporter 的公共 specification→case 投影保留所选显式 skip，形成真实 case IDs 联集，调用 `project.createSpecification({testIds})` 与一次 `runTestSpecifications`。`mode='skip'` 不能独立区分范围外与显式 skip，因此继续复用已验收的公共 spec 投影，不猜 diagnostic/skip note、不自行解析文件或源码。name+line 是各选择自身的交集；不能先分别 OR 名称与行号形成笛卡尔积。

原生动态 collect 和最终 run 都会 evaluate 顶层注册；每个 module 在 collection 阶段一次，测试 body 只在最终 run 执行。具有顶层资源副作用的测试不因此自动获得纯资源合组资格，仍须后续 owner 迁移审查；fixture 不把收集阶段产物冒称执行 case。group 中没有匹配 case 的 line/name 选择均记录 incomplete，不能通过；原生 solo 的非法行仍保留 `No test found` module failure。为保留非法行诊断差异不另跑同 module、也不新增手工行号解析。

collect 中的已知 module 失败继续以原始 spec 进入最终原生 run，`continue` 下不阻止其他有效 module 执行。reporter 记录原生 module 终态/错误、selection→module/case IDs 与真实 case；只有最终 run 产生 case receipts。reader 必须证明该选择所需 module 已终结、所选 case 齐全、没有自身或全局错误。其他完整 case/module 的已知失败不串到该选择；同 module collection/hook 错误、全局/unhandled 错误、未知缺失、重试/重复聚合与取消仍不能由 passing 片段变绿。stdout expectation、未知退出、spawn、cleanup 失败仍由 Step 边界阻止通过。

终态延迟至原生 `close()` 完成后写一次。5.0.4 的部分 teardown 错误只经 logger 与 exitCode 报告；入口在保留 run 事实后单独观察 close 新增非零/throw，追加全局失败并保留原 stderr 诊断，再恢复整个执行的退出结果。强杀/取消不能到达该终态，不把部分 case 认作完整执行。

Run store 按同一次 execution+native case+attempt 仅持久一次并合并真正选择它的 Definition refs。empty、collection 或取消等选择自己的 step-granularity 事实附 Definition 身份，避免不同成员状态/诊断共用 fallback key。已获准入的组被取消后，其余成员只消费同一个已运行 promise 的部分事实，不再次 dispatch；全部成员保留取消与已完成 case 的引用。RunSummary/CaseReceipt/Allure 历史契约不换形，native 内部 receipt 增加的选择/module 元数据只用于本次投影，不修改历史 v3/v4 producer。


取消契约的夹具通过公共 `await context.annotate` 建立原生报告观察点，随后仍等待实际 shared case NDJSON 才触发取消；正文返回或进入下一正文不等于已发布 case。该测试证明已发布回执在组取消中保留并关联，不证明所有已完成但尚在原生通知缓冲内的正文结果必能在强制取消前发布。没有修改生产 reporter、第三方 throttle 或增加等待上限。

## 第 3.1 批实际 owner 与原生选择

63 个 pure 候选经 import 与所调用函数复核，迁移 61 个。`module-errors` 调用 `nativeContracts()`，其 owner 真实 `execFileSync("cargo", ...)`；`storage-compatibility` 调用 fixture/manifest 验证 owner 读取真实历史文件，两者留 3.3。`scenario-evidence` 虽导入拥有文件读取的模块，本测试仅执行 `attachScenarioEvidence`、`digest`、`projectScenarios` 等内存投影，不调用 `readScenarioEvidence`，因而纳入本批。MCP bridge 使用内存 Duplex；projectWindowLayout 使用内存 driver；themeStorage 使用内存 Storage；desktop 使用 Tauri 官方 mock；Cua SDK 使用 `vi.spyOn` 和 `onTestFinished` 恢复，均不启动真实外部资源。clipboard 使用测试 context 的 `onTestFinished` 恢复全局属性和订阅。

保持文件所在目录，以 `.vitest.test.ts` 作为当前过渡发现约定；quality 与三个真正源码包 apps/desktop、connectors/codex、previews/tauri 分别声明原生 project/include，三个包显式依赖 Vitest 5.0.4。connector 包 `test` 使用同一根配置，旧 Node 包入口删除。未引入 registry、调度器、别名或临时 bundle。

Catalog 同一旧 step 中迁移成员改为 Vitest step，剩余 Node step 只含未迁移成员；原 glob 若同时命中迁移文件则展开为剩余真实旧文件，避免 Node 发现原生文件。原条件、预算、锁、expected 与 Definition coverage 保留；原 catalog 框架契约 step 增加三条原生路径 filter，继续只执行其原本三文件，不能因 quality project 扩大发现而扩大 Definition 范围。不同 Definition 的重叠路径仍由第 3.0 批原生选择与 reporter 关联处理。

第 3.1 批 fresh CR 补齐 connector 构建 owner 的可执行消费者：`build-codex-acp.ts` 摘要读取改名后的原生测试，并通过 connector 已有 `pnpm test` 入口执行同一 project。共享 Vitest 配置与根 lockfile 同时进入构建输入，配置或锁定测试依赖变化使缓存失效；不增加测试 registry。全仓旧文件名核对发现的 `execution.test.ts` Node 分文件断言留其 3.3/4.1 owner 迁移，虚拟 fixture 与历史材料不机械改写。

## 第 3.2 批实际加载与浏览器边界

inventory 的 22 个候选经真实 import/调用复核，迁移 19 个：18 个 Node/SSR contracts 与 1 个真实 Chromium consumer。tauri-preview-window-management 调用 stageRuntime/Cargo/socket 进程，release-packaging 执行实际构建，mcp-tool-annotations 使用 stdio/socket/真实 sidecar 构建，三者归 3.3，不按 React 字样误归组。原位置使用 .vitest.test.ts；startup 使用 .browser.vitest.test.tsx，由独立 quality-browser project 发现，Node project 的 .ts include 不匹配它。

删除 acp-plan-activity、sdable-tool-presentation、chat-governance、session-feedback、draft-branch-confirmation、change-action-parity、startup-error-presentation，以及实际复核补充发现的 entity-read-projection 的全部手工 esbuild 测试加载。SSR 直接 import 真实 TSX 与 react-dom/server；Vite 的官方 React plugin 完成 transform，无 DOM 模拟。原 bundle 导出本来未受 TypeScript 约束的部分 fixture 保持内容不变，在测试边界显式保留部分参数类型，不补造业务字段。生产 TSX 存在参数属性，tests 编译配置允许这一合法 transform 语法；生产配置不改。

session-feedback、draft branch 用 Vitest 原生 module mock；真实 React exports 保留，只有既有 hook driver 对 useRef/useState/useCallback 的替身被原生 mock 承接，desktop 模块通过原生自动 mock 声明全部导出，不再解析源码生成导出列表。test.extend 收束 mock 生命周期。entity 的 fake Tauri/window/timer 仍保留原 fixture与断言，只删除 bundle 并直接导入所属生产模块；新暴露的不完整 payload 失败保留，不改产品或补字段制造通过。

startup 真实组件/scss 直接导入，test.extend 分配 React root 并在 finally unmount、恢复 clipboard/window。官方 @vitest/browser-playwright 5.0.4 与显式 playwright 1.62.1 由 quality owner 声明，沿用现有 React plugin；Browser project root 为 quality，以正确解析 owner 声明依赖。保留 SDABLE_TEST_BROWSER_PATH 可选 launch override。原 Playwright 几何、详情、clipboard 拒绝/重试及 execution identity reset 断言放在官方 BrowserCommand 的 frame()/page API 内执行；这只是原生 server-side command，不创建 server、bundler、runner 或 registry。截图沿用真实 Page.screenshot；fixed dialog 不撑开 body，不能改成 body 元素截图。SDABLE_TEST_SCREENSHOT_DIR 仍产生显式用户请求的截图，常规 expanded 截图只在内存，不遗留原临时根。

quality Node 的原生 setupFiles 消费 provide/inject repositoryRoot，避免包脚本的 cwd=quality 与冻结 Run cwd=root 产生不同源码读取边界；不是新增执行器。两个已有 runner fixture 仅同步复制新 config 的三个输入，协议与预期不变，选择失败附加真实 result/receipt 诊断。一个冗余 exclude 曾覆盖原生 node_modules 默认排除，导致宽选择 collection 收入依赖 symlink 下的额外 modules；已删除该配置，依赖排除继续完全由 Vitest 默认拥有。

Catalog 同语义已有 Vitest step 合并迁移路径，剩余 Node step 保留资源候选；全部 Definition 非 steps 字段与 coverage 原样相等。首个 catalog 框架契约 step 仍只列原 3 个 runner framework 文件。全仓旧路径消费者中，execution.test.ts 的 Node 分文件共享断言属于已登记 3.3/4.1 旧架构测试；archive implementation-results.json 是历史证据，均不机械替换。


## 第 3.3a 批：冻结输入与构建准备 owner

本批只迁移 application-build、artifact-current、material-cache 三个真实文件/构建测试，保留 execution 的旧执行器与断言，仅适配相邻依赖 fixture 的 owner 声明。清理由 Vitest context.onTestFinished 负责，真实 Cargo 构建 case 有原生 90s 上限。

构建准备由实际 Cargo Desktop 选择及明确 pnpm 产品构建操作决定；删除 JS 脚本名推断应用配置、Preview/OpenSpec runtime 和 Tauri resources。已声明的 conditions.files 继续负责产物准入，不触发按需 build。.runtime 输入复用既有 owner 目录 COW；显式被 source 枚举排除的普通文件复用 file-copy artifact，保留原路径/mode、源根内真实文件与冻结前后字节不变量，已被 COW 覆盖的文件不重复复制。缺失输入留给现有 conditionFailure，Current 仍使用同一 artifact 摘要核对。没有新 schema、版本、registry 或依赖图。

nextest 只在真实 cargo-test adapter 时作为 runner tool 冻结；删除 runner 测试目录猜测。test-workbench 通过 conditions.files 声明 .test-results/tools/cargo-nextest，确保嵌套 Rust 测试以自己的 repository root 找到真实工具。下载/版本 owner 仍是 quality/tools/setup.ts。内部 connector fixture 显式声明 dep.txt，证明源依赖变化后 Current 失效而冻结执行保持原字节；不推断外部 Provider 相邻目录为闭包。真实 Provider 无 owner 闭包声明的范围仍未证明。

本 Change 继续 skip_specs；复用 release-verification 的执行冻结材料并保留真实原子结果（运行期间继续编辑）、统一预算驱动并行执行与资源隔离（升级恢复与并行对照）约束，不新增产品 Scenario、不推广 Current。3.3b 与最终退役/全量不在本批。

## 第 3.3b 批：构建与历史材料测试 owner

Spec 检查：继续 skip_specs 工程替换，复用 coverage.md 的 Current release-verification / 执行冻结材料并保留真实原子结果 / 运行期间继续编辑，以及统一预算驱动并行执行与资源隔离 / 资源等待与取消等既有约束。不新增产品 Requirement/Scenario，不推广 Current，Catalog coverage/conditions/resources/testSets 保持。

复用检查：检索 23 文件的 imports、调用、文件/进程/env 分配与真实消费者后，复用现有 build context、配置复制、staging、历史验证和 native contract owner。测试直接 import 生产模块并由 Vite 加载；fixture 仅拥有临时根、进程和环境的生命周期，原 try/finally 保留，t.after 改为原生 context.onTestFinished。SDK fixture 在 mkdtemp 后立即登记清理，避免初始化失败遗留根。没有新增 runner、pool、registry、alias、hoist 或测试 bundle。release-packaging 中原有 esbuild 产品构建 fixture 保留，它不是旧测试 loader。

原位置采用 .vitest.test.ts；tooling/build 显式依赖 Vitest 5.0.4 并进入既有原生 project glob。源码 owner projects 复用 repositoryRoot provide/inject 与 setupFiles；Catalog 只替换迁移成员 steps，混合旧 steps 拆出剩余 Node 成员，首个 catalog 框架合约 step 的原三文件 filter 保持。真实 npm/Verdaccio 既有 30s/180s 预算保留，Vite/Cargo 分别提供有限 180s，其他真实文件/外部 owner 操作使用有限 30s。同步保留超时失败、子进程诊断与清理；未新增 skip，Tilt 原环境条件及原因保留。

运用第一性原理：SDK 删除隔离 @ubjs/node 后，原生入口错误地继续到下游 license ENOENT；HEAD 原 Node 与 pnpm exec node 均通过，因此不能归为基线失败。最早错误边界是 pnpm 生成的 .bin/vitest shim 注入 NODE_PATH，createRequire.resolve.paths 因而搜索 node_modules/.pnpm/node_modules 并找到仓库的真实 @ubjs/node。直接 Node 启动官方 vitest.mjs 时没有该新增搜索路径，SDK 两 case 恢复通过。共同消费者为 quality:test:vitest 与 connectors/codex:test；root 只转发 quality，正式 Runner 原本直接 process.execPath → vitest-entry，没有 shim。两个包脚本改为 node node_modules/vitest/vitest.mjs，仍由官方 CLI 执行，未修改 SDK 产品或 license fixture，也未使用私有 cache 清理或 mock。

历史 producer/SQL、provenance、已发布审计字节不变；历史验证只读取原材料或操作隔离副本。nativeContracts 仍真实执行 cargo run --locked -p sdable-native-contract，不将其称为纯测试。3.3c/4 与无关生产缺陷不在本批。

## 第 3.3c 批资源原生生命周期

23个入口同位置替换，service-runtime 显式声明 Vitest 5.0.4 并加入现有原生 project；lock 只增加 importer 三行，固定 snapshot 不重选。Catalog 仅换 steps，混合 Node step 保留实际未迁移文件，不修改预算、锁、coverage 或条件。

现有 stagePreviewTauriRuntime/stageWebService 自己拥有 moduleRoots/additionalEntries 闭包，测试直接调用。顶层临时目录、staging 和 Cargo 移入 beforeAll；每用例资源沿 context.onTestFinished 逆序清理。共享 staging 的根由 afterAll 清理，即使 beforeAll 失败也保留清理入口。AbortSignal mock 用 vi.spyOn 并恢复。不引入 registry、目录推断、加载器或调度协议。

Node 原用例没有默认5s限制，真实原生资源 case 显式60s有限上限；原有5s用例不变，Swift准备180s，Host真实编译准备和拷贝compile probe600s，仍在原 Definition 外层预算内，不改变产品等待/重试。Host依旧为真实 sdable-desktop resource CLI，不使用相似fixture或主工作区二进制替代。工作树依次执行现有 application-build-context --env test、build-app-runtime、cargo build --no-default-features --jobs 2；正式冻结代表只选择不依赖Host的Bundle/WriterLease边界，不能将其混称冻结Host证明。

Context7 先 resolve 后查询官方 /vitest-dev/vitest/v5.0.3（没有5.0.4文档ID）的原生hooks/onTestFinished。安装实际5.0.4的类型与执行另验证。

## 第 3.3d 批：npm、MCP 与原生验收入口

Spec 检查：继续 skip_specs 工程替换，复用 coverage.md 中 release-verification 的冻结材料、真实原子结果和资源隔离约束；不新增产品 Requirement/Scenario，不推广 Current。复用检查：沿 HTTP registry、Host MCP stdio、Cua fixture 子进程及 native-host 消费链检索，直接复用 Vitest 原生生命周期、生产 buildApplicationRuntimeSidecars、preparedResource/spawnRegistered/stopResource 与现有正式 Runner。

运用第一性原理：旧测试的资源启动早于 try 或 cleanup 注册，准备阶段失败可能留下进程/server；native-directory-sequence 顶层删除环境还影响模块加载所在进程。统一在资源取得后立即注册 onTestFinished，子进程正常退出或 kill 后等待 exit；fixture 子进程环境移除递归验收开关，不修改测试 worker 全局环境。诊断根继续保留。npm/MCP 临时材料在清理结束删除，MCP 实际 stdio 使用生产 sidecar owner 的完整 bundle bytes，不另建 esbuild 配置或 shim。

六文件同位置替换为 .vitest.test.ts。native-host 从原聚合 Node 脚本切换为直接 Node 启动 quality/node_modules/vitest/vitest.mjs，现有 quality/vitest.config.ts，三个原生 filter 一次运行且 --no-file-parallelism，共享同一 Host Cua socket。删除聚合 imports，保留显式开关、360秒进程 owner、日志与错误边界。本批不自行打开前台/Agent专项开关，不改产品逻辑或 Runner 协议。

## 3.3f 维护生成器协议替换

维护 prompt 是生成协议生产者；application 负责范围、不可变源码、引用与 Catalog CAS。统一输出命名 `test` import from `vitest`，断言复用 `node:assert/strict`。不可变路径改为 `quality/generated/<sha256>.vitest.test.mjs`，绑定为 `vitest --project=quality <source>`；根原生项目发现 `.vitest.test.ts` 与 `.vitest.test.mjs`。`node --check` 仅检查语法，不执行测试。旧 Node 生成绑定不适用，不自动迁移、兼容执行或删除历史材料；历史 `.test.mjs` 仅保留类型扫描豁免，不进入原生发现。

临时仓库复制当前官方配置和 setup/command imports，链接实际 quality owner 依赖，直接 Node 启动官方 `vitest.mjs`；没有 alias、hoist、bundle 或新 registry。服务使用 `onTestFinished` 逆序关闭服务后删除 fixture，原 CAS/取消/部分进度/不确定发布断言保持。live 保留原有 `gpt-6-sol`，只启用维护 opt-in，保留正例、反例、恢复实际日志；生产默认模型保持。fake writer helper 不证明原生 WriterLease。

## 3.3e / 4.1 尾批执行器退役

最后19个旧入口在原位置改为`.vitest.test.ts`；直接使用Vitest test/context.onTestFinished，文件/子进程契约补显式有限timeout，取得资源后的清理仍由最近owner逆序执行。`execution.test.ts`六项旧Node专属执行/选项/身份契约由已有原生fault matrix、selection及独立attempts证明承接；stdout expectation失败与passing leaves的真实契约移入同一个原生fixture。Rust独立receipt、Core/Host single owner、Playwright真实case及输出隔离继续保留。旧pnpm `.bin/playwright`在临时symlink目录里相对解析错误，fixture改用生产已支持的Node直接官方CLI入口，不改Playwright adapter或新增调度。

当前Catalog的7个末尾Node step替换为原生project/file filters；boardTimeRange使用apps/desktop owner。非steps身份、coverage、capabilities、resources、conditions、timeout、testSets、ScenarioBasis不变。删除node-test enum，由正式generate-types生成；删除nodeFiles/Node CLI输入解析、并发override、node-reporter与sharedNodeFiles/stepUnits，保留完整step repeat、native selection、Rust复用和case facts。source-inputs仅处理显式source、Cargo manifest与直接解释器脚本，workbench fixture消费同一入口。Playwright JSON reader只读取当前producer的count，不保留旧Node counts.tests回退；旧NODE_TEST_CONTEXT接线退出。

RecordedFramework/RecordedStep/RecordedDefinition仅解释已发布历史Run，RunSummary及工作台历史展示使用它们；当前TestStep仍由Catalog严格枚举。历史run-summary schema和producer字节不改，v3旧Node事实仍通过只读复制重建证明。维护与Catalog刻意构造旧绑定的negative继续验证拒绝，无自动迁移或fallback。没有新增产品Requirement/Scenario或提升Current。

## 4.2 Catalog 聚合预算接线修正

最终全量确认本迁移引入的预算接线缺口：catalog 首个 Vitest step 聚合 run-store、vitest-execution 与 vitest-selection，其中两个原生长合同各保留 180000ms case 上限，Definition.timeoutMs 却仍为 180000ms，执行器将该值分别应用于每个 step，因而首个 step 内两个长合同的合计执行被截断。它不是整个多 step Definition 共享的总时长。责任在 Catalog 声明，直接将 catalog 的 Definition.timeoutMs 改为 600000，与现有 test-workbench 控制面预算一致，容纳两个长合同及原生发现、fixture 和 teardown。复用 release-verification 的统一预算边界与现有 timeoutMs；继续 skip_specs 工程替换，不新增 Scenario。其余 Definition、case timeout、workers、repeat、取消、强杀、coverage 与绑定均不变。
