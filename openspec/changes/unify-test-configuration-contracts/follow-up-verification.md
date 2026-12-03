# 后续三批根因修复验证

起点 e228e76ce，分支 codex/adopt-vitest，开始时工作树干净。最后基线 Run 为 2026-10-15T07-42-20-059Z-dd6895ac：fast 20 Definitions，15 passed / 5 failed；原子 case 342 passed / 5 failed，另 4 step passed。full coverage missing 59 / stale 10；该信息用于保留事实，不代替本轮执行。

每批实际命令、结果、独立审查、父级验收、提交及未验证范围追加在本记录。后续三批的目标修复、定向检查、独立 CR 和父级验收已完成。第一、二批已提交；第三批在本文记录的范围内收束。最终 fast 已完成但未整体通过，附带失败、跳过与一次隔离复验分别保留。

## 后续第一批：数据与错误边界

施工与 CR 分别由全新、独立上下文的 gpt-6.1-sol 完成；CR 未发现可行动 P1/P2。父级审查最终 diff，并独立复跑以下检查。

| 实际执行 | 结果 |
| --- | --- |
| `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality quality/cases/contracts/draft-branch-confirmation.vitest.test.ts quality/cases/contracts/entity-read-projection.vitest.test.ts quality/cases/contracts/preview-fixtures.vitest.test.ts --maxWorkers 1` | 3 文件，20/20 passed；日志 `.test-results/followup-data-parent-contracts.log` |
| `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project apps/desktop apps/desktop/src/lib/desktop.vitest.test.ts apps/desktop/src/lib/errorReporting.vitest.test.ts apps/desktop/src/lib/applicationErrorResults.vitest.test.ts --maxWorkers 1` | 3 文件，20/20 passed；日志 `.test-results/followup-data-parent-errors.log` |
| `node quality/typecheck.ts` | 13 projects、983 maintained sources covered；日志 `.test-results/followup-data-parent-types.log` |
| `node quality/checks/check-quality-boundary.ts`、`node quality/checks/check-source-size.ts` | 通过 |
| `pnpm exec openspec validate unify-test-configuration-contracts --strict --json` | 1/1 valid；既有 `skip_specs` 工程 Change，无产品行为 delta |

施工代理另外实际执行了三个受影响浏览器 fixture 的既有 `buildBrowserFixture` 构建，以及临时 TypeScript 负例。负例的实际编译仅报告预期 `TS2339`（旧 `EvidenceBinding.admission`）与 `TS2740`（不完整 `ProjectProjection`，包含缺少 `actionExecutions`）；临时源文件已删除。父级与 CR 核对了日志和诊断，CR 另以只读 Node 导入检查 typed producer 与实际 JSON 解析值一致。日志保留于 `.test-results/followup-data-boundaries/{contracts,typecheck,build,negative-proof}.log`。

结果边界：Draft 仍经真实 Hook → desktop.invoke → errorReporter，仅模拟 native IPC；测试保留取消、同分支、project/change/revision 身份、并发单次提交、失败保留草稿与成功重试。手写 Hook 状态驱动并非 React 实际渲染验收。Project mock 直接复用正式类型工厂，没有增加生产空数组兜底。Evidence 的正式 ChangeProjection 是唯一维护源；项目摘要由它派生，产品仍消费由 `node apps/desktop/scripts/generate-evidence-long.ts` 生成的 JSON；比较解析后契约数据，不冻结排版字节，不新增 Evidence 资格规则。

父级只读调用 `validateCatalog`、`inspectCurrentScenarios` 和 `resolveTestSet`：50 Definitions / 1676 Scenarios，fast 20 Definitions / missing 0 / stale 0；full missing 59 / stale 10。第一批未修改 Catalog，也未把既有 fast 五项失败历史重写为通过。构建保留既有 `PreviewBundleIcon.tsx` 的 iife/import.meta warning；本批未执行浏览器 UI、原生 App、真实 Agent、完整 Host 或 full 套件。

