# 验证记录

2026-11-16，Vitest 5.0.4、cargo-nextest 0.9.146。本记录区分源码审阅、框架发现、实际执行和未验证范围；不代表 Human Accept、Current 推广或发布。

## 本次边界与结论

按用户最新要求检查全部测试入口、测试对象、命名、依赖与断言：测试证明当前功能，保留首发暂缓场景但排除 fast/full；删除元测试、具体代码形状断言和失效的专用旧格式用例。不追求覆盖全部 OpenSpec Scenario。数据 migration 及首版版本压缩由另一工作处理，本次没有修改迁移实现或迁移测试，也没有重做已获认可的 quality 缺席构建验证。

首次扫描涵盖 1,232 个测试源文件；按被测对象与导入边界归类，语义复核夹具/runner/source/legacy 等名称命中、源码读取及 DOM/CSS 形状断言。Rust 风险名称命中 503 处，区分真实产品目录、Provider/存储功能和测试装配。构建工具、发布产物、命令输入及错误传播的功能测试不是元测试；纯夹具自证、源文件字节/调用形式、旧展示假设不再保留。未用额外元测试来证明本次整理。

- 删除自研资源队列、Rust 子集结果复用、跨步骤缓存与 NDJSON reporter。Vitest 原生 repeats/bail、JSON reporter，nextest 原生 stress/fail-fast、JUnit 承担执行语义；没有新增替代 runner。
- 六个 Hook 套件迁移后，继续将剩余 22 个套件迁到既有 Browser Mode（20 个当前、2 个暂缓），本次 272 条功能用例通过。所有已识别的手写 React state/ref/effect 执行器已删除；共享 fixture 的消费者一起迁移。另有 2 条纯数据测试解除 Hook 夹具依赖，保留 Node。
- 旧 definition-history-recovery、agent-history、steering-position、chat-turn-presentation、user-input、query-refresh-stability 综合装配删除；其少量独有的 Markdown、编辑、Question 和选择器行为迁入当前组件 owner。
- change-history 收为 12 个当前交互，change-workspace 保留 3 个当前场景及 4 个暂缓场景。其余 UI 仅修正当前协议/可访问入口，删除重复交叉组合、tagName/class、固定尺寸及旧格式分支。
- 持久读取套件的施工轮次文件名/标记改为功能名。Service/Preview 暂缓清单补上 runtimeReads 的 31 个服务状态/执行回执用例；保留源码，fast/full 均排除。混合页面中的暂缓场景继续使用框架 skip。
- coverage 缺口和过时关联只提供信息，不改变已选用例的执行成败；工作台及 Allure 同步此语义，不再凭 coverage 缺口制造失败用例。

## 当前规模与组织

统计当前受版本控制或本次新增的代码文件，含空行；排除依赖、生成产物、报告数据、Markdown/JSON 和 third-party。Rust 内嵌 cfg(test) 只计测试模块。此表是测试及测试基础设施代码量，不是全部断言数。

| 范围 | 物理行 | 非空行 |
| --- | ---: | ---: |
| quality 全部代码（含场景、夹具、运行/报告/工作台） | 84,213 | 81,006 |
| 源码邻近 JS/TS 测试及其测试文件夹具 | 38,212 | 36,242 |
| 源码邻近独立 Rust 测试 | 187,631 | 182,871 |
| Rust 源文件内嵌测试模块 | 4,828 | 4,692 |
| 其他邻近 fixture/support 文件 | 1,039 | 1,024 |
| 合计 | 315,923 | 305,835 |

其中 quality/cases 为 69,152 行，quality/runner 为 1,422 行，quality/fixtures 为 1,318 行。本次 Hook 收口对提交前 HEAD（1d1c15b1b）按同口径复核，基线 316,273 行，净减少 350 行；Git 变更还包含内部 Spec 文档，不直接当作测试代码量。

单元测试贴近 owner；quality/cases 保留集成、端到端和原生/live 驱动；quality/deferred 统一声明暂缓范围；Catalog 只选择运行组及材料/能力，23 个定义中 fast 选 3 个、full 选 20 个。JS/TS 使用同一 Vitest 配置的 projects；Rust 由 Cargo/nextest；原生 Wry 和真实 Agent 保留既有独立入口。

## 一次测试活动的生命周期

1. Catalog 选定范围和能力，冻结源代码/Spec/关联版本，准备所选运行时需要的输入。
2. 顺序交给各运行时。Vitest globalSetup 准备共享服务并 provide；setupFiles 设置轻量环境；worker fixture 建连接，test fixture 建隔离 context/page。Browser Mode 使用官方 Playwright provider。
3. 场景只消费已准备的资源；测试数据和 React root 在 beforeEach/afterEach 或原生 fixture 中创建/释放。并发、重复和失败停止由 Vitest/nextest 处理；不再二次调度或挪用其他测试的结果。
4. 框架完成 teardown，读取其官方结果并核对进程退出；Catalog 收束材料、日志和状态。取消先交给框架正常退出，超时才终止进程组。
5. 工作台/Allure 投影同一结果；未运行、取消、准备失败仍保留真实状态。Scenario 缺口是关联信息，不是额外测试。

保留的薄 process 入口用于类型/构建工程命令和原生 live 程序。Vitest 无法执行 Rust libtest，也无法替代 Wry 在 macOS 进程主线程的要求；使用现有 Cargo/nextest 与 App/WebDriver/Provider。没有新增生命周期框架或永久统计脚本。

## 自研夹具边界与计数限制

10% 是上限，不是保留手写 Hook 的目标。仓库测试与 fixture 扫描不再发现替换 React/Zustand 的 state/ref/effect/memo 调度器或 Hook 槽位。普通数据、Host IPC/通知 mock、叶组件接口 mock 和真实 React root 是受控功能边界，不是自研运行时。

workspace 订阅替身已替换为现有 WorkspaceStoreContext.Provider。事件夹具仍控制 Host 通知，不能将这些用例通过当作真实 Tauri 总线、Provider 或 macOS 原生生命周期验证。真实原生/live 适配边界继续使用既有 Cargo/nextest、App/WebDriver/Provider，本次没有扩张或新建它们。

