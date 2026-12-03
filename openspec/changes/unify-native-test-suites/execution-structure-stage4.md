# 阶段 4：功能链迁移记录

内部施工记录。以下“通过”均指独立只读静态 CR；没有运行编译、测试、构建、fast/full、迁移专项或隔离验证。运行发现、执行结果与最终验收仍待验证。

## 归位与公共生命周期

| 批次 | 实际改动与边界 | 独立静态 CR |
| --- | --- | --- |
| 功能目录 | 237 个测试及页面支持文件按业务领域整链归位，348 个目标/消费者更新；页面驱动命名为 .page.vitest.test.ts，App 与 Browser Mode 命名不变 | 通过；动态替换组件目录遗漏已修正并关闭 |
| 项目共享材料 | App 构建、CSS 读取、Preview server、临时目录由 globalSetup 持有；删除 built-app Promise 缓存和 worker 分支 | 通过 |
| 原生共享材料 | Preview startup、native channel、service bundle 按文件准备材料，按例隔离数据；目录选择 Swift 按需文件 fixture | 通过，未实际编译 |
| 无消费者材料 | 删除 preview-agent-indicator-fixture.swift；正式 Indicator 模型仍消费自己的 Swift package | 通过 |
| Node 环境 | desktop、executionRecovery、errorReporting 交给 vi.stubGlobal/spy 生命周期；changeQueryRequests 监听替身改为 EventTarget | 通过 |
| Accept preflight | 删除 signals/events 替换、测试标题路由和两套 server；统一构建与显式输入，接真实 subscriptions → lib/events → 官方 Tauri mock | 通过；保留原负向窗口及同轮并发事件 |
| Application error reporting | 删除手写事件 Map 和 lib/events 替换；真实生产订阅与官方 mock，实际 listen 包装只注入安装延迟 | crypto 与重复 readiness 派发问题均关闭 |

完整移动映射见 [文件迁移表](execution-structure-stage4-moves.tsv)。阶段 2 TSV 是原始扫描快照，不是当前执行白名单。

## React、订阅与输入

| 批次 | 实际改动与边界 | 独立静态 CR |
| --- | --- | --- |
| 普通组件挂载 | Subagent Detail、Change Description、Agent Connection Notice、Change Deletion 使用框架 render/cleanup；独立触摸、拖拽及整页 realm 保留页面入口 createRoot | 通过；中途卸载重开与 act 环境问题关闭 |
| 公共清理 | 框架 cleanup 已等待 act，删除额外 sleep(0)；MarkdownTable、CandidateAdmission 删除重复 root/容器所有权 | 通过 |
| 批量清理 | 74 文件删除 62 个只用于清理门卫的 root 登记和 77 处框架容器重复 remove；后来另删两处 container!.remove 及 ProjectEntryChatContent 追加帧 | 通过；外层 viewport、样式和纯 DOM 输入保留 |
| Hook 结算 | useAgentInteractions、useAgentSessionRuntime、ProjectEntry actions、SessionMessageQueue、ChangeQueryPage、HistoryReading、DefinitionSave、StoragePreparation UI 等直接使用 renderHook.act/rerender | 通过；重复结算、错误变量与挂载前展开 getter 问题均关闭 |
| 邻近 fixture | useAgentHistory 与 ProjectEntrySessionActions 共享装配及全部直接消费者同步迁移；act 作为延迟调用的方法，清理归 owner | 通过 |
| 实时输入 | 删除 fixture-realtime，16 个消费者直接使用共享 sessionRealtimeSnapshot；保留明确 epoch 输入 | 通过；definition-plan-accessibility 的 epoch 已修正 |
| Ready Rework | 删除 desktop/subscriptions 替换，仅保留 Host 读写输入与真实上游 | 通过；未实际消费订阅的场景不冒称验证订阅 |
| Runtime Recovery | 官方 mock 在挂载阶段安装一次，修复使用框架 rerender，删除无消费的 40ms 中间态输入 | 通过 |
| 迟到结果与交互 | NativePreviewPermissions、definitionEditors、agentInputReachability、Mermaid 迟到结果用官方 act/userEvent；progress-reading 使用 userEvent | 通过；原迟到失败断言保留 |
| runtimeReads | 手写 Hook 捕获改 renderHook；按钮用 userEvent；完成 Promise 用官方 act；删除业务 RAF | 通过；漏掉 WorkspaceProvider 的问题已修正并复核关闭 |
| Worker | 以现有 run 实际进入时发出的 Promise 等待第一项开始，保留真实 Worker；不用轮询让第一项意外提前结束 | 通过 |
| 披露导航 | definitionRevisionNavigation 按实际 group/item/raw 三层操作，删除固定四轮尝试点击 | 通过 |
| 私有实现专测 | 删除 PreviewActivity transformCallback 索引调用；删除按 callback.name 截断帧的 250ms 专测 | 通过；首屏补读、滚动、hasMore 与旧结果失效的原行为验证保留 |

