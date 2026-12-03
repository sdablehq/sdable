# 迁移归集快照

这是 2026-10-14 基线的工程清单，不被 runtime 导入，不是测试文件 registry。测试名枚举覆盖仓库 `.test/.spec/test/spec` 与 JS/TS 家族扩展；资源标签只扫描直接文本，下一批必须追溯 import 与真实 owner 后确定环境/fixture。没有标签不等于无副作用；React 标签不等于必须 DOM。运行框架由 TypeScript AST 顶层 ImportDeclaration 识别，node:test 优先；不会因测试正文包含 Playwright fixture 字符串而排除。Catalog 关联按当前 args/source 的直接路径与 glob 匹配，参数化/间接包脚本需单独核对。

当前 Catalog 共 50 Definition，34 个 node-test steps 涉及 30 Definition；其他步骤为 process 27、Playwright 7、cargo 20（主 Agent 独立核对，后续迁移以实际运行配置为准）。

## 共同机制：owner → 原生能力 → 适配 → 删除

| 现 owner / 具体调用方 | 原生能力 / 必要适配 | 删除与必要保留 |
| --- | --- | --- |
| catalog/source-inputs.nodeFiles → repository、runner/execution | 原生 Projects/include/filter 发现；冻结边界验证 project config 与选中材料 | 删 Node CLI parser；非 JS 的 Cargo/Python/process source 存在性检查因平台解释器不同而保留 |
| runner/execution.stepUnits、sharedNodeFiles、fileUses | 原生文件调度与 case 收集；多 Definition 关联同一次真实执行 | 删 JS 外层按文件调度/共享文件缓存；跨执行器 scheduler 保留预算/能力/锁语义 |
| runner/step.commandFor → adapters/node-reporter | 原生 Vitest reporter → Run case/module/终态投影 | 删 Node 重组/reporter/预算覆写 parser；Playwright/Rust parser 因不同执行器保留 |
| catalog/execution-budget → repository、step | 原生 workers 接受顶层已分配预算 | 删 nodeTestConcurrencyOverride；禁止项目绕开总预算，直接校验实际 Vitest 配置，不复制 CLI 语法 |
| runner/material、application-build → startRun | Projects/globalSetup/provide 消费资源 owner 固化输出 | 删 JS 相关脚本名猜测；保留源快照/产物摘要/不可变依赖依据，Rust/Playwright 未替换规则独立审视 |
| maintenance/agent.buildMaintenancePrompt → application 45/214 行、cases/maintenance/fixture | 生成 Vitest 源码并由相同原生项目发现 | 删 node:test prompt、绑定与模板；保留 immutable material 发布/CAS、Agent 调用权限与取消，属于治理而非测试加载 |
| cases/contracts/acp-plan-activity.test.ts | Vite/React 原生 transform 与直接 import | 删临时 esbuild bundle，不为测试另造打包器；产品构建 esbuild 不因测试迁移删除 |
| tooling/build/src/application-build-context.ts → fixtures/application-configuration、runner/application-build | fixture 调用 owner、provide 序列化已解析值 | 保留配置解析、固化、摘要与 build 输出；禁止 fixture 复刻配置规则 |
| runner/temporary-storage、native-cleanup、step stopTree | fixture 正常 teardown + 外层整轮回收 | 保留强杀后进程组/登记原生资源确认与证据保留；worker teardown 无法证明强杀后的清理 |
| run-store、reporters、schemas、workbench | reporter 真实结果投影 | 保留唯一持久 owner、历史读取、报告重建、多对多 Scenario 关联；不保留旧可执行 adapter |
| quality/tools/test-source-paths.ts → 正式产物边界 checks | 原生发现只负责执行 | 保留产物测试隔离识别器，它不是执行文件 registry；新增普通测试无需逐文件登记 |
| quality/package.json、tsconfig.tests.json → apps/packages/tooling 邻近测试 | 原生 Vite 加载 + 各包测试依赖声明 | 保留生产 tsconfig 排除测试；必须真实解析/typecheck，禁止隐式 hoist、别名或临时 bundle 遮盖缺依赖 |
| connectors/codex/package.json:test | 同一 Vitest 项目/配置 | 删除 `node --test src/ContextObservation.test.ts` 包入口，不能根入口迁移后留包旧入口 |

## 特别材料与同因关联