## 后续第二批：Rust 编译装配

第一批独立提交为 `58fd08096`。第二批只修改 enum-mapping 的 Rust 探针、Host build.rs 的专用 cfg 登记、Agents 模块接线及邻近编译 fixture；不改变产品工具集合或字符串接纳规则。对应 Current `agent-tool-access / 内置工具身份与文案具有编译期完整性 / 生产注册不能绕过工具集合`，其余生成、双语标签和历史状态测试保留。

全新 gpt-6.1-sol 施工及另一全新独立上下文 CR 完成，CR 无可行动 P1/P2。父级审查四文件 diff（包括未跟踪 fixture），并执行 `CARGO_BUILD_JOBS=1 node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality quality/cases/contracts/enum-mapping.vitest.test.ts --maxWorkers 1`：4/4 passed，26.16s，exit 0，日志 `.test-results/followup-rust-parent-enum.log`。

该文件实际经 `resolveApplicationBuildContext` / `buildContextEnvironment` 顺序执行：

1. `cargo check -p sdable-desktop --lib --no-default-features --message-format=json`：正常库通过。
2. `cargo test -p sdable-desktop --lib agents::tool_name::tests::enum_mapping_keeps_wire_identity_and_rejects_unknown_browser_tools -- --exact`：复用邻近正例，实际 1 passed / 0 failed；完整内置枚举 wire identity、真实 browser catalog 和未知名称拒绝保留。
3. `cargo rustc -p sdable-desktop --lib --no-default-features --message-format=json -- --emit=metadata --cfg sdable_tool_name_boundary_fixture`：exit 101；唯一 compiler-message error 是 `E0277`、`ToolName: From<&str>`，primary span 为 `apps/desktop/host/src/agents/tool_name/compile_fixture.rs:4:57`。进程 error、signal、空退出码和其他有或无 code 的错误均不能算预期通过。
4. 再次正常 `cargo check`：通过，专用探针没有进入普通编译。

施工代理单独保存四条 Cargo 命令、退出码、signal、耗时及完整诊断于 `.test-results/followup-rust/{normal-before,positive,negative,normal-after}.log`，父级已核对；其最终全文件执行 4/4 passed（30.80s），日志 `final-enum.log`。施工的 13 项目 / 983 源文件类型检查通过；父级独立复跑 quality source boundary、source size、OpenSpec strict 和 diff 检查通过。

本批只完成直接执行验收；Catalog `chat-activity` 原资源仍为 memory 256MB、无 shared-build 锁、180s，第三批须随真实 Cargo 子进程补齐预算与锁接线，再执行 formal fast。上述耗时来自已有 Cargo 缓存，不是冷启动或峰值内存测量。完整 Host/all-targets 的既有 ActionCommit / ManagedExecution fixture 漂移仍未修复；未运行原生 App、真实 Agent 或 full 套件。

## 后续第三批：Catalog

第二批独立提交为 `d99601b61`。本批复用已实施的 `scenario-centered-test-workbench` delta：结构错误拒绝，合法文本漂移只影响相关范围；目录的“已完备”只表示基线与可执行关联准备完成，不是测试通过。只维护 Current `project-management` 以下三个完整 Requirement 的十个场景地址，不改变 Current 或历史 Run。

独立只读审计与父级核对的关联依据如下。U 为 `apps/desktop/src/features/projects/projectWindowLayout.vitest.test.ts`，执行生产窗口 owner 与内存 driver；B 为 `quality/cases/preview/project-window.spec.ts`，执行真实 App/React/DOM 与模拟 Tauri 窗口及业务 IPC。行号为维护时的源码位置，关联身份仍是正式 Scenario 地址。