直接使用 React.act 属于框架接管，不为消灭该调用再造 wrapper、虚拟 Hook 或无意义 rerender。App.return、ExecutionFeedback、AssistantMarkdown、SessionViews 和 principles-list-refresh 的官方 act 继续保留。真实布局、滚动、ResizeObserver 的帧观察也不当作业务 Promise 结算删除。

删除私有慢帧专测后，不再单独证明该特定注入方式；Runtime Recovery 原场景没有验证 checking 中间态，未补等量断言。

## 请求与状态的就绪边界

本组不新增功能断言；将固定轮数微任务或一轮事件循环用于正向就绪的地方，改为已有完成 Promise、实际请求进入、公开 snapshot handler 或已发布状态。等待“请求开始”只用于释放受控请求；后续行为依赖快照应用时等待实际回调/状态。

| 范围 | 处置与保留 |
| --- | --- |
| sessionState、serviceConfiguration、projectReads | 删除 10/12 轮微任务；等待既有请求 Promise 或真实请求次数；显式 queueMicrotask 竞态输入及负向窗口保留 |
| clipboard、changeQueryRequests cache/membership、bundleConfiguration、useApplicationAgents、PreviewBundlesPanel、sessionNavigationRead/Page、projectDiscussionRailOrder、project-git-collection | 按实际调用、resolver 或已有 emit 完成等待，删追加微任务 |
| read-settlement | 清理交 onTestFinished；正向等待实际请求；失败后不再读取保留 Node 官方 setImmediate |
| application agents、Tilt、projectRegistry、board-time-query | 等待现有 Host 调用与 pending 输入；重复操作/注销后不再读取保留事件循环窗口 |
| projectionRead、changeQueryRequests、entity-read-projection | 等待真实请求或 onListening 握手；不活跃条件直接等待既有 Promise，避免初始零值假通过；负向窗口保留 |
| changeQueryRequests metadata/resources/summaries | 直接等待 reconcile/refresh Promise、真实通知或状态；保留早事件、晚结果、关闭/失败不重试；不为等待额外触发读取 |
| previewActivity | 等待真实 listen/query/report、活动发布与 scope 释放；旧请求不得覆盖新事件的窗口保留 |
| sessionQueue | 用 vi.fn 观察已有 IPC responder 进入后再 resolve/reject；官方 Host fixture、sessionRealtime 与 emit 保留 |
| sessionRealtime | 观察现有公开 snapshot/error handler；同序列回读按真实回调次数结算；队列重入等待新 entry 的 loading 完成 |
| applicationErrorReporting | 顺序等真实 diagnostics/read 调用，重新安装必须收到不同于旧值的新 resolver；不自重试、不读非目标项目、停止后不再读的窗口保留 |

上述各批独立静态 CR 均已通过。尤其确认资源刷新通知确实存在、metadata 通知在 reconcile 完成前同步登记、snapshot 同序列也有回调，未用初始已满足条件代替迟到结果观察。删除 board-query 的无人赋值 queryDelay=0 与其 setTimeout 分支。

## 原生与独立执行边界

| 范围 | 实际改动 | 静态 CR / 限制 |
| --- | --- | --- |
| 原生测试侧等待 | Verdaccio、Host cascade、Preview startup、CUA window/receipt、目录 ready 用 vi.waitUntil；ACP idle close 使用已有 Condvar/owner | 通过；原失败终态与真实资源保留 |
| 独立原生/Agent 脚本 | 用已采用的 Playwright expect.poll 替换期限循环，保留谓词、间隔、错误、终态早停与可选观察结果 | 通过；queue 可空结果赋值与四处超时 JSON 回执问题已关闭 |
| 子进程与 socket | 连接、spawn/exit、逐行协议用 events.once/readline | 通过 |
| 端口与 HTTP server | 9 个独立脚本、13 个测试/夹具接 Node once(listening)、asyncDispose、stream consumers；ACP 关闭顺序仍显式销毁连接后等关闭 | 通过；tauri-preview-provider 漏 async 已关闭 |
| AppKit 目录面板 | 用 didFinishLaunching、didBecomeKey 替换启动、面板出现及前台恢复固定等待；一次性 observer 随对应阶段移除 | 通过；只核对本地 SDK，未编译/运行 Swift |
| 原生 Agent 阅读展示 | 轮询当前消息 eventId 对应 DOM 与时间值，避免上一轮 DOM 假通过；超时保留既有缺口记录 | 通过；未实际运行 Agent |

vi.waitUntil/expect.poll 现在按墙钟截止，原循环有时允许在途调用超过截止或累计调用耗时；该时序差异如实保留，待获批运行验证。

明确保留的真实边界：

- 系统 Go To Folder 与目录切换的两处 500ms 等待：当前没有经实际 AX 快照确认的就绪字段或已验证 delegate 接线；不编造原生事件。它们仍是待实际原生验证的边界限制。
- fake-cua-sdk 原固定 100ms 等待在阶段 5 复扫后已替换为真实进程身份观察；不再作为保留例外。
- safe-steering 的真实 ACP RPC 配对：已有生产 Peer 不满足该独立进程 cwd 与 stderr 审计边界，仓库未采用可直接替代的 ACP client；保留薄协议适配。
- ACP 子进程 20ms 时序输入、writer-lock 的 150ms 并发窗口、native channel 的 1200ms idle、work-round 的 50ms 和三个独立队列 12 秒禁止派发窗口，以及 lifecycle-guide 的 500ms 禁止副作用观察：这些是行为输入或负向观察，不改成立即检查。
- deferred resolve/reject、queueMicrotask、reload/close 的受控延迟：用于制造既有竞态，不能通过删等待顺带删掉竞态。