- quality/cases/runner/execution.test.ts 有内嵌 `node:test` 与 `--test` synthetic fixture（如 leaf/quiet/stable/first/second）；这是现执行器契约测试，随替换改为 Vitest，不以“fixture”名义保留旧执行分支。
- quality/cases/maintenance/fixture.ts 的 newTest/oldTest 和 steps 是当前维护协议 synthetic 材料，同步替换；quality/maintenance/application.ts 对旧命令的精确检查也要删除。
- quality/cases/scripts/storage-native-historical-producer.test.ts、storage-compatibility.test.ts、quality/fixtures/generate-session-history.ts 与实际历史来源/发布摘要保持固定。只迁移测试装配，不能刷新历史生产 bytes/checksum；当前合成模板与真实历史文件必须逐项区分。
- previews/web/src/preview-fixtures.ts 只有 browser-free/node:test 注释命中，不能误判为测试运行入口。
- 既有 desktop.test.ts 类型错误属于被迁移文件的验证基线，不能通过改断言、skip 或扩大修复范围制造通过。full coverage missing 50/stale 10 与 runner 迁移无已确认同因关系。

## 全量测试名枚举

共 243 个文件；范围外 Playwright 保留原入口。下表 owner 由具体文件与组内责任限定，不按目录断言 purity。