| Requirement | Scenario | 已有可执行断言 |
| --- | --- | --- |
| 首次进入 Board 按内容与桌面可用范围展开主窗口 | 宽桌面完整展示四栏 | B 24–45；U 75–85 |
| 首次进入 Board 按内容与桌面可用范围展开主窗口 | 桌面宽度不足 | B 24–63；U 88–96 |
| 首次进入 Board 按内容与桌面可用范围展开主窗口 | 不同显示缩放或显示器上的首次进入 | B 24–58；U 74–108 |
| 首次进入 Board 按内容与桌面可用范围展开主窗口 | 首次调整后保留手动尺寸 | B 67–83；U 140–153 |
| 首次进入 Board 按内容与桌面可用范围展开主窗口 | 再次从 Projects 打开项目 | B 84–98；U 154–161 |
| 再次显示 Projects 恢复现有窄窗口 | 应用启动显示 Projects | B 25–30；U 112–119 |
| 再次显示 Projects 恢复现有窄窗口 | 既有恢复路径再次显示 Projects | B 84–98；U 99–108 |
| 窗口调整失败可恢复且结果属于当前页面 | 窗口调整失败 | B 101–119；U 164–198、282–291 |
| 窗口调整失败可恢复且结果属于当前页面 | 重试恢复 | B 110–124；U 176–184 |
| 窗口调整失败可恢复且结果属于当前页面 | 页面变化后旧请求迟到 | B 127–142；U 201–222、259–279 |

浏览器窗口由 Playwright viewport resize 模拟，尚未证明真实 OS 几何、跨屏与显示缩放、拖拽、原生窗口控制、真实进程重启或 Host/Core 业务事实前后回读；真实 Agent 也未验证。React 旧请求失败迟到仅由 U 的 owner 单测证明。保留这些缺口，不能因新增 Catalog 关联或一次聚合 Run 通过就把整个 Scenario 的各层视为逐项通过。

`quality/cases/preview/fixtures/project-window-scenarios.json` 是旧 Frozen Proposed 映射，保留原始内容；其中旧 active 路径的 Change 已位于 `openspec/changes/archive/2026-10-13-board-projects-eba133fa816f/`。当前关联由 Catalog 与 Current 正式地址承担。后续测试清理从工作树移除了这份无执行消费者的映射，原件由 Git 历史保留。

本批正式执行与独立审查结果分段记录如下。关联审计与实际执行分别保留，均不替代尚未运行的原生边界。

### 第三批首次执行发现与重新归组

父级定向复跑五个 Catalog/Scenario/Repository/Runner/Execution-options 文件：69/69 passed，27.61s；quality boundary、source size、工程 Change 与 scenario-centered-test-workbench 的 OpenSpec strict 均通过。全新独立 CR 未发现当时四文件差异中的可行动 P1/P2，但这不代替以下真实浏览器结果。

`node quality/run-test-plan.ts project-window --workers 2 --no-report` 产生 Run `2026-10-15T08-47-54-469Z-cbb20dce`：24 个 owner 原子 case passed；11 个浏览器原子 case 中 10 failed / 1 timed-out，另保留失败步骤 receipt，Definition 未通过。没有把聚合 step 重复计成独立用例。

最小相关性检查读取该 Run 的原始 trace：窗口 fixture 初始化抛出 `Cannot read properties of undefined (reading 'attempt')`；未修改的 `quality/cases/preview/fixtures/projectWindowFixture.ts` 直接读取第一批调整后的 `evidence-long.json`，仍从 Project 的 summary 访问 `read.attempt`。因此原因是第一批遗漏的类型化数据消费者适配，属于当前已授权同一根因，必须补齐并复验；不是窗口产品行为断言需要放宽。原失败 Run 保留。

随即将尚未完成的 fast Run `2026-10-15T08-52-06-534Z-7690e6d2` 通过其 coordinator 的 SIGINT 正常取消，exit 130：17 Definitions passed、3 cancelled。原因是即将补齐同源消费者，不能将旧冻结材料称为最终结果；该取消记录保留，不据其部分通过交付。最后 fast 将在消费者修复及独立 CR 后重新冻结执行。