迁移前 Node/Browser 发现数字已不代表当前分布，不沿用它们计算新的精确比例。此前完整 Browser 动态 list 曾因 Vitest mock RPC 关闭失败；这次遵守仅定向验证要求，没有重跑全量发现。以下 274 是实际执行的不同用例数量，不是全库覆盖率。

## 实际执行证据

证据位于本地 `.test-results/current-suite-review/`；未纳入公开仓库。

| 范围 | 结果 |
| --- | --- |
| 首次受影响页面/组件选择 | 26 文件、349 项：209 通过、128 失败、12 跳过；原始失败保留，随后按旧契约/重复证明/当前夹具分类收束 |
| 最终当前 UI 选择 | 9 文件、99 通过、11 首发暂缓跳过；其中 2 项为迁入的 Question |
| 最后 history/feedback 夹具精简 | 17 通过（与上项重叠，不重复累计） |
| 第一组真实 Hook | useAgentInteractions 11 + useChangeProjection 8，共 19 通过 |
| 第二组真实 Hook | 会话 38、方案调整 7、Project actions 21、history reading 39，共 105 通过 |
| Choices 独有刷新/失败/翻页/切项目 | 4 通过，含刷新等待期间和结束后的布局/滚动保持 |
| Definition 当前行为 | 20 通过；Vitest repeats=1 原生重复，官方 JSON 按用例聚合，不伪装成独立轮次证据 |
| 相邻组件 | MarkdownTable、Rail 分页以及 AssistantThread 两个迁入行为定向通过；其他保留组件使用初次执行证据 |
| nextest 原生重复 | 既有 visible_body_is_provider_owned 执行 2 次通过；JUnit 仅有 2 个实际行，attempt 1/2；无过滤项伪用例 |
| Host 测试编译、Core/Host 发现 | 通过；只表示编译/发现，不表示完整执行 |
| 最终类型接线 | `node quality/typecheck.ts` 通过 |
| Catalog 完整活动 | `node quality/run-test-plan.ts typecheck --no-report` 通过，Run `2026-11-16T09-50-26-475Z-4605e81f`；冻结、执行、清理、终态完整 |
| 实际 Allure 导出 | 上述 Run 导出 1 个 passed 命令步骤、limitations 为空；没有因 coverage 关联生成额外 broken 用例 |
| OpenSpec/关联 | strict validate 与现有 coverage 入口通过；关联检查不证明全 Scenario 覆盖 |

没有运行完整 Core、Host、全部 UI 或真实 Provider 矩阵，也没有为验证 runner 添加 runner 自测。真实 Agent 停止后恢复继续由用户暂停的原工作重跑。质量目录缺席时业务构建/Host 编译、发布夹具存在性门禁移除、原生会话续写入口迁移等已有证据沿用上一已提交批次，本次没有重复执行。

## 删除后不再提供的证明

- 旧格式/旧 API 专用拒绝、夹具自证、源码/DOM/CSS 形状及重复的跨页面组合。
- 综合 Definition 页面中的材料失败同时保留 Plan 滚动、Provider pending 与多控件操作组合。
- 旧 agent-history 浏览器配置重启、准备状态与交互的复杂组合；不冒充真实 App 重启证据。
- 旧 user-input 的多问题保存失败整页重试、类型转换/URL 打开及附件节点保持组合；当前基本回答、取消和 owner 场景保留。
- Rail 自身后台刷新时的布局/滚动/选择及失败恢复 UI 组合。Board 有相邻 owner 场景，Choices 的四项独有行为迁移；没有为补齐 Rail 缺口再建夹具。

独立 CR 已复核 runner、官方报告、原生边界和最后组件迁移；已修正 admission 状态优先级、Allure coverage/历史身份投影、私有监听 key 断言及 Choices 等待期间布局断言。最终五文件差量未发现新增 P1/P2。历史读取仍模拟可见区域与滚动锚点边界，不能宣称验证了真实布局。Current 尚未推广，未替用户作 Accept。

## 剩余 Hook 的定向验收

沿用 quality/vitest.config.ts 及现有项目，CLI run 显式选择本次文件；没有新增永久入口或依赖。暂缓两套通过本地临时配置复用同一 Browser project、globalSetup、provider，只解除这两个文件的排除并限于其 include；该配置不提交，fast/full 排除仍生效。证据位于本地 .test-results/hook-*.json 和对应日志，不纳入公开仓库。

| 本次实际命令范围 | 结果与材料 |
| --- | --- |
| 20 个受影响当前 Browser 套件 | 231 通过；hook-native-final.json，退出 0，15.48 秒 |
| 2 个暂缓 Browser 套件 | 41 通过；hook-deferred.json，退出 0 |
| persistentDisplayArray Node 套件 | 2 通过；hook-pure.json，退出 0 |
| CR 后诊断消费者单条 | 1 通过、17 未选；hook-error-consumer.log，不重复累计 |
| Workspace Provider 最后收口 | sendAdmission 7、runtimeReads 31 再次通过；hook-provider.log / hook-runtime-provider.log，不重复累计 |
| TypeScript 接线 | node quality/typecheck.ts 通过 |
| OpenSpec / 关联 | strict validate 与既有 coverage 命令通过；不代表全 Scenario 运行 |

失败收束在测试装配内：Browser 模块 mock 的缺失导出与注册顺序、真实 DOM 交互、卸载后重新挂载、共享读取 owner 的缓存定时清理。旧模拟器允许卸载后继续调用 Hook，真实 React 用新 root 表达重新进入；Project 关闭遵循 owner 已有“先关闭读取表面”的契约。没有修改产品实现或扩大到其他功能测试。

语义调整有三项：输入区目录失败遵循 active delta，导航对应 Agent 设置；Steering 中 Provider 变化清空历史的旧断言删除，同一事实由 idle 的“保留显示并隔离旧响应”证明；两条完全相同的 Node missing 输入合为“Node 未配置”。Settings 的 Provider 配置和 API key 编辑分别断言真实路由与内联编辑器，不再断言内部 setState 调用。已有消息失败布局/键盘测试原样保留，不重复运行。