| 文件 | 建议批次/边界 | 直接资源线索 | 当前直接 Catalog 关联 |
| --- | --- | --- | --- |
| `apps/desktop/sidecars/npm/registry-operation.test.ts` | 3.3 资源复核（node:test） | fs, process, env | application-configuration |
| `apps/desktop/src/actions/changeQueryRequests.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-lifecycle |
| `apps/desktop/src/actions/executionErrorObserver.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/actions/projectProjectionCollection.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/features/chat/governancePresentation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `apps/desktop/src/features/chat/interactionTimeline.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `apps/desktop/src/features/chat/presentation/messageCache.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `apps/desktop/src/features/evidence/evidenceReviewPlacement.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `apps/desktop/src/features/projects/attemptResourceHistory.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-history-browser |
| `apps/desktop/src/features/projects/boardTimeRange.test.ts` | 3.3 资源复核（node:test） | env | change-lifecycle |
| `apps/desktop/src/features/projects/previewBrowser/displayPoint.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `apps/desktop/src/features/projects/projectPageRoute.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | setup-guide |
| `apps/desktop/src/features/projects/projectWindowLayout.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | project-window |
| `apps/desktop/src/features/projects/sessionFeedback.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-governance |
| `apps/desktop/src/features/projects/subagentDelegationPresentation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `apps/desktop/src/lib/agentToolResult.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core, chat-activity |
| `apps/desktop/src/lib/applicationErrorResults.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/lib/clipboard.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/lib/desktop.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/lib/errorReporting.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/lib/lifecycleResult.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `apps/desktop/src/preferences/themeStorage.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | about-settings |
| `connectors/codex/src/ContextObservation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `packages/service-runtime/src/process-group.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `previews/tauri/scripts/stage-cua-sdk.test.ts` | 3.3 资源复核（node:test） | fs, process | core |
| `previews/tauri/src/cua-sdk.test.ts` | 3.1 pure 候选（node:test） | mock | core |
| `quality/cases/catalog/repository.test.ts` | 3.3 资源复核（node:test） | fs, process, env, nested-old | test-workbench |
| `quality/cases/catalog/scenarios.test.ts` | 3.3 资源复核（node:test） | nested-old | test-workbench |
| `quality/cases/contracts/about-settings.test.ts` | 3.2 React（node:test） | fs, React | about-settings |
| `quality/cases/contracts/acp-plan-activity.test.ts` | 3.2 React（node:test） | fs, React | chat-activity |
| `quality/cases/contracts/action-resolution.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | action-resolution |
| `quality/cases/contracts/agent-brand-marks.test.ts` | 3.2 React（node:test） | fs, React | agent-brand |
| `quality/cases/contracts/agent-connection-entry.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | setup-guide |
| `quality/cases/contracts/agent-intent-empty-selection.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | setup-guide |
| `quality/cases/contracts/agent-model-discovery.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | setup-guide |
| `quality/cases/contracts/agent-turn-failure.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | project-entry-errors |
| `quality/cases/contracts/agent-turn-status.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `quality/cases/contracts/allure-atomic.test.ts` | 3.3 资源复核（node:test） | fs, nested-old | catalog |
| `quality/cases/contracts/allure-report.test.ts` | 3.3 资源复核（node:test） | fs, process, env | catalog |
| `quality/cases/contracts/appearance.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | about-settings |
| `quality/cases/contracts/authority-summary-pages.test.ts` | 3.2 React（node:test） | fs, React | service-runtime |
| `quality/cases/contracts/batch-context.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `quality/cases/contracts/board-time-query.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-lifecycle |
| `quality/cases/contracts/build-cache.test.ts` | 3.3 资源复核（node:test） | fs, process, env | catalog |
| `quality/cases/contracts/change-action-parity.test.ts` | 3.2 React（node:test） | fs, React | change-lifecycle |
| `quality/cases/contracts/change-activity.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-lifecycle |
| `quality/cases/contracts/change-deletion-progress.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-lifecycle |
| `quality/cases/contracts/change-deletion.test.ts` | 3.2 React（node:test） | fs, React | change-lifecycle |
| `quality/cases/contracts/change-detail-presentation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-history-browser, change-detail-presentation |
| `quality/cases/contracts/change-git-cache.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-detail-presentation |
| `quality/cases/contracts/change-identity-colors.test.ts` | 3.3 资源复核（node:test） | fs | 未匹配直接绑定；需原生发现 |
| `quality/cases/contracts/change-lifecycle.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-lifecycle |
| `quality/cases/contracts/change-operation-isolation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-lifecycle |
| `quality/cases/contracts/change-service-selection.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | service-runtime |
| `quality/cases/contracts/change-temporal-facts.test.ts` | 3.2 React（node:test） | fs, React | change-lifecycle |
| `quality/cases/contracts/chat-activity.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `quality/cases/contracts/chat-capability-views.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | definition-review |
| `quality/cases/contracts/chat-governance.test.ts` | 3.2 React（node:test） | fs, React | chat-governance |
| `quality/cases/contracts/control-plane-matrix.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | control-plane |
| `quality/cases/contracts/definition-review.test.ts` | 3.3 资源复核（node:test） | fs | definition-review |
| `quality/cases/contracts/draft-branch-confirmation.test.ts` | 3.2 React（node:test） | fs, React | definition-review |
| `quality/cases/contracts/entity-read-projection.test.ts` | 3.2 React（node:test） | fs, React | service-runtime |
| `quality/cases/contracts/enum-mapping.test.ts` | 3.3 资源复核（node:test） | fs, process | chat-activity |
| `quality/cases/contracts/error-projection.test.ts` | 3.2 React（node:test） | fs, React | core, project-entry-errors |
| `quality/cases/contracts/execution-read-merge.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-detail-presentation |
| `quality/cases/contracts/execution-startup-graph.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | change-detail-presentation |
| `quality/cases/contracts/guide-projection.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `quality/cases/contracts/host-task-boundaries.test.ts` | 3.3 资源复核（node:test） | fs, process, env | host-task-boundaries |
| `quality/cases/contracts/markdown-rendering.test.ts` | 3.2 React（node:test） | fs, React | markdown-rendering |
| `quality/cases/contracts/mcp-bridge-client.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | service-runtime |
| `quality/cases/contracts/mcp-tool-annotations.test.ts` | 3.2 React（node:test） | fs, React | service-runtime |
| `quality/cases/contracts/mcp-tool-schema.test.ts` | 3.3 资源复核（node:test） | fs | service-runtime |
| `quality/cases/contracts/module-errors.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `quality/cases/contracts/native-capabilities.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `quality/cases/contracts/native-channel-lifecycle.test.ts` | 3.3 资源复核（node:test） | fs, process, mock | core |
| `quality/cases/contracts/native-command-signatures.test.ts` | 3.3 资源复核（node:test） | fs | native-parity |
| `quality/cases/contracts/native-cua-agent.test.ts` | 3.3 资源复核（node:test） | fs, process, env | 未匹配直接绑定；需原生发现 |
| `quality/cases/contracts/native-cua-official-loop.test.ts` | 3.3 资源复核（node:test） | fs, process, env | 未匹配直接绑定；需原生发现 |
| `quality/cases/contracts/native-directory-sequence.test.ts` | 3.3 资源复核（node:test） | fs, process, env | 未匹配直接绑定；需原生发现 |
| `quality/cases/contracts/preview-fixtures.test.ts` | 3.3 资源复核（node:test） | fs | preview-fixtures |
| `quality/cases/contracts/preview-lifecycle.test.ts` | 3.2 React（node:test） | fs, React | service-runtime |
| `quality/cases/contracts/preview-mcp-result.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | core |
| `quality/cases/contracts/preview-runtime-resources.test.ts` | 3.3 资源复核（node:test） | fs, process | 未匹配直接绑定；需原生发现 |
| `quality/cases/contracts/preview-startup.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/contracts/preview-window-identity.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `quality/cases/contracts/product-copy-policy.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | copy |
| `quality/cases/contracts/project-entry-errors.test.ts` | 3.2 React（node:test） | fs, React | project-entry-errors |
| `quality/cases/contracts/project-git-collection.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | service-runtime |
| `quality/cases/contracts/provider-presentation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-activity |
| `quality/cases/contracts/quality-boundary.test.ts` | 3.3 资源复核（node:test） | fs, process, React, nested-old | test-workbench |
| `quality/cases/contracts/response-i18n.test.ts` | 3.2 React（node:test） | fs, React | core, response-i18n |
| `quality/cases/contracts/sdable-tool-presentation.test.ts` | 3.2 React（node:test） | fs, React | chat-activity |
| `quality/cases/contracts/service-configuration-descriptor.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | service-runtime |
| `quality/cases/contracts/service-runtime.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | service-runtime |
| `quality/cases/contracts/service-templates.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | service-runtime |
| `quality/cases/contracts/session-feedback.test.ts` | 3.2 React（node:test） | fs, React | chat-governance |
| `quality/cases/contracts/session-rail-presentation.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | chat-governance |
| `quality/cases/contracts/settings-startup.test.ts` | 3.2 React（node:test） | fs, React | setup-guide |
| `quality/cases/contracts/setup-guide.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | setup-guide |
| `quality/cases/contracts/source-size-policy.test.ts` | 3.3 资源复核（node:test） | fs | source-size |
| `quality/cases/contracts/stage-third-party-notices.test.ts` | 3.3 资源复核（node:test） | fs | catalog |
| `quality/cases/contracts/startup-error-presentation.test.ts` | 3.2 React（node:test） | fs, env, React | preview-browser |
| `quality/cases/contracts/tauri-application-identity.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/contracts/tauri-preview-window-management.test.ts` | 3.2 React（node:test） | fs, process, env, React | preview-window-native |
| `quality/cases/contracts/test-catalog.test.ts` | 3.3 资源复核（node:test） | fs | catalog |
| `quality/cases/contracts/test-runner.test.ts` | 3.3 资源复核（node:test） | fs | catalog |
| `quality/cases/contracts/theme-storage.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `quality/cases/maintenance/live.test.ts` | 2 接口/3.3 资源（node:test） | fs, process, env, nested-old | scenario-maintenance-live |
| `quality/cases/maintenance/service.test.ts` | 2 接口/3.3 资源（node:test） | fs, nested-old | test-workbench |
| `quality/cases/preview/accept-preflight.spec.ts` | 范围外 Playwright（Playwright） | React | accept-interaction |
| `quality/cases/preview/accept-progress-dialog.spec.ts` | 范围外 Playwright（Playwright） | React | accept-interaction |
| `quality/cases/preview/accept-results.spec.ts` | 范围外 Playwright（Playwright） | React | accept-interaction |
| `quality/cases/preview/acceptance-stop.spec.ts` | 范围外 Playwright（Playwright） | React | accept-interaction |
| `quality/cases/preview/agent-absent-entry.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-connection-layers.spec.ts` | 范围外 Playwright（Playwright） | env, React | application-configuration |
| `quality/cases/preview/agent-connection-notice.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-history-refresh.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-history.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-initialization.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-intents.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-model-discovery.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-model-selection.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-runtime-recovery.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/agent-turn-status.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/app-exit-progress.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/app-update.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/appearance.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/application-configuration.spec.ts` | 范围外 Playwright（Playwright） | React | application-configuration |
| `quality/cases/preview/application-error-boundaries.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/approval-review-presentation.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/change-deletion-progress.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/change-description-openspec.spec.ts` | 范围外 Playwright（Playwright） | fs | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/change-description-presentation.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/change-detail-status.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/change-history.spec.ts` | 范围外 Playwright（Playwright） | fs, React | change-history-browser |
| `quality/cases/preview/change-workspace.spec.ts` | 范围外 Playwright（Playwright） | 未见直接资源线索 | project-window |
| `quality/cases/preview/chat-capability-views.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/chat-surface-interactions.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/chat-turn-presentation.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/composer-selectors.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/composer-submission.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/definition-confirmation.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/definition-content.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/definition-reference-links.spec.ts` | 范围外 Playwright（Playwright） | fs, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/definition-revision.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/dialog-portal.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/domain-content-appearance.spec.ts` | 范围外 Playwright（Playwright） | fs, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/entity-read-projection.spec.ts` | 范围外 Playwright（Playwright） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/evidence-original.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/evidence-review-entry.spec.ts` | 范围外 Playwright（Playwright） | env, React | change-history-browser |
| `quality/cases/preview/evidence-review-rail.spec.ts` | 范围外 Playwright（Playwright） | env, React | change-history-browser |
| `quality/cases/preview/evidence-review-result.spec.ts` | 范围外 Playwright（Playwright） | env, React | change-history-browser |
| `quality/cases/preview/execution-content.spec.ts` | 范围外 Playwright（Playwright） | fs, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/execution-workspace.spec.ts` | 范围外 Playwright（Playwright） | fs, React | change-history-browser |
| `quality/cases/preview/global-error-notifications.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/guide-inline.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/input-focus.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/internal-activity-history.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/lifecycle-opening.spec.ts` | 范围外 Playwright（Playwright） | React | lifecycle-guide-browser |
| `quality/cases/preview/markdown-task-lists.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/native-preview-permissions.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/preview-capture-deletion.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/preview-lifecycle.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/preview-scenario.spec.ts` | 范围外 Playwright（Playwright） | fs, process, env | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/project-git-refs.spec.ts` | 范围外 Playwright（Playwright） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/project-opening.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/project-session-rail.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/project-window.spec.ts` | 范围外 Playwright（Playwright） | 未见直接资源线索 | project-window |
| `quality/cases/preview/readable-evidence-review.spec.ts` | 范围外 Playwright（Playwright） | env, React | change-history-browser |
| `quality/cases/preview/ready-rework-dialog.spec.ts` | 范围外 Playwright（Playwright） | React | accept-interaction |
| `quality/cases/preview/related-change-selection.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/runtime-configuration.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/session-draft-binding.spec.ts` | 范围外 Playwright（Playwright） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/session-execution-feedback.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/session-feedback.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/session-message-queue.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/session-speed.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/settings-agent-catalog.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/settings-cascade.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/settings-closeout.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/settings-connection-repair.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/settings-dependencies.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/settings-startup.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/storage-preparation.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/structured-error-consumers.spec.ts` | 范围外 Playwright（Playwright） | React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/subagent-delegation.spec.ts` | 范围外 Playwright（Playwright） | env, React | change-history-browser |
| `quality/cases/preview/subagent-detail.spec.ts` | 范围外 Playwright（Playwright） | env, React | change-history-browser |
| `quality/cases/preview/subagent-interaction.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/subagent-rail.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/subagent-transcript.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/tool-details.spec.ts` | 范围外 Playwright（Playwright） | fs, env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/user-input.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/workspace-projection-lifecycle.spec.ts` | 范围外 Playwright（Playwright） | 未见直接资源线索 | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/workspace-settings.spec.ts` | 范围外 Playwright（Playwright） | env, React | 未匹配直接绑定；需原生发现 |
| `quality/cases/preview/workspace-usage.spec.ts` | 范围外 Playwright（Playwright） | React | change-history-browser |
| `quality/cases/runner/artifact-current.test.ts` | 2 接口/3.3 资源（node:test） | fs, process, env | test-workbench |
| `quality/cases/runner/execution.test.ts` | 2 接口/3.3 资源（node:test） | fs, process, env, nested-old | test-workbench |
| `quality/cases/runner/material-cache.test.ts` | 2 接口/3.3 资源（node:test） | fs, process, env | test-workbench |
| `quality/cases/runner/native-cleanup.test.ts` | 2 接口/3.3 资源（node:test） | fs, process, env | test-workbench |
| `quality/cases/runner/native-webdriver.test.ts` | 2 接口/3.3 资源（node:test） | env | test-workbench |
| `quality/cases/runtime/preview-tauri/error-diagnostics.test.ts` | 3.3 资源复核（node:test） | fs, process | 未匹配直接绑定；需原生发现 |
| `quality/cases/runtime/preview-tauri/preview-agent-indicator.test.ts` | 3.3 资源复核（node:test） | fs, process | core |
| `quality/cases/runtime/preview-tauri/provider-writer-lock.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/runtime/service-bundle/environment.test.ts` | 3.3 资源复核（node:test） | fs, process | core |
| `quality/cases/runtime/service-bundle/host-cascade-exit.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/runtime/service-bundle/managed-json.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `quality/cases/runtime/service-bundle/native.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/runtime/service-bundle/operation.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/runtime/service-bundle/publication.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `quality/cases/runtime/service-bundle/shell.test.ts` | 3.3 资源复核（node:test） | fs, process | core |
| `quality/cases/runtime/service-bundle/state.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `quality/cases/runtime/service-bundle/storage-formats.test.ts` | 3.3 资源复核（node:test） | fs | core |
| `quality/cases/runtime/service-bundle/storage-maintenance.test.ts` | 3.3 资源复核（node:test） | fs, process, env | core |
| `quality/cases/scripts/build-frontend.test.ts` | 3.3 资源复核（node:test） | fs, process | catalog |
| `quality/cases/scripts/package-tauri.test.ts` | 3.3 资源复核（node:test） | fs, process, env | catalog |
| `quality/cases/scripts/release-framework.test.ts` | 3.3 资源复核（node:test） | fs | release-framework |
| `quality/cases/scripts/release-packaging.test.ts` | 3.2 React（node:test） | fs, process, env, React | catalog |
| `quality/cases/scripts/session-history-provenance.test.ts` | 3.3 资源复核（node:test） | fs, process | 未匹配直接绑定；需原生发现 |
| `quality/cases/scripts/stage-cua-driver.test.ts` | 3.3 资源复核（node:test） | fs, process | core |
| `quality/cases/scripts/stage-tilt.test.ts` | 3.3 资源复核（node:test） | fs, process | catalog |
| `quality/cases/scripts/storage-compatibility.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | release-framework |
| `quality/cases/scripts/storage-distribution.test.ts` | 3.3 资源复核（node:test） | fs | release-framework |
| `quality/cases/scripts/storage-native-historical-producer.test.ts` | 3.3 资源复核（node:test） | fs, process | release-framework |
| `quality/cases/scripts/tilt-notices.test.ts` | 3.3 资源复核（node:test） | fs, process | catalog |
| `quality/cases/typescript/staging.test.ts` | 3.3 资源复核（node:test） | fs, process | typecheck |
| `quality/cases/typescript/typecheck.test.ts` | 3.3 资源复核（node:test） | fs | typecheck |
| `quality/cases/workbench/execution-options.test.ts` | 3.3 资源复核（node:test） | fs | test-workbench |
| `quality/cases/workbench/execution-view.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | test-workbench |
| `quality/cases/workbench/maintenance-view.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | test-workbench |
| `quality/cases/workbench/result-projection.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | test-workbench |
| `quality/cases/workbench/roundtrip.test.ts` | 3.3 资源复核（node:test） | fs | test-workbench |
| `quality/cases/workbench/scenario-actions.test.ts` | 3.3 资源复核（node:test） | fs | test-workbench |
| `quality/cases/workbench/scenario-evidence.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | test-workbench |
| `quality/cases/workbench/scenario-view.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | test-workbench |
| `quality/cases/workbench/server.test.ts` | 3.3 资源复核（node:test） | fs | test-workbench |
| `quality/cases/workbench/testset-tree.test.ts` | 3.1 pure 候选（node:test） | 未见直接资源线索 | test-workbench |
| `quality/fixtures/fake-cua-sdk.test.ts` | 3.3 资源复核（node:test） | fs | preview-window-native |
| `quality/runner/application-build.test.ts` | 2 接口/3.3 资源（node:test） | fs | application-configuration |
| `tooling/build/src/application-build-context.test.ts` | 3.3 资源复核（node:test） | fs, env | application-configuration |
| `tooling/build/src/application-configuration.test.ts` | 3.3 资源复核（node:test） | fs, env | application-configuration, release-framework |
| `tooling/build/src/connector-catalog.test.ts` | 3.3 资源复核（node:test） | fs, process, env | release-framework |
| `tooling/build/src/prepare-local-delivery-registry.test.ts` | 3.3 资源复核（node:test） | fs, process, env | application-configuration |
| `tooling/build/src/prepare-local-delivery.test.ts` | 3.3 资源复核（node:test） | fs, process, env | application-configuration |

