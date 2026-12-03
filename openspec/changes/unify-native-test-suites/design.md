# 责任边界

当前整理以用户最新边界为准：测试只证明当前功能；首发暂缓场景保留但排除 fast/full；删除元测试、具体代码样式和过期行为专用用例。数据 migration 与首版压缩由独立工作处理。quality 删除后的业务构建隔离已有证据，不重复验证。不追求全部 Scenario 覆盖率。

OpenSpec release-verification 的既有 Current 与本 Change delta 共同约束运行行为。此次修改执行强度、结果判定和暂缓范围的 delta；产品功能没有为满足旧测试改写。coverage 只记录责任与证据边界，缺口不制造用例，也不将实际通过改成失败。

## 问题与统一处理

| 原因 | 证据与处理 |
| --- | --- |
| 外层重复实现框架调度、重复和报告 | 删除 scheduler、Rust 子集结果复用、共享步骤缓存和 NDJSON reporter；Vitest repeats/bail/JSON、nextest stress/fail-fast/JUnit 直接承担 |
| 两次初始化及测试内资源准备 | Vitest create/start/close 单次生命周期；globalSetup 提供共享服务，标准 fixture 管理 worker/test 资源；不调用 standalone 后再 start |
| 手写 Hook 槽位、effect 依赖和假重挂载 | 原六个 owner 套件后，剩余 22 个套件也迁到真实 React（20 个当前、2 个暂缓）；共享 fixture 的消费者一同迁移，删除所有已识别的 React 槽位与 effect 调度 |
| 测试混合了旧协议、内部形状及重复交叉组合 | 按 owner 功能归类，保留当前交互；独有基本行为迁入邻近套件，综合装配和无消费者夹具一起删除；失去的组合记录在 verification |
| 暂缓范围遗漏 | 保留 Service/Preview 专用测试，包括 runtimeReads 服务回执证明；由已有 deferred 清单统一排除 |
| coverage 被当作通过门禁 | 保留缺口和 stale 状态供维护，Run/工作台/Allure 使用真实执行终态，不新增 scope-gap 测试 |

## 成熟框架与生命周期

Vitest 拥有 JS/TS 注册、发现、筛选、并发、重复、停止、初始化、清理和结果。沿用已有 projects；没有新建 Runner、文件白名单或框架兼容层。Playwright 在整页导航、多 context、页面时钟场景中只提供驱动和定位器断言。

外层只选择测试组、冻结材料、准备产品输入和原生能力，并顺序进入各运行时。Vitest globalSetup/provide → setupFiles → worker/test fixture → 用例 → teardown；Cargo/nextest 拥有 Rust 的编译、筛选与执行。测试数据和 React root 按场景隔离，共享外部资源在初始化阶段准备，后续只消费。不会为了跨路径去重另外设计调度器。

工程类型/构建命令与原生/live 程序保留薄 process 边界；无框架原生重复接口时才顺序重复。取消先通知框架正常退出并执行清理，再由进程边界收束残留。原始退出、框架报告、准备/清理失败均保留，不通过改断言或忽略失败制造通过。

Vitest 不能承担 Rust libtest，也不能把 Wry 的 macOS 主线程要求变为测试工作线程；继续使用已采用的 Cargo/nextest、App/WebDriver/Provider。真实 Agent 停止后恢复由用户暂停的工作另行重跑，本次没有代跑或假称通过。

## 统计与验收

按用户最新要求，原比例统计与 10% 门槛已撤回，不再计算分子、分母或以比例判断完成。当前按框架能力和实际执行入口逐项归位，所有可由框架接管的装配均须替换；确需保留的真实原生边界说明生产者、消费者、生命周期及不可替代原因。普通输入与标准 fixture 声明不因由项目编写而删除。当前施工顺序、独立 CR 与验收门禁见 [执行结构整改计划](execution-structure-plan.md)；此前各批验证仅证明其当时的范围，不代表当前全量清零。

验证限于受影响的既有功能套件、框架原生接线、Catalog 一次完整活动及官方报告出口。删除的组合、未执行的原生/live 和完整矩阵明确保留为空白。独立 CR 复核实现形状残留、框架接管程度和最后差量；不增加测试框架的元测试。

使用已安装 Vitest 5.0.4 与 nextest 0.9.146 的实现和官方文档。Context7 本会话不可用，已检查官方及本地源码：
- https://vitest.dev/guide/lifecycle.html
- https://vitest.dev/config/repeats
- https://vitest.dev/config/bail
- https://vitest.dev/guide/advanced/
- https://nexte.st/docs/features/stress-tests/
- https://nexte.st/docs/configuration/reference/

## Hook 夹具收口

状态、ref、effect、更新、卸载由 React createRoot 负责；定时推进使用 Vitest fake timers，窗口事件使用真实 DOM。模块 mock 由 Vitest 用例入口注册，共享历史夹具只提供 Host 材料、通知和挂载资源。原共享文件内注册 mock 的时序依赖已移到原生用例入口，Host 命令使用 Tauri mockIPC。

编辑器、消息队列、设置和发送控件通过实际 DOM 操作。Preview 暂缓套件使用真实父组件与 Hook，仅截取叶组件的公共输入。真实 Host 事件总线、Provider、Wry 和布局不是这些受控边界用例的证明范围。纯 display-array 测试改为独立数据输入，继续在 Node project 执行。

相关旧预期依据现有 agent-connection Current 和 surface-agent-initialization active delta 收束：Composer 目录失败进入对应 Agent 设置；同一 Session 的 Provider 绑定变化保留历史显示。没有为测试改写产品代码或增加产品行为。