### 遗漏消费者修复与窗口最终复验

全新 gpt-6.1-sol 施工只修改 `projectWindowFixture.ts`：从同一 typed producer 分别构造 Project 摘要与 Change 详情，`get_change_projection` 按请求适配 Project、Change、Attempt、Requirement 和 Evidence 的归属；不恢复 Project `read` 副本，也未修改任何浏览器行为断言。沿 `evidence-long.json` 直接消费者完成有限检查，未发现第二个同类旧 `summary.read` 消费者。

施工实际执行类型检查、`preview-fixtures` 10/10 合同、临时旧 `summary.read` 编译负例（唯一 `TS2339`，临时源已删除），并直接执行真实 init callback 和 IPC 生成器，验证 2 项目 × 2 Change 的摘要/详情/Attempt/Evidence 归属与未知 Change 拒绝。最后一项使用 Node 模拟 window/localStorage，不能代替浏览器；日志在 `.test-results/followup-evidence-consumers/`。

另一全新独立上下文 gpt-6.1-sol 对最终五个源码文件、typed producer、正式类型、产品 JSON 消费路径和文档进行只读 CR，无可行动 P1/P2；没有将施工日志冒称自身执行。父级已审查完整最终 diff，并独立执行 `node quality/typecheck.ts`，13 projects / 983 maintained sources 通过，日志 `.test-results/followup-catalog-parent-final-types.log`。

父级重跑 `node quality/run-test-plan.ts project-window --workers 2 --no-report`：Run `2026-10-15T09-00-26-707Z-5e4240d1`，exit 0、Definition passed，24 个 Vitest owner 原子 case 与 11 个 Playwright 浏览器原子 case 全部 passed（35/35）；执行阶段 28.381s。日志 `.test-results/followup-catalog-parent-project-window-final.log`，正式 receipts 与原始浏览器产物保存在该 Run 目录。实际覆盖原有成功布局、失败/部分写入、重试恢复和旧请求迟到的断言；这些结果仍受上文模拟 OS、非原生、非真实 Agent 的边界限制。

### 最终 fast 首次执行：失败

命令为 `node quality/run-test-plan.ts fast --workers 2 --no-report`，Run `2026-10-15T09-02-32-272Z-f4080387`。源码冻结后执行，日志 `.test-results/followup-catalog-parent-fast-final.log`；该次 Run 已完成且失败，结果如下；不以局部通过推断整体通过。


最终 fast 已暴露一项不属于本轮五个目标失败的新可见缺口：`catalog` 的 64 个原子 case passed，`quality/cases/scripts/tilt-notices.vitest.test.ts` 的 `staged Tilt release asset retains replacements and rejects binary or notice tampering` 原子 case skipped，`expectedSkipped: false`，原因 `stage Tilt before this artifact check`。所需 `third-party/tilt/.runtime/dist/catalog-v1.json` 未出现在该冻结材料；对应源码及 Tilt owner 相对 e228e76ce 无本轮修改。原条件跳过保留，不改成 expected skip、不放宽断言、不据此声明 catalog 或 fast 通过；只完成相关性判断，不扩张为 Tilt 材料修复。native-parity 已通过；随后 Rust 探针失败，证据与归组见下文。

在下述 Tauri 配置补齐之前，父级对 e228e76ce 以来全部 20 个有差异的非 Markdown 源文件做字节比较：与窗口 Run `2026-10-15T09-00-26-707Z-5e4240d1`、首次最终 fast Run `2026-10-15T09-02-32-272Z-f4080387` 的 `material/source` 均无差异。Run 记录保持 d99601b61 与 dirty material 的真实身份；后续文档补记和第三批 commit 不改写该记录，也不将运行描述成在未来 commit 上执行。


