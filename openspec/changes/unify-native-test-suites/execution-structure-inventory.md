# 执行结构归位清单

阶段 2 静态快照，基于阶段 1 提交 d14e5ccf5 及当时的工作树。未运行 Vitest、Cargo、编译、构建或 full。模式匹配、文本引用与词法候选不等于真实执行发现或已验证行为。

## 范围与读法

- [文件归位表](execution-structure-files.tsv)：空字段以 — 表示无或不适用；每行一个现有文件，含职责、执行提示、目标、处置、负责阶段、候选行号与直接引用线索。
- [执行入口表](execution-structure-entries.tsv)：package scripts、Catalog 每个原生步骤、Cargo workspace/package、CI、工作台和 benchmark 等入口。命令仅抄录，不执行。
- [引用证据表](execution-structure-edges.tsv)：含测试或装配端点的路径字面量、import/URL、Rust 模块候选。字符串引用可能是类型导入或被测输入，必须沿调用链裁定；未命中字面量不能证明无消费者。

以 Git 受控文件及非忽略未跟踪文件为全集。扫描 JS/TS 的测试命名及框架导入、Rust 的外部/内部 cfg(test) 与 test 属性、tests/fixture 支持文件、全部 quality 代码和配置；追入可解析的测试支持依赖。补齐 Python unittest/转换工具、Swift、大小写不同的 TestFixtures、Rust feature/裸相对路径模块及 include_bytes 输入材料。补读 package scripts、Catalog steps、Cargo manifests、CI 与动态构建入口。依赖安装、生成产物、历史运行快照不在源码全集中。

本轮扫描基准含 7,080 个受控文件；记录 2,418 个文件归位、111 个入口绑定、6,634 条引用候选。438 个 Vitest 测试文件按当前配置静态匹配为 393 个单项目命中、45 个暂缓排除，无未归属或多项目命中的测试文件。独立 preview-protocol 的 4 个文件包括首发暂缓能力，不能把它的独立发现算进 fast/full。

词法扫描有 453 个文件命中渲染、事件、时间、全局环境或资源候选。它们均有负责阶段，尚未逐项判为应删/应留；这是阶段 4、5 的输入，不是 453 个已确认缺陷或“清零”结果。Rust 原生用例的精确展开及过滤仍需框架发现，静态 cfg/模块不能替代编译证据。

## 执行结构

| 路径 | 原生执行边界 | 生命周期/结果 |
| --- | --- | --- |
| root test:fast / check | run-test-plan → Catalog → vitest-entry / 工程步骤 | Catalog 选择；原生框架负责用例；Run/官方报告保留终态 |
| root test:full / check:release | 同一入口，full 范围 | 本轮不运行；静态追踪选择 |
| root / quality test:vitest | Vitest run → quality/vitest.config.ts | 14 个项目，原生发现及初始化；直接入口不代表首发默认范围 |
| quality 工作台 | server → 既有 startRun | 同一 Catalog；工作台实现不是应删除的装配 |
| quality benchmark | benchmark → 既有执行入口 | 本轮不启动或增加重复执行 |
| Rust Core / Host | Cargo workspace、owner cfg(test)、nextest / 原生步骤 | 原生发现、取消及结果；进程边界不转成 JS 假实现 |
| Preview Rust integration | 独立 Cargo package 与 Catalog 条件 | 暂缓边界，不宣称首发已覆盖 |
| Host native_preview feature | acceptance_test_support → Vitest / Node / 原生验收 | 保留真实 Host 接线；阶段4核对其调度与等待；commands 的 review_ready_fixture 同样登记 feature 消费者 |
| quality/checks 原生/live | 已有 Catalog steps 或明确脚本入口 | 平台/Agent/GUI 驱动，保留实际失败 |
| production-build CI | 生产构建工作流 | 不是第二 JS 测试 runner；本轮不运行 |

当前 fast 的 Vitest 节点选择为 quality、apps/desktop、previews/web、previews/tauri、tooling/build、packages/service-runtime、packages/node-operations、third-party/tilt；full 在此基础上还选择 apps/desktop-browser、quality-browser 和 quality-ui*，其他工程与原生步骤见入口表。来源是当前 Catalog 绑定和既有 selection 逻辑，不能替代阶段 6 的实际发现证据。