## 第 2 批迁移记录

本表主体保留第 1 批的 243 文件基线快照，不供运行时使用。第 2 批删除 `quality/cases/contracts/test-runner.test.ts`，其唯一 Run store 契约迁至 `quality/runner/run-store.vitest.test.ts` 并使用 Vitest；Catalog 原 Node 选择移除此文件，新增原生 project 绑定。新增 `quality/cases/runner/vitest-execution.vitest.test.ts` 为 Runner 冻结、结果、重复和资源清理集成契约，采用 test.extend；其隔离程序仅为真实故障注入，不注册为产品文件列表。其余基线组尚未迁移，执行器退役与资源 owner 迁移按 tasks 继续。

第 2 批独立 CR 后新增 `quality/cases/runner/vitest-selection.vitest.test.ts`，聚焦原生名字/行选择与显式 skip 的真实投影回归；没有替换其他原 Node 组或新增产品测试注册机制。

## 第 3.3b 批实际迁移快照

本批 23 个真实文件如下；仅交接清单，不用于运行时发现。旧 .test.ts 入口删除，包 glob 与 Catalog 原生 filters 承担实际发现。历史 producer 与已发布审计路径不机械改名。

- `previews/tauri/scripts/stage-cua-sdk.vitest.test.ts`
- `quality/cases/contracts/build-cache.vitest.test.ts`
- `quality/cases/contracts/module-errors.vitest.test.ts`
- `quality/cases/contracts/native-command-signatures.vitest.test.ts`
- `quality/cases/contracts/stage-third-party-notices.vitest.test.ts`
- `quality/cases/scripts/build-frontend.vitest.test.ts`
- `quality/cases/scripts/package-tauri.vitest.test.ts`
- `quality/cases/scripts/release-framework.vitest.test.ts`
- `quality/cases/scripts/release-packaging.vitest.test.ts`
- `quality/cases/scripts/session-history-provenance.vitest.test.ts`
- `quality/cases/scripts/stage-cua-driver.vitest.test.ts`
- `quality/cases/scripts/stage-tilt.vitest.test.ts`
- `quality/cases/scripts/storage-compatibility.vitest.test.ts`
- `quality/cases/scripts/storage-distribution.vitest.test.ts`
- `quality/cases/scripts/storage-native-historical-producer.vitest.test.ts`
- `quality/cases/scripts/tilt-notices.vitest.test.ts`
- `quality/cases/typescript/staging.vitest.test.ts`
- `quality/cases/typescript/typecheck.vitest.test.ts`
- `tooling/build/src/application-build-context.vitest.test.ts`
- `tooling/build/src/application-configuration.vitest.test.ts`
- `tooling/build/src/connector-catalog.vitest.test.ts`
- `tooling/build/src/prepare-local-delivery-registry.vitest.test.ts`
- `tooling/build/src/prepare-local-delivery.vitest.test.ts`