独立 CR 最终未发现剩余 P1/P2。其发现的队列错误详情断言过弱已改为实际拒绝文案，并单条复跑；重复 workspace Hook 替身已删除并复跑。此次不重复完整 UI/Rust/真实 Agent 矩阵、不重做 quality 缺席构建、不处理 migration。

## 组件套件与八项原则的最终复核

本次复核只修改测试、测试依赖/接线和关联文档；未修改产品实现、数据 migration 或重新运行 quality 缺席构建。原生 Host、Rust 全集、真实 Agent 与 full/fast 均未执行。

| 定向验证 | 最终结果 |
| --- | --- |
| 本次 Browser Mode 组件与诊断文件 | 52 文件，264 通过、4 原有暂缓；正常 project 超时，37.49 秒。官方 JSON：`.test-results/test-organization/components.json` |
| 六个受影响 Node 文件 | 44 通过；appearance、build-cache、change-detail-presentation、change-identity-colors、mcp-tool-annotations、DefinitionRevisionContent |
| 邻近生命周期 owner | Node 3 + Browser 2，共 5 通过；`.test-results/test-organization/lifecycle.json` |
| 保留页面驱动的定向布局 | domain-content-appearance 1 条、execution-workspace 2 条通过；其余 44 条未选，并非执行通过或本轮新增 skip；`.test-results/test-organization/page-layout.json` |
| 接线与关联 | `node quality/typecheck.ts`、本 Change strict OpenSpec validate、既有 coverage 命令及 Catalog validateDefinitions 通过 |

不重复累计调试复跑，共 316 条实际不同用例通过。Node 前一次报告保留了旧 Draft 静态断言失败；其把隐藏的忙态占位文案当成可见正文。该重复用例随后删除，原有 Browser 交互改用真实无障碍名称，两个 owner 文件定向通过。未通过篡改产品或跳过仍有效场景取得成功。其他调试失败来自缺少当前 Host 输入、旧刷新/恢复假设、虚拟列表固定 DOM 序号、未完成异步呈现以及组件迁移时遗漏的原视口。

### 八项复核结论

1. 公开范围：删除旧 Guide、旧证据入口、旧 Done View Props 等专用装配；Service/Preview 专属用例仍受 deferred 清单约束。内部 OpenSpec 验证历史保留，不作为公开测试输入。
2. 单层功能：删除空 errors 数组自断言和直接调用组件返回对象的 props；用例面向产品组件、Hook、Host 协议和真实页面。
3. 场景断言：去掉 flex/inline-flex、固定 padding、固定滚动 maxHeight 和内部数组索引等实现断言；保留与 Current 可见行为相关的几何、顺序、唯一性及可操作性。
4. 当前意义：清除命令缓存抹掉实际恢复失败、在新 route 上伪造旧回执、旧轮询、旧 proposal 装配等假设。邻近 history idle、projectReads、消息队列和 TurnTime owner 提供直接证明，不为重复组合另建模拟流程。独有补页期间最新阅读锚点保留一例并实际通过。
5. 成熟框架：Vitest 注册、筛选、初始化、断言、运行与报告保持统一；普通组件使用 vitest-browser-react，删除逐文件 esbuild/HTTP 与 startupErrors 自研 BrowserCommand。未发现手写 Hook 执行器残留。整页重启/多 Context/原生手势仍使用已有 Playwright；Rust 与 Wry 使用其成熟原生工具。未用静态 test 数量伪造精确“自研比例”，也未把 10% 当保留机制的目标。
6. 生命周期与开销：公共 setup 初始化真实 owner；React cleanup 卸载；Vitest 恢复 spy；Tauri mock 在卸载后释放。外部产品材料仍由既有 globalSetup 准备。队列 18 条按编辑恢复 8 条、发送接纳 10 条拆分，无重复或遗漏。没有新建调度器、结果复用协议或永久定向文件名单。
7. migration：本次不处理，仍由用户的独立工作负责。
8. 依赖方向：仅测试文件可导入 quality 夹具；本次未增加任何业务源码到 quality 的引用。沿用已有隔离构建证据，不重复删除 quality 的测试。

独立 CR 已按八项复核并推动清理：旧恢复测试、重复队列/详情/计时组合、Done 旧 Props、空断言，以及三个实际迁移 Scenario 的 Catalog 关联。Catalog 仅向既有 vitest-browser 补“运行中默认 Steering”“能力不可用时回退队列”“历史查询本身发生新失败”，没有增加定义或逐文件入口；被替代的未引用分片从源码交付中移除，Git 保留历史。

最终结构仍为源码邻近单元/Hook 测试、quality 集成/页面测试、共享初始化与原生边界。本轮统计 quality 内 `.ts/.tsx/.mjs/.rs/.sh/.py`：572 文件、86,879 物理行、84,037 非空行；包括 runner、fixtures、reports 等测试工程代码，不含 JSON/文档、依赖或源码邻近测试及 Rust 内联测试，不能当作全仓库测试行数。新增文件已统一排版；锁文件增量还包含此前遗漏的 quality importer 与 peer 解析，不能把 diff 行数当作新增测试机制。

删除后不再保留主题/宽度的重复交叉组合、旧阶段入口和旧命令装配的专用保证。未新增覆盖率目标，未将本次定向通过冒称所有保留用例或所有 Scenario 全量通过。

## 普通组件与静态服务的本轮收口

本节记录相对 cd06b52fa 的后续差量，不沿用前文旧批次的通过数字。继续替换成熟工具可以接管的装配；没有新增依赖、runner、统计机制或覆盖率门槛。

五个普通组件套件（chat-capability-views、composer-submission、agent-turn-status、horizontal-status-lists、accept-results）改用既有 Browser Mode 和 vitest-browser-react；原逐文件打包/导航入口删除。共享成品 App 的静态 HTTP 路由和 MIME 表交给 Vite preview；21 个页面套件采用同一 Vite 配置/准备资源入口，文件级 beforeAll 构建并启动、afterAll 关闭并清理。每条用例仍由 Vitest fixture 创建独立 Playwright Context/page。没有将构建放进测试正文，也没有再造资源队列、缓存或报告格式。

