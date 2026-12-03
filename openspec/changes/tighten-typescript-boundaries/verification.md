# TypeScript 迁移验证记录

执行日期：2026-09-30。迁移基线为 `5d86ec1dd`；本提交的直接父提交 `da1d80c3a` 只包含另行授权的 Cua 协议 fixture 修正。本记录属于内部工程证据，不定义产品行为或 Human 验收结论。

## 交付范围

192 份维护 JS/MJS/JSX 源码迁为 TS/TSX，旧维护入口删除。统一入口为 `pnpm typecheck`，应用、Node、测试和工作台共 4 个项目覆盖 656 份维护源码。生成类型继续来自既有 JSON Schema 和 Rust 合约。冻结历史解码器、固定外部程序 fixture 与内容寻址生成材料保留既有身份；分发产物仍使用原有 JavaScript 入口。

严格基线包含 `strict`、`noImplicitAny`、索引缺失、可选属性、返回值、override、switch fallthrough、未使用声明及参数检查。对迁移前后源码作比较，未新增显式 any、`@ts-ignore` 或 `@ts-nocheck`；这不表示既有显式 any 已被全量删除。第三方声明继续使用既有 `skipLibCheck` 边界。

## 已执行验证

| 命令或检查 | 结果及证据边界 |
| --- | --- |
| `pnpm typecheck`，并由最终 `pnpm build` 再次调用 | 4 个项目、656 份维护源码通过；无遗漏维护 TS 源码或未迁移普通 JS。包含生成类型新鲜度检查。 |
| `pnpm build` | 运行资源准备、统一类型检查、正式前端构建通过；Vite 转换 3133 个模块。日志保留于本地 `.test-results/typescript-migration/final-build.log`。 |
| `node --test --test-reporter=tap --test-concurrency=2 <144 个测试文件>` | 787 项：773 通过、6 失败、8 跳过。全部 6 项失败均经原始基线复核；详情见下表。实际文件清单及退出码在 `.test-results/typescript-migration/final-node-verified.json`，原始输出在同目录 `final-node-verified.tap`。 |
| `quality/cases/typescript/typecheck.test.ts` 与 `staging.test.ts`，包含于上述 Node 执行 | 7 项通过：正常覆盖、隐式 any 拒绝、遗漏源码拒绝、普通 JS 拒绝、两个 Preview 构建命令在类型检查失败时停止，以及源码/分发一致性、转译失败保留旧输出。 |
| `quality/cases/scripts/release-packaging.test.ts`，包含于上述 Node 执行 | 4 项通过；修改共同转译器会使两个 Preview 包的缓存失效，再次运行可命中缓存。 |
| 全量 Playwright Preview 回归 | 210 项：208 通过、2 失败；两项在独立原始基线中复现。Capture 错误详情前缀与历史 Runtime alert 的差异保持原断言，未擅自修复。 |
| 最后清除未使用声明后的两个受影响 Playwright 文件 | `chat-turn-presentation.spec.ts` 和 `settings-connection-repair.spec.ts` 共 18 项通过。其余改动没有新增界面行为。 |
| `node .runtime/openspec/package/bin/openspec.js validate --all --strict` | 69 项通过，0 失败。使用标准 `skip_specs: true` 表达工程 Change 没有产品差量；未推广 Current。 |
| Catalog Schema、preflight 与 Current coverage | 0 Schema diagnostics；50 个 Definition、2 个 Test Set；1493 个 Current Scenario、0 未绑定；18 个 release-verification Scenario。3 个既有绑定仍待维护，绑定不等于执行。 |
| `node quality/checks/check-source-size.ts` | 通过；1000 行上限与 3 个中央登记的声明式例外保持不变。额外检查修改后达到 900 行的 TS 文件，仅命中既有声明式 locale 目录。 |
| `node quality/checks/check-quality-boundary.ts` | 源码边界通过。 |
| `node quality/checks/check-quality-boundary.ts --dist dist` | 最终前端构建产物边界通过。 |
| 冻结源码比对 | 3 个历史 JS 解码器的路径和 SHA-256 与迁移基线完全一致；没有修改冻结 Rust 迁移实现或存储兼容锁。 |
| `node scripts/check-release-framework.ts check` | 3 个 release unit 的版本与全部已暂存路径归属通过。 |
| `node scripts/check-release-framework.ts impact 5d86ec1dd` | 受影响单元与本地 intent 均为 app、preview-tauri、preview-web；未进行发布。 |
| 公共文档验证 | `docs/public/testing-workbench.md` 的 YAML、必填字段、真实时间、索引、内部链接、sources/脚注和敏感路径检查通过。 |