资源分组：构建配置/本地交付 5；scripts 的构建、发布、staging 与历史材料 11；TypeScript owner 2；构建缓存/notice/native contract 4；Preview CUA SDK staging 1。旧文件名可执行消费者审计无残留，真实构建摘要没有额外命中需要改动；原有 connector 摘要继续读取先前已迁移的 ContextObservation.vitest.test.ts。

## 第 3.3c 批实际迁移快照

基线 ec4f7a76b，实际23文件，原位置原生发现。按磁盘/格式/日志、真实 Bundle/Preview/SDK 子进程、Host compiler/Clippy 三组复核 owner，不按目录假定纯函数。

- `packages/service-runtime/src/process-group.vitest.test.ts`
- `quality/cases/runtime/service-bundle/managed-json.vitest.test.ts`
- `quality/cases/runtime/service-bundle/shell.vitest.test.ts`
- `quality/cases/runtime/service-bundle/native.vitest.test.ts`
- `quality/cases/runtime/service-bundle/host-cascade-exit.vitest.test.ts`
- `quality/cases/runtime/service-bundle/operation.vitest.test.ts`
- `quality/cases/runtime/service-bundle/publication.vitest.test.ts`
- `quality/cases/runtime/service-bundle/environment.vitest.test.ts`
- `quality/cases/runtime/service-bundle/storage-maintenance.vitest.test.ts`
- `quality/cases/runtime/service-bundle/state.vitest.test.ts`
- `quality/cases/runtime/service-bundle/storage-formats.vitest.test.ts`
- `quality/cases/runtime/preview-tauri/error-diagnostics.vitest.test.ts`
- `quality/cases/runtime/preview-tauri/provider-writer-lock.vitest.test.ts`
- `quality/cases/runtime/preview-tauri/preview-agent-indicator.vitest.test.ts`
- `quality/fixtures/fake-cua-sdk.vitest.test.ts`
- `quality/cases/contracts/host-task-boundaries.vitest.test.ts`
- `quality/cases/contracts/native-capabilities.vitest.test.ts`
- `quality/cases/contracts/native-channel-lifecycle.vitest.test.ts`
- `quality/cases/contracts/preview-runtime-resources.vitest.test.ts`
- `quality/cases/contracts/preview-startup.vitest.test.ts`
- `quality/cases/contracts/preview-window-identity.vitest.test.ts`
- `quality/cases/contracts/tauri-application-identity.vitest.test.ts`
- `quality/cases/contracts/tauri-preview-window-management.vitest.test.ts`