### 定向执行结果

证据保留在本地 `.test-results/mature-fixtures/`，不纳入公开源码。每个文件取最后一次完整通过的报告；调试复跑不重复计数，早期报告中的失败仍原样保留。

| 最终选定文件 | 通过 / 暂缓 | 官方 JSON 证据 |
| --- | --- | --- |
| accept-results、agent-turn-status | 12 / 0 | sdable-native-final.json |
| Composer | 23 / 0 | sdable-composer-final.json |
| capability cards | 3 / 0 | sdable-capability-final.json |
| horizontal status lists | 14 / 0 | sdable-horizontal-final.json |
| Board、accept-preflight、agent-connection-layers、appearance、execution-workspace、project-session-rail、session-feedback、change-description、subagent-detail | 148 / 7 | sdable-static-pages.json 中这九个已通过文件 |
| blocker、agent-initialization、domain-content-appearance、chat-surface | 37 / 0 | sdable-static-repaired.json 中这四个已通过文件 |
| internal-activity-history、app-exit、agent-intents | 32 / 1 | sdable-static-boundaries.json 中这三个已通过文件 |
| application-error-boundaries | 11 / 4 | sdable-exit-final.json 中此已通过文件 |
| lifecycle-opening | 7 / 0 | sdable-page-last.json 中此已通过文件 |
| project-opening、approve-and-run | 37 / 0 | sdable-pages-final.json |
| session-speed | 4 / 0 | sdable-static-first.json 中此已通过文件 |

合计 26 文件、328 个不同用例通过、12 条暂缓。此前 11 条暂缓保持，本轮另将一个 Preview 执行回执场景归入同文件已有首发暂缓族；没有把该项记为通过。执行均使用 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project <quality-browser 或 quality-ui> <明确文件> --reporter=json --outputFile=<本地结果>`，沿用正常 project 超时、retry=0、repeats=0。没有运行 full/fast、完整 Rust/Host、真实 Provider 或 Agent，也没有重复 quality 缺席构建。

接线验证：`node quality/typecheck.ts`、本 Change `openspec validate --strict`、`node quality/run-test-plan.ts coverage`、Catalog `validateDefinitions`。前两者验证类型和 Spec，后两者验证关联和定义，均不能替代用例实际执行或宣称全 Scenario 覆盖。

### 失败收束与删除边界

- 原 Vite 开发服务器尝试在并发场景中受动态模块加载影响；最终改为 beforeAll 静态构建和 preview，不保留 warmup、优化器缓存或定制轮询。页面 project 使用 Vitest 原生串行文件设置，未延长断言超时。
- 完整 App 夹具补齐当前窗口几何、Definition material 和 realtime 输入；序列化初始化脚本通过 Playwright 参数传入快照，避免访问 Node 导入。漏通知恢复用现有 focus 对账触发，不再假设已删除的轮询。
- 旧内部活动列表中的 Provider 专属分组、Plan/旧对象格式和特定真实证据文件名装配删除；统一工具/消息展示由邻近 AssistantTool、ModernToolActivity、AssistantThread、interactionTimeline、AgentInteraction 和 session runtime 用例拥有。此轮不再证明旧聚合页面的跨状态长组合。
- blocker 的旧弹窗搬迁、未锚定 Turn 回退卡、Runtime 精确旧 revision，以及初始化夹具中旧 discussion-tab/伪造 running 尾段删除；当前 Question、授权、TitleRevision 与恢复动作保留。连接可用性跟随当前配置/能力事实，不把未连接误作不可选。
- Board 的一个综合场景和相对时间附属执行脚本收为八个短用例。横向列表去掉主题 × 语言 × 宽度 × 字号的重复组合；Composer 保留三种实际 IME 事件路径，删除仅文本字符不同的重复。卡片去掉固定阴影、边框、padding 相等和品牌节点偏移等实现断言。
- StorageMaintenance 是本轮唯一产品修改：用户明确授权后，先建立 application-visual-system delta，再接入既有 Dialog 原生模态/关闭接口。现有项目打开失败→诊断→返回原上下文场景通过；未修改数据转换或恢复命令。

### 八项复核范围

1. 公开性：新增测试只用合成输入与当前功能命名，不含旧证据切片或个人绝对路径；内部验证记录不作公开测试输入。
2. 单层功能：本轮用例只面向实际组件、页面和 Host 消费边界，没有测试夹具自证或测试用例的测试。
3. 场景断言：删除具体 CSS 常量与旧结构断言；保留 Spec 要求的可读内容、可操作性、换行/连线及失败诊断。
4. 当前意义：按当前 owner 和 Current/delta 删除失效预期，不为防止旧实现回归扩建装配；不追求全 Scenario 覆盖。
5. 成熟工具：普通组件由 React/Vitest 接管，静态资源由 Vite build/preview；现有 Host/Provider 协议替身仅供受控输入。10% 仍只是上限，本轮未制造新的比例或以达到比例为停止理由。
6. 生命周期和成本：globalSetup 一次准备共享 App/browser；beforeAll 准备文件专属页面；test fixture 隔离页面；React cleanup 和 afterAll 释放资源。减少重复交叉组合，单用例聚焦一项功能；没有自研调度或结果复用。
7. migration：storage-preparation 和数据迁移测试未改，由用户独立工作处理。
8. 依赖方向：本轮业务修改不引用 quality；仅测试消费 quality 夹具，沿用先前隔离构建证据。

剩余边界如实保留：暂缓的 Service/Preview 与独立 workspace-preparation 视觉脚本仍有旧 esbuild/页面装配；本轮不把它们冒称已全部替换。原生 Host/WebDriver/Provider 和受测网络协议服务不等价于普通静态服务器，继续使用既有原生/Playwright/Node 工具。未验证真实 OS、Agent 停止恢复和被删除的旧长组合；没有以浏览器替身代替这些证据。

独立 CR 复核了本轮全部差量及八项边界，促成删除无消费者的 controlledEvents、卡片重复组合与具体 CSS 值断言，并拆小 Composer；上述修正的定向验证均通过。最终复核未发现剩余 P1/P2，实际结果分组已与官方 JSON 核对。类型、strict OpenSpec、coverage 和 Catalog 校验通过；没有替用户作 Human Accept。

上一提交当时保留一项未收束验证（现已按下节收束）：早期 `sdable-static-pages.json` 误纳入 storage-preparation，结果 3 通过、6 失败，涉及重复文本定位和旧项目/进度表面等待。确认 migration 边界后已撤回该套件及其入口的试改至本轮 HEAD，未修复、未复跑；这些结果不计入本轮 328 条通过，也不能当作最终原版套件已通过或已复现失败的证据。

## 准备场景六条失败的定向收束

用户随后明确授权处理前述六条失败。本轮先以提交 db0f8d94b 的未修改套件复现：storage-preparation 共 9 条，3 通过、6 失败；最终同一套件 9 条全部通过、0 失败、0 跳过，没有删除场景。证据在本地 `.test-results/storage-preparation-review/`：`sdable-storage-current.json`、`sdable-storage-repaired.json`、`sdable-storage-final.json` 原样保留。

修正只在该测试文件，未改产品、数据迁移、夹具执行器或服务器。统一归因为测试输入/读取方式未跟随当前消费契约：可见进度标题与屏幕阅读文本共存，改为定位标题；应用漏通知恢复触发已有 focus 对账；重绑定先更新 Host 的新路径事实而不广播，使 UI 保留旧 ready 缓存，同时由新打开命令取得正确回执；存储步骤通过“进度详情”及节点选择阅读，按可访问名称验证完成/失败/运行状态。旧步骤在重试后撤下、剩余步骤运行、诊断清理、已提交版本和原始错误复制等断言继续通过。

首轮修正后暴露原失败点后方的旧启动探测命令假设。当前 App 在应用就绪后通过 startupRuntime 读取 `get_node_runtime_status`；`probe_openspec_runtime` 仅用于明确刷新。因此断言改为当前启动读取入口，仍验证准备前零调用、完成后一次调用、重复 ready 通知不重复启动。删除的只有无输入来源的 Legacy 文案缺席断言、重复完成状态断言，以及固定全弹窗按钮数；退出可用、业务不可提前进入等功能断言保留。

实际命令：`node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality-ui quality/cases/preview/storage-preparation.vitest.test.ts --reporter=json --outputFile=<本地结果>`。类型接线 `node quality/typecheck.ts` 通过；沿用 Current project-management 准备/通知/步骤恢复场景与 fix-project-opening-navigation、unify-operation-progress-dialog 现有差量，未新增产品语义。仅此套件定向运行，没有将本次零失败宣称为全仓库测试通过。

本轮独立 CR 按八项原则复核，无剩余可行动问题：重绑定 Host 输入符合接纳契约，步骤成功/失败/恢复证明保留，没有新增 skip 或测试机制；独立读取官方报告确认 9/0/0。strict OpenSpec 与既有 coverage 命令通过。

## 页面准备边界与短场景的定向验证

本次只改测试、测试依赖和现有 Catalog 选择，未修改产品行为或 migration。当前场景继续依据 release-verification Current/本 Change delta，以及 change-workspace-presentation 的工作轮次摘要、绑定导航与可见历史场景。

本地证据保存在 `.test-results/test-assembly-review/`，均为原生 Vitest JSON/命令输出，没有新增报告转换或统计机制。

| 定向文件 | 最终通过 | 原有暂缓 |
| --- | ---: | ---: |
| accept-preflight | 41 | 0 |
| appearance | 21 | 0 |
| storage-preparation | 9 | 0 |
| tool-details.browser | 2 | 0 |
| ProjectSessionRail.workRound.browser | 8 | 0 |
| project-window.app | 8 | 0 |
| execution-workspace.app | 27 | 7 |
| entity-read-projection.app | 1 | 0 |
| workspace-projection-lifecycle.app | 1 | 0 |
| 合计 | 118 | 7 |

执行入口均为 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts`，附 `--reporter=json --outputFile=<本地结果>`：