| 项目 | 静态命中文件 | 边界 |
| --- | ---: | --- |
| quality | 55 | Node 集成/契约 |
| quality-preview-protocol | 4 | 独立协议/产物 |
| quality-openspec | 1 | OpenSpec 材料 |
| quality-ui | 21 | Playwright 页面驱动 |
| quality-ui-app | 9 | 共享 App 构建、按例新 context |
| apps/desktop-browser | 120 | 源码邻近 Browser Mode |
| quality-browser | 72 | 集成 Browser Mode |
| apps/desktop | 103 | 源码邻近 Node |
| tooling/build | 5 | 构建工具 |
| packages/service-runtime / packages/node-operations / third-party/tilt | 各 1 | 所属源码功能 |
| previews/web / previews/tauri | 各 0 | 当前匹配均被暂缓模式排除 |

## 公共资源链与归位

| 当前链 | 目标槽位 | 责任与处置 |
| --- | --- | --- |
| vitest.config → browser-material → browser-chromium | setup + material-inputs | globalSetup 准备；官方 provider 启动；prewarm 时序约束供阶段3核对 |
| vitest.config → ui-setup → ui-test → 页面用例 | setup + fixtures/browser | 项目 server → worker connection → test context/page → cleanup |
| ui-app-setup → builtAppServer → App 用例 | setup | App 构建与 Vite preview 共享；从领域目录归到项目初始化 |
| repository-root / browser-selectors | setup | 既有 setupFiles，Node 根与原生 locator 扩展 |
| browser-component → React / 应用 owner / Tauri cleanup | fixtures/browser | 按例 owner、render、卸载；sleep(0) 等待 unlisten 仍待处理 |
| scenario-page-ipc → entry bundle → page.addInitScript → mockIPC | fixtures/tauri | 跨 realm 输入桥；官方 mock 拥有事件表；重安装与 bundle 次数待核对 |
| session-realtime-host → mockIPC/emit → 生产 sessionRealtime | fixtures/tauri | 提供 Host 快照与事件；生产订阅/派发真实执行 |
| session-realtime / human-decisions / project-projection / session-structure-work | fixtures/data | 纯输入，没有独立调度生命周期 |
| resource-host → 产品材料 → resource-owner CLI | fixtures/native | 文件 fixture 拥有材料，测试持有 ResourceContext；保留实际 Host |
| CUA / WebDriver / Swift / native producer / ACP 输入 | fixtures/native 或领域 | 逐消费者核对；保留驱动不等于保留周围轮询和重复构建 |
| release-packaging / tilt-upstream | fixtures/native（文件/进程输入） | 已用 TestContext 清理的适配；不另建资源池 |
| generate-session-history / session-history-producer / assertions | 原位保护 | 前两者属于历史迁移生产；assertions 有迁移测试消费者，本轮不移动 |

## 后续批次必须处理的具体链路

| 批次 | 链路与证据 | 统一处理方向 |
| --- | --- | --- |
| 3 | application-configuration.ts 的 copyApplicationConfiguration 无当前消费者 | 删除 helper，不搬目录继续保留 |
| 4 Node | applicationErrorReporting、desktop、executionRecovery、errorReporting 手工恢复全局环境 | 框架 global/spy 生命周期 |
| 4 Node | changeQueryRequests.summaries 手写监听 Set | 真实 EventTarget，既有生产订阅 |
| 4 Node | autoRead、markdownLatest 的 tick/固定等待 | 明确完成/释放条件；负向验证不得退化成立即检查 |
| 4 React | accept-preflight → browser.ts 的 productionSignals 两套 server → signals.ts | 删除假订阅和标题路由；保留显式暂停/故障输入 |
| 4 React | agent-connection-layers reopen root；subagent-detail / change-description-presentation / agent-connection-notice / change-deletion-progress entry | 普通挂载交 React 集成；单独判断真实整页/触摸需求 |
| 4 原生与独立 | Verdaccio ready；host-cascade-exit / preview-startup until；native-cua-official-loop / native-directory-sequence 固定等待 | 上游等待或 owner 信号；保留真实进程/GUI |
| 4 Rust | acp_process/idle_tests.rs 失败与回收等待 | 核对 idle close 的失败事实发布时序，不能盲用成功等待 |
| 4 边界核实 | bridge 子进程延时、work-round-coordinator Host 观察、provider-writer-lock 互斥窗口 | 保留真实协议与并发语义，不直接 fake timers |
| 4 独立入口核实 | preview-agent-indicator-fixture.swift 无当前代码/文档引用 | 核对无现行入口后删除，不能自动豁免 |
| 4/5 全体 | TSV 全部候选与未命中行 | 上述重点不替代整表；无关键词不等于已合格 |