Run `2026-10-15T09-02-32-272Z-f4080387` 最终 exit 1 / failed：20 Definitions 中 18 passed、1 skipped（catalog）、1 failed（chat-activity）；原子 case 379 passed / 1 failed / 1 skipped，另有 4 个 step passed。`chat-activity` 中 69 个 case passed，枚举编译 case 在第一条普通 `cargo check` 的 build script 阶段失败，尚未进入正例单测、目标 E0277 或恢复检查。原始输出为 ``resource path `../.runtime/notices` doesn't exist``；不是预期类型拒绝，不得算负例通过。

原因归回第二批真实 Cargo 编译装配：Host `build.rs` 无条件执行 `tauri_build::build()`；Tauri 在普通 Cargo check/test 时也复制 `bundle.resources`，而 warm 工作树的生成资源遮蔽了未声明依赖。正式 fast 的冻结源码按既有合约只包含源码与测试工具，不含完整 App 预产物。修复边界限定为编译探针局部配置：继续编译真实 Host/Agents，使用 Tauri 标准测试配置明确本例不验证发布资源，保留四步编译与严格诊断断言；不改产品配置、不创建假资源、不让 fast 消费完整 App、不重建独立依赖图。该修复随后经全新独立施工、CR 与父级重新验收，见下文。


### 冻结环境的编译配置补齐与再次执行

全新独立 gpt-6.1-sol 施工只在 `enum-mapping.vitest.test.ts` 的局部 Cargo 环境增加三行：读取选定 `resolved.context.tauriConfigurationFile`，保留其生成配置并将 `bundle.resources` 设置为空数组，通过标准 `TAURI_CONFIG` 传给四条 Cargo 命令。该探针的 Tauri 配置由所选构建上下文拥有，不继承任意外部 Tauri override；Host 配置、Cargo jobs/target 仍由既有上下文与 Runner 管理。

这是 Rust 编译/类型证明的明确范围，不证明发布资源是否齐备；生产 `tauri.conf.json`、build.rs 的资源校验和其他产物测试均保留。没有生成假资源，也没有构造独立 crate 依赖图。官方 [Tauri resources](https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/develop/resources.mdx) 文档与本机 tauri-build 2.6.3 实现共同确认资源路径和配置合并方式；本机实现对 `TAURI_CONFIG` 进行 JSON Merge Patch 后复制 `bundle.resources`，数组可替换原资源 map。

又一全新独立上下文 gpt-6.1-sol 对最新配置、正式生成器/类型、Tauri 实现和第三批完整九文件范围做只读 CR，未发现可行动 P1/P2；四步编译及 exit/signal/error/唯一 E0277/primary fixture 断言保持，CR 未冒称执行结果。定向验证在独立复制的源码和初始不存在的 target 上执行，`CARGO_BUILD_JOBS=2`，本机 Cargo registry/source 缓存仍可用；缺少 notices/openspec 等完整 App 发布资源。原 failed Run 的 material 与 receipts 未改写。该定向执行最终 exit 0、4/4 passed、527.54s，四步编译全部完成；执行前后均未生成 notices/openspec 发布资源。13 个 TypeScript 项目、983 个维护源文件检查通过；日志 `.test-results/followup-rust-frozen-assembly/{enum,typecheck}.log`，父级已读取核对。

父级再次执行 `node quality/run-test-plan.ts fast --workers 2 --no-report`，新 Run `2026-10-15T09-25-33-582Z-c7feb380`，日志 `.test-results/followup-catalog-parent-fast-recheck.log`。该 Run 使用自身冻结材料及 Runner 分配的 jobs=1；最终结果见下文。定向 jobs=2 运行与正式 Run 分开记录。