## 3.3d 实际文件所有权

六项旧 Node 文件均删除，同位置改为 `.vitest.test.ts`：

- apps/desktop/sidecars/npm/registry-operation
- quality/cases/contracts/mcp-tool-schema
- quality/cases/contracts/mcp-tool-annotations
- quality/cases/contracts/native-directory-sequence
- quality/cases/contracts/native-cua-official-loop
- quality/cases/contracts/native-cua-agent

另改 quality/acceptance/native-host.rs、quality/catalog/definitions.json 以及本 Change 的 design/inventory/tasks/verification。无 package/config/lock、产品或 Runner 改动。Catalog 只修改所拥有的 steps/source，其余字段严格保持。

### 3.3f 实际维护 owner 文件

- `quality/maintenance/{agent,application}.ts`：关闭旧 Node 生成协议，切换原生绑定。
- `quality/cases/maintenance/{fixture,service.vitest.test,live.vitest.test}.ts`：临时仓库与原生生命周期；原 service.test.ts/live.test.ts 已删除。
- `quality/vitest.config.ts`、`quality/typecheck.ts`、`quality/cases/typescript/typecheck.vitest.test.ts`：生成后缀发现与类型扫描契约。
- `quality/catalog/definitions.json`：仅维护 steps/source；test-workbench 混合旧 step 拆出维护消费者。
- 本 Change design/tasks/inventory/verification：工程边界与实际证据。