测试执行使用本 worktree 构建的 `target/debug/bundle-writer-lock`，通过 `SDABLE_TEST_BUNDLE_WRITER_LOCK` 明确指定。没有借用或关闭其他工作区的进程。

## 保留的失败与限制

| 项目 | 实际结果与原始基线证据 |
| --- | --- |
| Service Bundle native 三项 | 原 helper 从 stderr 读取失败，但原 entry 把结构化错误写到 stdout；独立解包原 runtime、stager 和测试后同样 3/3 失败。 |
| Tauri application identity 一项 | 同一 stdout/stderr 测试传输问题；迁移后使用实际暂存分发入口仍失败，原始基线同样失败。 |
| enum mapping 一项 | 直接 `rustc` 无法链接 `sdable_core`，报 E0433；相关 Rust 源码未修改，原始基线同样失败。 |
| change operation isolation 一项 | 原有静态正则漏匹配 Rust 调用中的 `&frozen.principle_keys`；原始测试与源码存在相同差异。 |
| Cua deadline 间歇失败 | 独立 Catalog 步骤曾以 `unhandledRejection: Cua session ended` 失败。当前定向重复第 6 次失败；独立导出的 `5d86ec1dd` 原始测试第 2 次同样失败。最终 787 项回归中通过，不能视为竞态已消失。定向命令为 `node --test --test-reporter=tap --test-name-pattern='operation deadline closes' quality/cases/contracts/native-channel-lifecycle.test.ts`；原始基线使用其 `.mjs` 入口。定向输出已在执行记录中保留，未另存日志文件。 |
| 两项 Preview 浏览器失败 | 独立原始基线同样复现；基线 JSON 证据为 `.test-results/typescript-migration/browser-head-capture-result.json` 和 `browser-head-execution-result.json`。 |
| 写入清单检查 | `node scripts/check-storage-writers.ts` 仍因既有 `src-tauri/src/service_bundle.rs` 摘要不一致失败；原始基线存在相同差异。其他迁移写入来源和登记匹配，没有改写该 Rust 摘要。 |
| 第三方分发材料 | 最终构建报告 958 个包、1 个缺失许可文本及尚未暂存 Swift 依赖检出。非严格开发构建通过不证明严格许可收集或正式发布通过。 |
| Current coverage | workspace-runtime 的 3 项既有绑定尚不可执行；见迁移发现记录。 |

上述失败没有删除、跳过或弱化断言，也没有改写产品逻辑来消除红色结果。早期失败运行的 `final-node-tests.tap` 和结果 JSON 同样保留，没有用最终输出覆盖失败历史。完整问题归集见 [迁移发现记录](../../../docs/refactor/typescript-migration-follow-ups.md)。

本次证明静态检查、维护源码执行、fixture、前端和运行资源构建及分发接线；未执行安装后的 Tauri 原生全流程、真实 Provider、真实桌面 Cua、签名/公证发布或 Human Accept。commit 仅收束本次工程改动，主工作区及其并发改动保持独立。

## 2026-10-01：受管 worktree 扫描边界修复

### 问题归集与根因

统一入口报 `0 project(s), 2508 uncovered source(s), 562 untyped source(s)`。在实际工作区复跑 `checkTypeScriptProjects` 得到相同结果；扫描归类确认 2508 份 TS 与 562 份 JS 全部位于 `.sdable/worktree/`。四个当前编译项目均无诊断失败，两类报错属于同一原因：`inspectTypeScriptSources` 遗漏 `.sdable` 受管目录边界，把其他检出的源码算入当前根目录的维护源码。

`quality/config/source-size-policy.ts` 已排除 `.sdable`，Core 的 Git material 边界也将其定义为受管控制目录。本次只在现有类型扫描器补齐同一目录边界；检查根目录内的维护源码、严格编译配置、生成类型新鲜度及既有 JS 例外保持原语义。新增集成用例证明父根检查不扫描嵌套 worktree，而直接以 worktree 为根时仍发现并拒绝隐式 any 与普通 JS。