- 首组使用 `--project quality-ui --project apps/desktop-browser --project quality-browser`，仅选择表中前五个文件。`sdable-assembly-targeted.json` 的四个页面/组件文件 73 通过；Rail 当时缺 desktop workspace 的 React 测试依赖而导入失败，因此不能把该报告整体视为通过。
- 补齐同版本 devDependency 后，仅选择 `--project apps/desktop-browser` 和 Rail 文件；`sdable-assembly-rail.json` 为 3 通过、5 失败。根因是拆分夹具仍无条件等待仅历史场景才挂载的进度。等待随 showProgress 初始化条件收窄；fixture 职责拆分后再次执行，`sdable-assembly-rail-final.json` 为 8/0/0。
- `--project quality-ui-app` 仅选择表中四个 `.app.vitest.test.ts` 文件；`sdable-assembly-app.json` 为 37 通过、7 条既有暂缓。没有为了本次整理新增 skip 或放宽失败断言。
- `node quality/typecheck.ts`、`openspec validate unify-native-test-suites --strict`（使用仓库既有 CLI 路径）、`node quality/run-test-plan.ts coverage` 通过；Catalog `validateDefinitions` 返回空诊断。
- `vitest list --config quality/vitest.config.ts --project 'quality-ui*' --filesOnly --json` 仅发现文件，不运行测试：20 个普通页面文件、9 个 App 文件，无重复；五个更名的暂缓 App 文件仍排除。14 个更名文件与原内容逐字一致。

删除后不再证明：旧按钮脚本的主题/用途/状态/图标固定像素组合，以及 Rail SVG 字节、私有分隔子节点和 DOM 对象复用。保留摘要文字、可访问名称、用户操作和 Host 投影行为。未运行全部 UI、完整矩阵、原生 Host 或真实 Agent；未重算全仓库自研夹具比例，未把文件发现当作执行覆盖率。

### 八项复核