## 3.3e 最后19个入口与退役所有权

原文件均在同目录替换为`.vitest.test.ts`：

- workbench：scenario-actions、server、roundtrip、execution-options（4）。
- contracts：allure-report、test-catalog、enum-mapping、change-identity-colors、definition-review、source-size-policy、quality-boundary、preview-fixtures、allure-atomic（9）。
- runner：native-webdriver、execution、native-cleanup（3）。
- catalog：repository、scenarios（2）。
- apps/desktop/src/features/projects：boardTimeRange（1）。

当前执行控制面：catalog/{source-inputs,execution-budget,repository,definitions,schema.generated}、contracts/{catalog.schema,workbench-api}、runner/{execution,step,types}；删除runner/adapters/node-reporter.ts。既有原生合同vitest-execution承接旧专属契约；workbench/{fixture,typed-fixtures,scenario-evidence}、workbench/src/execution-view、vitest.config、maintenance/live和previews/web/src/preview-fixtures为必要接线。没有锁文件、包依赖或产品行为修改。

零残留审查保留项：runner/types的历史Recorded类型；schemas/run-summary.schema.json历史enum；vitest-execution的v3历史fixture；maintenance/service与catalog/repository的旧协议拒绝fixture；quality-boundary的禁止生产测试import fixture；Rust tests里的node_runtime_basis/digest字符串。这些均不构成当前Node执行入口。历史设计/验证记录保持原文。


手工React加载审查：迁移后的`.vitest.test.*`没有旧SSR/esbuild执行loader；release-packaging中的esbuild文字是生产打包owner的stub fixture。现有Playwright `.spec.ts`、browser独立检查、verify-history-host-consumer与export-readme-banner仍用esbuild装配浏览器页面/产物，属于保留的Playwright、独立browser及产物owner；本批不替换这些执行协议，不声称全仓esbuild调用为零。