## 组件 Browser Mode 收口

普通组件场景不再逐文件编译 esbuild bundle、启动 HTTP server 并导航 Playwright Page。它们由既有 quality-browser project 发现，直接使用 vitest-browser-react/pure 的 render、rerender、cleanup；公共 beforeEach 准备真实应用/Project owner，afterEach 卸载组件、恢复 Vitest spy 并释放 Tauri mock。用例只改变 Host 输入并操作真实 DOM。自定义选择器是 Vitest locators.extend 的一个选择器工厂，没有包装 Page 或重实现断言。

删除 startup-error-browser 的 BrowserCommand 场景执行器；复制、脱敏、普通错误表面沿用相邻 ErrorProjection 用例，执行身份切换使用现有 ExecutionProgressDialog 的原生 Browser 测试。消息队列按队列操作与发送接纳两个测试族组织，共用同一个 Host 数据夹具，不增加用例或调度。

完整 App 的启动 owner/退出序列按 JavaScript realm 持有状态；Vitest 5.0.4 Browser Mode 的隔离单位是文件，不能替代这些重启场景的每测试新页面。该边界保留现有 test.extend + Playwright Context。真实 reload、多窗口、原生触摸和 textarea 调整仍使用已采用的 Playwright 能力；独立 Context 有 onCleanup，没有新增自研隔离层。其余已有页面驱动也是 Vitest 注册和生命周期，并不重新定义测试执行。

Catalog 沿用已有 project/glob 发现，不为迁移文件增加单独定义或永久文件清单。Scenario 关联与实际执行结果分别记录；本轮不通过扩展用例追求覆盖率。新增的成熟 React 测试依赖同时补齐此前锁文件遗漏的 quality workspace importer；其他依赖的主版本没有为本次测试整理升级。

## 剩余装配的成熟工具替换

继续复用既有 Browser Mode、React render/cleanup 和 Playwright fixture；普通组件从文件专属 bundle/HTTP 移入 Browser Mode。共享成品应用服务器由 Vite preview 接管，不再自行维护文件路由与 MIME。真实页面重载、独立 Context、触摸/拖动与平台协议仍按实际需求使用已有成熟驱动；保留页面驱动不构成保留手写服务器的理由。仅定向验证，不计算比例，也不把静态关联数当作真实执行覆盖率。

文件级页面夹具在 Vitest `beforeAll` 使用 Vite `build` 和 `preview` 准备，`afterAll` 关闭服务并删除临时输出；用例只导航已有 URL。共享成品 App 仍在 `globalSetup` 构建一次。薄资源适配只提供配置、URL 和清理，不拥有文件路由、MIME、测试发现或调度。页面 project 通过 Vitest 原生 `fileParallelism: false` 控制静态构建和浏览器负载，Browser Mode 保留自身并发。

Board 的日期筛选、翻页、返回、空态和失败恢复拆为八个独立场景；横向列表与 Composer 去掉不改变行为的交叉重复，布局、动画、诊断、文本和图片各有短用例。普通静态材料、Host IPC 和窗口几何响应仍是输入数据，不模拟 React 的执行语义。

用户另行授权的 StorageMaintenance 修复仅复用既有 Dialog 的原生 modal、labelledBy 和关闭接口，解决从项目打开失败弹窗进入诊断时被 top-layer 遮挡的问题。刷新忙态仍不可关闭，恢复操作继续使用原 ProgressDialog，数据迁移没有改动。行为差量见 application-visual-system，本轮没有推广 Current。

## 页面准备边界与短场景

完整 App（含明确验证生产 CSS 的用例）以 `.app.vitest.test.ts` 命名，由 `quality-ui-app` 的 globalSetup 准备一次构建和 Vite preview。普通页面仍由 `quality-ui` 准备浏览器，文件级 beforeAll 只构建自己的夹具；运行普通页面不再先构建整个 App。Catalog 沿用一个 `vitest-ui` 定义，通过 Vitest 原生 `--project=quality-ui*` 选择两个互斥 project，没有逐文件路由清单。两个 project 各自拥有浏览器服务和 teardown；完整活动会启动两个 project 的浏览器服务，不为这项小开销建立跨 project 的资源缓存。Chromium 材料继续由已有 owner 准备。

Accept preflight 只有生产订阅与受控订阅两种模块组合需要分别构建；暂停和通知是每页运行输入，通过 URL 参数提供，四次构建减为两次。storage-preparation 使用已有 Vite build/preview，删除其 esbuild/HTTP 拼页和附带完整 App CSS 构建。旧 button-context-sizing 独立脚本删除，不再遍历固定像素/样式组合。

Rail 的原长链拆为展示、导航、摘要更新、作用域活动、轮次结算、新轮次与隐藏、首次绑定和标题折叠八条；共享原生 test.extend fixture 只拥有合成 Host 输入、真实 React 挂载及清理，只有历史场景挂载 WorkRoundProgress。fixture 与行为断言按职责分文件，均使用已存在的测试排除规则，不进入业务编译。tool-details 同样使用 vitest-browser-react；Appearance 的存储读取恢复、剪贴板重试、系统偏好覆盖分别独立运行。没有为了减少行数压缩排版，也没有新增 runner 或统计工具。

采用 [Vitest projects](https://vitest.dev/guide/projects) 与 [vitest-browser-react](https://vitest.dev/api/browser/react) 的原生接口。React 测试依赖沿用 quality 的 2.3.0，在源码所属 desktop workspace 显式声明为 devDependency；没有升级其他依赖。