1. 对外适宜：合成领域输入，不新增历史切片、个人路径或真实用户材料；内部执行记录不充当测试输入。
2. 单层功能：新拆用例面向 Rail、Appearance 和工具结果；没有 fixture 自测、测试测试或框架元测试。
3. 不约束代码写法：删除具体 SVG 相等、DOM 子节点形状和旧尺寸脚本；断言围绕展示、导航、读取与恢复。
4. 当前场景：按已有功能拆分，不增加过往实现保护或覆盖率目标；首发暂缓保留并继续排除。
5. 成熟框架：Vitest projects/globalSetup/test.extend 与 React render/cleanup 管理生命周期，Vite 管理页面产物和 HTTP；Host IPC 输入不重实现 React 或测试运行器。
6. 成本：普通页面不建完整 App；preflight 四构建减二；共享服务器文件级一次准备，每例消费独立浏览器 Context。Rail 八例共享同一准备定义，每例仍重建合成对象以隔离状态，只在需要时挂历史 Hook。完整两 project 活动各有浏览器服务，不为少量启动开销新造跨 project 缓存。
7. migration：没有修改转换、版本或历史迁移测试；storage-preparation 仅替换现有页面的装配。
8. 依赖方向：新增 React 依赖仅 devDependency；Rail fixture 使用已有 `.test.tsx` 排除规则，业务没有新引用 quality；类型检查通过，按用户要求不重复 quality 删除实验。

剩余边界：暂缓 Service/Preview 和独立 workspace-preparation 视觉脚本仍有旧页面装配；原生 Host、Agent 与平台协议继续用现有工具。不将本轮定向整理称为全库零自研或全部场景已验证。

最终独立 CR 已复核全部差量、fixture 拆分、14 个文件逐字更名、原生报告和八项说明，无剩余可行动 P1/P2。报告分别保留导入失败、中间 3/5 与最终 8/0，不能用最终通过覆盖过程证据；本次不代表 Human Accept 或完整产品验收。

暂存审查去掉未触及区域的格式噪音后，类型检查再次通过；仅重跑 storage-preparation 九例，`sdable-assembly-storage-final.json` 为 9/0/0。该复跑不重复计入上表 118 条。

## 首发用例边界复核

2026-11-17。此次测试工程收口沿用 `defer-preview-first-release` 的无 Preview 首发边界，以及本 Change 的当前功能、原生工具和单层验证要求。改动仅涉及测试选择、夹具、断言和内部记录。

- Catalog 仍选择 fast 3 个定义、full 20 个定义。按其实际 Vitest project 参数和原生 `list --json` 结果，fast 发现 168 文件、866 个可运行用例，full 发现 386 文件、2,130 个可运行用例。两者都发现两条正式 App 更新测试；两条 Preview 归档和发布 Catalog 验证只由现有的暂缓协议 project 发现。混合套件中的 Service 选择、启动测试、服务日志、Preview 进度和关闭阻碍由原生选择排除。当前 App 的退出诊断、Agent 断开与恢复、存储准备、证据读取和禁用 Preview 场景保持活跃。
- 使用既有 Host/Core libtest 二进制核对测试身份与首版 Nextest 使用的 `--skip`。Core、Host 分别匹配 53、277 个排除身份。只作为发现与过滤证据。整套 Core、Host、正式 full 和真实 Provider 留待其运行环境，当前 full 仍有 9 个定义缺少前置条件。
- 删除无人消费的 R2 数据导出和 Stage 2 手工原生装配。Git 中保留历史。删除后不再提供原有跨项目并发退出现场和旧 Tilt 大小写路径的专门证明。保留 Tilt 的校验、清理与重试行为以及首发 App 的关闭场景。Preview 归档保留版本、签名和实际产物基础断言，移除内部缓存 receipt 断言。
- 草稿恢复、显式丢弃与普通会话输入重置独立运行。移除 Mermaid 类名、Detail 固定边框/阴影断言，保留图形与代码区分、窄屏可读和用户导航。历史读取改用 Chromium 的实际 DOM 查询与布局，同时使用已有通知和 IPC mock。
- 按受影响入口实跑，Node 23 通过（含单独的两条暂缓包测试）、Chromium 组件 49 通过、页面 43 通过、历史/操作/诊断补充复验 54 通过、退出页 18 通过。定向报告有重叠，不累加为全套成功数。早期页面运行中的定位失败保留在本地报告，最终定向复验通过。类型、两个相关 Change 的 strict validate 和既有 Scenario coverage 查询通过。首次正式 fast 在冻结期间检测到源文件集合变化，三项都未分发，保留 Run `2026-11-17T02-43-27-185Z-247c8e1b`。沿用已有业务隔离验证，v1 迁移专项独立处理。

按首发 fast/full 的并集盘点功能场景。Vitest 使用最终原生发现，排除工程步骤和工程专用文件，同一注册位置的语言、主题、路由等变体合并，再规范化行为标题。Rust 使用既有原生列表，排除暂缓、未由常规选择启动的 ignored 条目以及迁移专项目录，并在当前源码确认测试函数仍存在。两者再按规范化行为标题去重。由此计入 Vitest 2,056、Rust 3,008，共 5,064 个场景。该口径合并了参数化变体和同名证明；不同表述的跨层等价场景仍可能需要人工归并。Rust 统计使用现成二进制，只有当前源码能核对的身份纳入。

自研侧采用宽口径，把有自研执行支架的候选文件中的活跃场景一并计入。沿页面入口和相对 fixture 依赖找业务模块替换、手写浏览器注入、HTTP/子进程桥等，得到 Vitest 203 个去重候选。Rust 对外置 Host 集成场景和含自制模拟进程、通信或原生桥接的相邻测试复核，计入 203 个候选。选中但有独立前置条件的 live 命令再保守预留 12 项，不加入分母。当时的候选估算为 418 ÷ 5,064，约 8.25%。独立 CR 已撤回据此确认门槛的结论，校正见下方记录。这是场景身份核算，基于原生发现与源码检查。普通数据、标准 React 渲染和 Vitest fixture 声明本身无需例外。候选同文件中的标准用例仍被一并计入分子，保留这个余量便于复核。