Runner/material 的进程组与 Rust 内嵌脚本已逐项处理；必要的真实边界在阶段 5 文档单列，不按“原生”整体豁免。

## 最后一轮 Node 与原生生命周期批次

以下批次均已通过独立只读静态 CR，未实际运行：

| 范围 | 接管内容与保留语义 |
| --- | --- |
| 5 个 Node 环境文件 | localStorage/env/TZ/clipboard 交 vi.stubGlobal、stubEnv、spy 与对应清理；clipboard 消费者显式恢复自己持有的 spy |
| 4 个进程组等待 | material、maintenance、native-cleanup、step 使用 Node interval/AbortSignal；原 PID birth、group predicate、TERM/KILL、预算和错误传播保留 |
| maintenance Agent 流 | readline 接管分行，按字节限制输入；超限关闭 readline 并 drain stdout，避免保留无限尾段；真实退出错误归集保留 |
| packaged-browser 协议截止 | 一次请求拥有完整响应等待预算，不为每条消息重新计时；返回消息对象再读 result，保留 falsy 结果 |
| 3 个看门狗 | mpsc recv_timeout 接管，正常完成通知并 join；取消与真实子进程停止仍沿原路径 |
| 5 个 supervisor 路径 | wait_settled、finish_all、Tokio Notify 或原 AppWake 通知取代完成态猜测；原部分进度和 Shutdown 收束保留 |
| 2 个 native response 文件 | 实际 task supervisor/AppWake 保留；已有 reply/进入/更新/排空回调使用 channel |
| 4 个待答交互文件 | 消费真实 observe_state_changes 或已存在的 delivery 完成回调；先检查实际 pending 状态，不复制业务总线 |
| 3 个真实 TCP server | 既有 Tokio accept/select 与停止 oneshot；接受后切回原 blocking stream；TLS、慢 body、并发 worker 与清理顺序保留 |
| MCP request isolation | 内嵌真实 SDK 脚本用已安装 Playwright poll；实际 RPC 错误立即传播，原取消与隔离检查不变 |
| 12 个内嵌 Node 文件门 | fs.watch + 先安装后检查条件；完成/取消/退出关闭 watcher，保留真实文件、原协议响应及 socket reset/kill |
| 6 个回调/资源完成文件 | Git 回调、PID 登记、lease drop、permission update、初始化完成与 FIFO 释放后的 supervisor 收束使用既有通知 |
| 2 个 ACP 最终关闭文件 | idle close 使用原 process owner；删除 request_close 之前的重复等待 |

复扫进一步发现的 Swift runner、临时目录、固定映射及保留证据分配，统一记录在 [阶段 5 槽位复扫](execution-structure-stage5.md)，避免把追加修复散落为另一份待办。

## 选择与低成本证据

- 438 个 Vitest 文件按移动映射对照静态 glob，项目归属无变化：393 个单项目命中、45 个正式配置排除。quality-ui 为 21 文件、quality-ui-app 为 9 文件；Workspace Settings 继续排除。
- Catalog 项目选择未变；独立 Preview protocol 没有因此进入 fast/full。这不代表实际 Vitest 发现或执行已通过。
- 独立整体接线 CR 核对 6,079 条真实相对模块引用，无断链；607 处 fixture 导入与导出匹配。237 条原路径已移除，后续删除的 3 个目标没有残留消费者。
- 31 个页面/App 文件使用框架 ui-test 或 scenario-page-ipc 扩展；globalSetup/provide/inject 接线与 Node 根目录静态一致。
- 阶段 4 当时的源码解析快照覆盖 1,418 个 JS/TS 文件（最终结果见阶段 5），无相对阶段 4 基线新增语法诊断，也未发现 await 位于非 async 函数。没有创建 TypeScript Program、类型检查、转译或 emit。
- 本批删除等待留下的空白已清理。最终 diff 检查与阶段末槽位复扫继续记录，不能复用旧运行日志冒称通过。

## 当前推进边界

上述有限批次实现与静态 CR 已完成。阶段 5 已完成整表、可达支持及各槽位复扫，并将新发现按同根因组返回本阶段修复；最后批次及补追到的 probe 同类装配均已完成独立静态 CR；全范围结果和限制见阶段 5。不会把“正则没有命中”或“某批通过”当作全套清零。

阶段 3 的运行验证按用户决定暂缓。当前没有新增测试或功能断言，不修改产品实现，不处理持久迁移，不重复隔离验证。既有未验证差量与本阶段基线分开保存；尚未形成混合 commit，也未将静态 CR 记为实际运行通过。