新 fast 运行中新增两项附带超时：`release-framework` 的 `storage-distribution.vitest.test.ts` 中 `runtime baseline rejects foreign fixture representations in formats` 与 `... in retirements` 均命中原有 5000ms 门限，该 Definition 的原子 case 为 38 passed / 2 failed，另有 1 个 step passed。父级最小核对确认：两次冻结材料中的该测试字节相同，测试及 storage-distribution owner 相对 e228e76ce 均无本轮差异；上一轮相同用例分别 4356ms / 4956ms passed。当前根本原因尚未确认，不能把并发编译的负载推测当作已确认原因。保留本次失败；并发编译结束后只做了一次下述隔离复验，没有修改门限或断言，也未扩张修复。


### 第三批最终验收与保留边界

Run `2026-10-15T09-25-33-582Z-c7feb380` 于 09:45:24 UTC 完成，exit 1 / failed：20 Definitions 中 18 passed / 1 failed / 1 skipped；原子 case 378 passed / 2 failed / 1 skipped，另有 4 个 step passed。不得把 step 重复算作原子 case，也不得把该 Run 描述为通过。

- `chat-activity` 的 70 个原子 case 全部 passed，其中真实枚举编译 case 耗时 739854ms。正式冻结源码、独立 Cargo target、jobs=1 上的正常编译、真实正例、唯一目标 E0277 与恢复编译四步全部完成，资源缺失不再阻断本例。
- Catalog 的 64 个原子 case passed；原有 Tilt 产物检查仍有 1 skipped、`expectedSkipped: false`。该缺失未修复，聚合 Definition 保持 skipped。
- `release-framework` 保留 38 个原子 case passed / 2 timeout failed，另 1 step passed；其测试和 owner 相对本轮起点无差异。

父级随后只执行一次 `node quality/run-test-plan.ts release-framework --workers 1 --no-report`：Run `2026-10-15T09-46-05-490Z-3cf760e7`，exit 0 / passed，40 个原子 case 与 1 个 step 全部 passed，执行阶段 23352ms；日志 `.test-results/followup-catalog-parent-release-isolated.log`。前述 formats / retirements 用例分别为 3323ms / 3241ms，仍使用原有 5000ms 门限。两次正式材料中的测试和 owner 字节相同；一次隔离通过只证实执行不一致，不能确认负载根因、宣布稳定性修复或抹去原 fast 失败。

最终只读 preflight：Catalog schema diagnostics 为 `[]`；50 Definitions、1676 Current Scenarios；fast 20 Definitions / 1002 Scenarios，missing 0 / stale 0；full missing 49 / stale 0。相对本轮起点的 full missing 59 / stale 10，只补齐已核对的 10 个窗口 Scenario 关联及其三个完整 Requirement 基线；其他 49 个覆盖缺口和前轮删除源码断言造成的覆盖损失仍保留。`testSets`、其他基线、历史 Proposed 映射和历史 Run 均未改写。

父级对 e228e76ce 以来 20 个有差异的非 Markdown 路径核对最终 fast 的 `material/source`，字节/存在性差异为 0。正式 Run 保留 d99601b61 与 dirty material 身份；之后的证据文档和 commit 不倒写运行身份。窗口 Run 后唯一源码调整为 Rust 探针的局部 Tauri 配置；窗口相关 producer、消费者和行为断言未再变更，其 35/35 证据仍适用。

最终提交前再次执行 quality source boundary、source size、两个相关 Change 的 OpenSpec strict 及 `git diff --check`，均通过。

本次提交仅收束已授权的五类失败、同根因关联消费者与必要 Catalog 资源接线：数据/错误合同、真实 Rust 编译边界、Catalog 漂移与范围语义、窗口受影响路径均有通过证据，独立 CR 无可行动 P1/P2。完整 fast 未通过仍是交付事实，不扩大到 Tilt 材料或存储用例稳定性修复。完整 Core/Host、其既有 ActionCommit/ManagedExecution fixture 漂移、其他浏览器失败、原生 App、真实 Agent 与 full 套件仍未完成验收。本次不推广 Current，也不代表 Ready、Human Accept、合并或发布。