保留的主要例外是隔离 App Shell 时对 ProjectEntry 的测试替换、受控 Agent 初始化与退出/准备页面的 Host 时序输入、整页启动脚本的 IPC 注入，以及需要原生 Host/外部 Provider 进程的协议、macOS 主线程与真实 Agent 观察。Vitest/Playwright 负责页面生命周期和断言，Cargo/nextest 负责 Rust 测试发现与执行。这些例外用于提供真实运行时所需的输入、边界或原生入口。测试结果仍来自相应框架。编译中的完整依赖、真实操作系统和 Provider 的行为分别有独立的证据范围。

本地发现、候选身份和执行回执保存在 `.test-results/first-release-suite-cleanup/`。计数记录用于本次复核，测试执行路径无需额外统计步骤。

## 独立 CR 修复

- 本地交付的两个 Preview 组件用例移到既有 `quality-preview-protocol`。fast/full 继续发现 Connector 的离线 Registry 准备与重启恢复，以及两条正式 App 更新测试。Connector 用例直接使用已有 Registry 准备入口，联合交付报告与 Tilt/Preview 的跨组件发布顺序不在该用例的证明范围。
- Host 原生列表应用实际 `--skip` 后，三条 Service 配置和 Web Bundle 解析用例退出 full，App 历史配置导入、项目半删除恢复与旧资源所有者导入三例恢复选中。后三例使用现有 Host 测试二进制逐条执行通过，迁移实现与数据格式沿用原样。
- New Session 用例直接向 Composer 写入草稿。窄屏用例复用既有可见性断言位置检查当前需求正文，保留无横向溢出的断言。诊断用例在用命令重放前处理事件通知，仍用既有断言检查一次通知与关闭后不再出现。页面改用 Tauri 事件 mock，只在 IPC 边界注入特定 listen 失败。
- 定向页面 43 通过，更新既有窄屏观测后的两例复验通过。交付定向首轮 6 通过，独立暂缓 Tilt 用例在 30 秒时限内未完成；绑定既有 writer-lock，按 Runner 的同一输入方式复跑后通过。类型检查、相关 Change strict validate 和现有 Scenario 关联检查通过。完整 fast/full 与业务隔离沿用前次记录。

原先的 8.25% 按发现身份统计，独立 CR 确认分母错误纳入 `resource_lease_probe`、`lease_child_probe`、`forced_exit_probe`，分子遗漏诊断页面自研事件桥。校正后排除三个子进程入口。诊断页面虽已把事件派发交回 Tauri，本次仍将其 13 个活跃用例保守计入候选。用相同的注册位置、规范化行为名和当前源码身份归并后得到 429 个候选、5,067 个发现身份，约 8.47%。该估算不替代语义级去重与全量夹具分类，严格低于 10% 的验收仍未确认。

发现、估算清单和定向实跑回执位于 `.test-results/first-release-review-fix/`。业务编译隔离采用已有证据。


## 首发选择与夹具复核

重新编译 Host 测试库，原生发现 2,440 条。将 Catalog 的 full Host 步骤使用的同一组 `--skip` 参数应用到原生列表，剩 2,166 条。Startup 依赖失败、Preview Web Bundle schema 失败和 Preview Capture 身份绑定均只留在未过滤列表。独立 StopAll 命令身份用例仍在 full。StopAll 与 Preview Capture 用原生二进制逐条执行，各通过 1 条。fast 的三个 Catalog 定义均无 Host 测试步骤。详情见本地 `.test-results/first-release-followup/` 下的路径选择与 Host 原生列表。

继续清理时移除了无调用方的命令源码形状检查器、过期的独立原生验收脚本、手写构建与路由的 Workspace Preparation 视觉脚本、无消费者的冻结窗口场景映射，以及仍写往旧轮次目录的 9 条截图调用。原始历史材料仍在 Git。删除了诊断页始终跳过的四条 Preview 用例及专用装配，以及 Node 项目中的三条始终跳过的 Preview 专测，并去掉一项重复的 Board 列失败恢复用例。正式诊断、Board 原位重试、工作区准备、子 Agent 与成品 App 行为仍由现有产品路径测试承担。独立脚本曾覆盖的旧 Preview 验收入口、人工视觉记录和命令源码形状检查不再作为本轮证据。

五套页面交回 Tauri 的正式事件 mock，删除共享事件总线及其 Vite 模块替换。会话恢复页原来的自制监听表只有写入与删除，也由 Tauri 接管。Agent 初始化仍替换页面级业务组件以注入独立的启动状态，继续纳入自研候选。诊断页仅在正式 IPC 代理上注入订阅失败，框架仍负责其余监听与派发；其用例按实际使用的边界分类。

隔离工作树的类型检查、两个 Change 的 OpenSpec strict 校验和 Catalog Scenario 关联检查通过。两套 Node 用例共通过 15 条。六套页面测试首轮通过 64 条，项目打开页出现 3 条点击超时；单独复跑该文件，21 条全部通过。Browser Mode 的三条会话恢复用例通过，两条依赖原生 Host 入口的用例按条件跳过。保留首轮与复跑回执。完整 fast/full 没有重跑。存储迁移与既有业务隔离证据沿用原范围。

夹具审计以“操作、会改变产品结果的先决条件、可观察结果”识别功能场景。同一场景经不同项目、参数、语言或测试层再次出现时，只有契约结果确有变化才增计。纯探针、开发接线、构建检查和无法执行的注册不填充分母。普通数据、真实 React、标准 Vitest fixture 和 Tauri 的标准 IPC 输入不进入自研分子。只要同一功能场景仍依赖手写订阅生命周期、消息路由、模拟协议对端或特定的原生桥接，该场景就保留在自研候选中。