### 执行结果

| 执行 | 结果与证据边界 |
| --- | --- |
| 修复前定向回归：`node --test --test-reporter=tap --test-name-pattern='managed worktrees' quality/cases/typescript/typecheck.test.ts` | 1 项失败，报 `0 project(s), 1 uncovered source(s), 1 untyped source(s)`，复现同一误扫原因。 |
| 修复后 `pnpm typecheck` | 通过；4 个项目、659 份维护源码，遗漏源码与未迁移普通 JS 均为 0，包含生成类型校验。首次运行因只读沙箱禁止生成类型校验创建临时目录而报 `EPERM`；允许临时目录写入后重跑通过。 |
| `node --test --test-reporter=tap quality/cases/typescript/typecheck.test.ts quality/cases/typescript/staging.test.ts` | 9 项通过，0 失败、0 跳过；覆盖本次父根/worktree 隔离、真实遗漏源码/隐式 any/普通 JS 拒绝、Preview 构建停止和原有分发成功/失败行为。 |
| `OPENSPEC_TELEMETRY=0 node .runtime/openspec/package/bin/openspec.js validate --all --strict` | 73 项通过，0 失败；继续使用本 Change 的 `skip_specs: true`，没有产品差量或 Current 推广。 |
| `loadCatalog`、`validateCatalog`、`inspectCurrentScenarios` 与 `projectScenarios` | Catalog 结构校验通过：39 个 Definition、2 个 Test Set、1548 个 Current Scenario；36 项待维护，其中 33 项未绑定，不能报告完整 coverage 通过。 |
| `node quality/checks/check-source-size.ts`、`git diff --check` | 通过；源码规模策略保持原边界。 |
| `node scripts/check-release-framework.ts check` | 首次失败：`Unclassified tracked paths: scripts/stage-cua-sdk.ts`。用户随后明确授权补充修复；登记 `preview-tauri` 归属后通过，3 个独立发布单元的版本与全部跟踪路径归属一致。 |
| `node --test --test-reporter=tap quality/cases/scripts/release-framework.test.ts` | 10 项通过，0 失败、0 跳过；保留版本漂移、独立与共享归属、未知路径及不匹配发布声明的拒绝语义。 |
| 既有 `classifyReleaseImpact` 对 SDK 路径的实际规则验证 | 仅 `preview-tauri` 受影响，未知路径为 0；缺少 Tauri 变更声明时仍报告 missing，加入对应合成声明路径后 missing/extra 均为空。没有写入该合成声明文件。 |
| `node scripts/check-release-framework.ts impact HEAD` | 通过：`Affected: none; release intent: none`。本次只有工程检查、规则与内部记录变更，无需产品版本提升或发布声明。 |

### 附带问题与限制

coverage 的 36 项待维护按能力分布为 application-settings 5、application-visual-system 16、behavior-catalog 7、principle-management 4、project-management 1、workspace-runtime 3。已用 `git diff --exit-code HEAD -- openspec/specs quality/catalog/definitions.json quality/catalog-preflight.ts quality/scenarios/catalog.ts` 确认对应 Current、Catalog 和投影实现均与任务开始时 HEAD 一致；该问题不阻塞本次工程扫描修复，未扩围修改绑定或产品行为。

发布门禁的既有遗漏已在用户明确授权后收束。首次失败时 `git diff --exit-code HEAD -- scripts/stage-cua-sdk.ts scripts/check-release-framework.ts release` 通过，确认问题位于未修改基线；`scripts/stage-preview-tauri.ts` 的实际调用与 `scripts/package-preview-bundle.ts` 的 Tauri 构建输入共同证明 SDK 暂存脚本属于 `preview-tauri`。本次在唯一规则表 `release/impact-rules.json` 补充该映射，复用 Current「Preview Bundle 独立版本与发布／单独发布一个 Preview」及 active `migrate-cua-native-sdk` 的 SDK 分发范围；不改产品 delta、打包执行、版本或声明。原始失败事实保留，修复后的发布门禁与对应测试均通过。

本次证据为实际仓库静态类型检查及临时目录集成测试。未执行原生 App、真实 Agent、完整产品构建或发布验收；不声明 SDable Run、Ready 或 Human Accept。