Accept preflight 的 replacement 是动态 basename，引用表不能自动连接全部分支。经源码补读，其 browser.ts 在 desktop.ts、signals.ts、events.ts、errors.ts 间选择，entry.tsx 是页面入口，index.html 指向该入口；两个服务器由 prepare/dispose 管理，但仍存在可替换业务订阅。此链完整进入阶段 4。

迁移命名风险：quality-ui 当前依赖 preview/browser 目录 glob。按领域移动时须同步原生配置及暂缓排除，防止 Node 项目误收页面测试。不能用本 TSV 生成运行白名单。同名 .browser 与页面用例须按真实行为判断，不能仅凭同名删除。

## 上轮未验证现场

以下文件在阶段 1 前已修改；本次只登记，不宣布验证通过，不纳入文档 commit。后续触及同一文件须分离路径调整与原行为差量，保留验证责任。

- apps/desktop/host/src/agent_runtime/acp_history/idle_tests.rs
- apps/desktop/src/lib/clipboard.vitest.test.ts
- apps/desktop/src/lib/lifecycleResult.vitest.test.ts
- openspec/changes/unify-native-test-suites/framework-assembly-audit.md
- quality/cases/preview/appearance.vitest.test.ts
- quality/cases/preview/approve-and-run.app.vitest.test.ts
- quality/cases/preview/blocker-presentation.vitest.test.ts
- quality/cases/preview/change-workspace.app.vitest.test.ts
- quality/cases/preview/entity-read-projection.app.vitest.test.ts
- quality/cases/preview/fixtures/agent-history-refresh/entry.tsx
- quality/cases/preview/fixtures/approve-and-run/host.ts
- quality/cases/preview/fixtures/blocker-presentation/entry.tsx
- quality/cases/preview/fixtures/chat-refresh-stability/entry.tsx
- quality/cases/preview/fixtures/definition-reference-links/entry.tsx
- quality/cases/preview/fixtures/horizontalStatusLists.tsx
- quality/cases/preview/fixtures/lifecycle-opening/entry.tsx
- quality/cases/preview/fixtures/session-message-queue/entry.tsx
- quality/cases/preview/fixtures/subagent-interaction/entry.tsx
- quality/cases/preview/fixtures/workspace-settings/entry.tsx
- quality/cases/preview/lifecycle-opening.vitest.test.ts
- quality/cases/preview/project-git-refs.app.vitest.test.ts
- quality/cases/preview/session-draft-binding.app.vitest.test.ts
- quality/cases/preview/session-message-queue.browser.vitest.test.tsx
- quality/cases/preview/workspace-settings.app.vitest.test.ts
- quality/cases/runtime/packaged-browser.vitest.test.ts

## 检查与限制

TSV 路径存在性、唯一性、入口 source 覆盖和列结构作低成本文档核对，不作为产品测试或新增元测试。引用是线索；动态路径、Rust cfg/宏及实际展开身份不能由词法扫描证明。保护清单包含明确迁移路径与共享依赖；阶段 4 遇到混合职责仍须避开迁移部分，不按文件名扩大豁免。

已有 71 条失败继续引用 [原审计](framework-assembly-audit.md) 的逐条记录，本阶段不重复调查或复跑。运行证明、混合用例实际过滤和可接管装配清零属于阶段 4—6；此清单为已枚举内容提供归位和施工责任。

独立 CR 初审发现三组阻塞：feature/裸相对路径边遗漏，Python/大小写支持/二进制材料遗漏，以及过度保护 UI 测试造成移动冲突。已按共同枚举规则补齐，已获独立复核通过；未只补审查者举出的文件。

storage-preparation 是 App 打开/准备状态的 UI 测试：消费受控准备快照和通知，验证业务入口、错误与切换，不执行版本转换。已撤回仅凭名称作的迁移保护，其测试与三个专用页面文件作为完整 UI 链归位。真实数据转换、历史来源、版本和迁移断言仍保护。Python 的 test_convert_guides.py 与两个 conversion 工具属于该保护范围；测试仍引用旧 scripts/convert-guides.py 的现状单列保留，不在本轮修复或执行。共享 assertions.ts 有真实迁移消费者，继续原位保护。

阶段 2 独立 CR 通过：路径存在、文件唯一、入口 source 全部归位，原阻塞均关闭。只读检查，未运行测试。