| 核对的产品场景 | 可复核的判定 |
| --- | --- |
| 初次 Board 列读取失败，其他区域仍可用，原位重试恢复 | [项目打开](../../../quality/cases/preview/project-opening.vitest.test.ts) 保留。原 [生命周期打开](../../../quality/cases/preview/lifecycle-opening.vitest.test.ts) 中相同失败与恢复合并为一项；错误样本文字和两处入口不另增分母。 |
| 空闲提交立即进时间线，队列表面无副本 | [队列状态](../../../apps/desktop/src/features/chat/SessionMessageQueue.state.browser.vitest.test.tsx) 与 [队列投影](../../../apps/desktop/src/state/project/sessionQueue.vitest.test.ts) 合并为一个语义。后者同一用例还验证运行中不能 Steering 时留在队列；触发条件与结果不同，单独保留。 |
| 尚未建立的会话可以编辑／首条发送后通知建立身份并保留增量 | [会话建立](../../../quality/cases/preview/session-establishment.browser.vitest.test.tsx) 的两种条件有独立结果。现有 [装配](../../../quality/cases/preview/fixtures/session-establishment/entry.tsx) 手写订阅计数与派发，按两项核对。 |
| 初次读取中隐藏未定位材料／失败重试恢复可接续历史／再次失败保留已读取正文 | [会话恢复](../../../quality/cases/preview/session-recovery-presentation.browser.vitest.test.tsx) 的三个结果保留；本次删除其手写订阅表。 |
| Node 探针执行者跨线程收到同一预算 | [探针用例](../../../crates/sdable-core/src/node_runtime/probe/tests.rs) 观察私有调用的线程和参数，从候选分母排除。三个 Rust 子进程启动用例也排除。 |

新增排查范围包括 `useAgentInteractions`、`sessionQueue`、`SessionMessageQueue.state`、`InteractionContinuationStatus` 的手写实时处理层，以及 `sessionRealtime`、`useAgentSessionRuntime`、`useStoragePreparation`、`projection-notification-recovery`、`OrchestrationControls` 等套件自行持有和派发回调的路径。自研确需保留的边界包括真实原生 Host 主线程与 WebDriver、受控 Provider 的 ACP 帧顺序和退出故障注入。浏览器里的手写事件以及本地构建宿主仍属待替换候选。本地 `.test-results/first-release-followup/fixture-candidates.json` 记录新核对及重分类的 19 个套件，保留前次候选供比较。隔离 Vitest 发现记录提供项目、文件、用例和位置；它只能证明注册和选择，不能替代逐条判定。先前的 429／5,067 不作为比例证据。本轮已复核上述语义归并，全部原生分母和新增候选尚未逐条归并，严格低于 10% 仍待确认。

复审仍发现 `execution-workspace` 等混合文件注册了永久跳过的暂缓场景，及一批在测试内重复实现实时订阅与快照的装配。它们与独立的断言清理工作有重叠。此轮没有改动这些并行文件，也没有把它们计为已清理。

## 2026-11-17 断言审计

以 `c52bf753d` 为初始基线，只清理缺乏当前行为证据的断言。受版本控制的常见源码后缀中扫描到 3,235 个文件、36,935 个断言或 `expect` 调用候选行；这是词法盘点，包含测试前置条件和有实际作用的工程门禁，不是逐条语义验收数。Workspace `fast` 基线：Node 948 通过、10 失败、3 跳过，类型检查和发布框架检查通过。浏览器广跑提供 1,508 通过、75 失败、28 跳过的排查线索；工作区在执行期间存在并发改动，不能视为同一提交的全套对照。原始 Run 与 JSON 保留于本地 `.test-results/`。

- 删除只测试已退役连接层读取、旧 Accept 读租约 mock 和已暂缓原生目录字段列表的用例；现有 Agent 输入可达、独立执行准入和 Accept 恢复仍由原用例承担。保留触发必要等待、受支持故障与恢复、存储迁移和发布契约的检查。
- 取消对私有切片、浏览器矩阵序列化、任意几何偏移、重复观测和默认收起诊断的预期。Human 回答仍按顺序出现在原位置，并通过实际过程控制投影确认只有一个展开入口。Git ref 恢复通过收到新 ref 且原选择不变验证；旧诊断仍可读取。没有新增 Scenario、测试入口或 skip。
- MCP 注册表删除重复派生工具名称的调试比对；普通 Turn 与方案生成已经分别从自身发布的同一工具集合装配 TurnSurface。注册表不再以独立的排序比对确认这一事实，不改变权限、工具和运行时拒绝行为。
- 实际定向结果：Node 42 通过，页面 78 通过及 12 原有跳过，隔离组件 25 通过，后续验收/通知/诊断组件 8 通过，Git ref 1 通过，输入可达 3 通过，暂缓原生目录 5 通过（隔离临时配置，未改变 fast/full），隔离 Core 1 通过，隔离 Host MCP 注册表 5 通过。Host 首次定向准备缺少生成资源，随后共享缓存复用了并发 Steering 接口；补齐既有资源并强制从隔离源码重编后才执行上述 5 项。TypeScript、当前 44 项 OpenSpec 严格校验、现有 Change 严格校验及 Coverage 查询通过。完整 Core/Host Catalog 的两次尝试分别因运行锁和并发源码变动未分发。
- 保留真实行为失败。以生产 React 模式隔离复跑两组聊天工作量测试：6 通过、6 失败。固定更新中，100 条消息约 564 次访问，1,000 条约 7,128 次；100 和 1,000 个工具 Part 的另一个固定更新分别约 911 和 14,186 次，仍随已加载规模增长。对应 `agent-conversation-presentation` 的「优化以可重复工作计数验证」。另有项目准备漏通知后未打开 Board 在隔离定向复现；跨项目迟到用例同次通过，带观测的单例再跑也通过。根本原因尚未确认，按间歇失败保留断言。
- 未将剩余浏览器失败统一视为过期断言。部分方案/会话夹具缺少当前 Host 方案记录，在进入保存、复读或键盘操作前就中断；其余资格、恢复、隔离失败也不靠删除断言宣称通过。未执行真实 Agent 或原生 App 验收。

与并行测试整理的交集：本批在 `quality/cases/contracts/native-capabilities.vitest.test.ts` 仅删固定目录字段用例；该暂缓文件若被整体删除，可丢弃本批这一文件差量。现有事件派发仍由原用例负责，本批未替换其机制；`useSessionActionExecutions.browser.vitest.test.tsx` 只更换了测试输入事实，`project-git-refs.app.vitest.test.ts` 只调整恢复数据与验证。
