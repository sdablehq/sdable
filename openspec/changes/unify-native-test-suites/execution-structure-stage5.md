# 阶段 5：按执行槽位复扫

内部施工与静态审查记录。范围依据阶段 2 全表、阶段 3/4 移动映射、当前入口和可达支持文件；不把清单当运行白名单，不计算自研比例。

当前结论：代码整改及逐批独立静态 CR 已收口。在完整枚举、可达支持补追和差集复扫范围内，已确认可直接交给现有框架、标准库或既有 owner 接管而尚未处理的装配为 0。实际发现、类型检查、编译和运行均未执行。保留的原生边界及概率性时序列在下方，不能将它们描述为确定性同步或运行通过。

## 范围与反向对账

- 阶段 2 原始快照有 2,418 条文件记录、111 个入口、6,634 条引用候选。31 个公共模块和 237 个功能文件的迁移映射继续保留，不修改历史快照来掩盖删除。
- 当前有 438 个 Vitest 命名入口。JS/TS 复扫覆盖 quality/cases 的测试与页面、源码邻近测试及其支持文件，以及 sidecar、tooling、packages、previews、third-party；不只匹配 test 文件。
- JS/TS 独立全槽位扫描范围：cases 317、fixtures 27、setup 6、config 原 5、checks 30、runner 13、material-inputs 4、maintenance 7、catalog 7、reporters 6 文件，以及源码邻近 230 个 test/support 文件。删除 inline-worker 和 bundleScript 后，相应目录各少一个；这些是扫描时的文件范围，不是场景数。
- 原生扫描从 1,320 条 Rust/Swift 记录开始，其中 30 条为保护范围；其余 1,288 个当时存在的文件逐项裁定，两个旧 Swift 路径已删除。新 XCTest 文件和 native probe 的可达支持继续追入，不受旧表名单限制。
- 进一步对当前全部 1,786 个 Rust/Swift 路径与原表 path/target 做差集，共 468 条；按测试声明、test/probe/fixture/support/mock 归属及资源/等待行为检查，补追整个 definition_confirmation/probe 子树、acceptance cleanup/diagnostic probe、native_release/probe_support 与 revision_probe_bridge。产品 Startup Test 命令不作为测试装配修改。
- 47 个 Rust 自定义 Drop 逐项核对；除已删除的 Repository 目录清理 Drop 外，余项持有实际进程、SQL trace、注册、受控 lease 或读者资源，不是另一套目录回收器。
- 86 条迁移专项或共享保护记录均不在当前 Git diff 中。本项仅确认施工边界，不重新执行隔离验证或迁移测试。

原表经移动映射有 11 条当前路径不存在，均有明确处置：

| 原内容 | 最终去向 |
| --- | --- |
| Accept preflight events、signals | 删除假订阅，接生产订阅及官方 Tauri mock |
| builtAppServer → setup/built-app | 删除缓存分支，共享材料由 globalSetup 持有 |
| fixture-realtime | 删除专用装配，消费者直接使用共享输入构造 |
| Ready Rework desktop、subscriptions | 删除无必要的替换模块 |
| application-configuration fixture | 删除无消费者复制 helper |
| preview-agent-indicator-fixture.swift | 删除无消费者材料 |
| bundleScript | 删除只验证构建装配结果的 helper，消费 Vite 脚本结果 |
| inline-worker | 删除自写 Worker 解析、打包及 Blob 生命周期 |
| preview-agent-indicator.test.swift | 转入 SwiftPM 的 Tests/PreviewAgentIndicatorTests/IndicatorModelTests.swift，删除自写 runner |

从真实 native probe 入口补充归属的四个支持文件位于
`apps/desktop/host/src/commands/change/definition/definition_confirmation/probe/`：
`stop_history.rs`、`human_start_ready.rs`、`stop_history_independent.rs`、
`stop_history_service.rs`。它们分别服务真实命令边界下的停止历史、Human 启动、
独立 Session、Service 观察；不是新的自动测试入口，其实际调用继续由既有 probe owner 持有。
补追范围随后扩展到整个可达 probe 子树及原表外其他原生支持。证据路径、浏览器执行控制、通知和 owner 等待分别在共同边界接管，未修改场景、功能断言或运行选择。

## 逐槽位结果

| 槽位 | 完整审查边界 | 接管或保留结论 |
| --- | --- | --- |
| 发现与筛选 | package scripts、run-test-plan、Catalog、deferred、Vitest projects、Rust mod/内联测试、SwiftPM | Vitest/Cargo 原生发现；Swift 模型接 XCTest testTarget；没有按测试标题选择构建环境。实际发现待验证 |
| 公共初始化 | setupFiles、globalSetup、材料准备、页面构建、失败清理 | App/CSS/浏览器共享材料在初始化阶段准备；没有 Promise 构建缓存或每例重复构建 App |
| 用例与文件作用域 | worker/file/test fixture、before/after hooks、失败和提前退出 | Vitest fixture/onCleanup/onTestFinished、React cleanup、Vite close；进程创建者继续持有原生停止责任 |
| 模块替换与构建 | config、所有 resolveId/onResolve/onLoad、嵌套打包、Worker | 单脚本和页面统一由 Vite 构建；固定模块映射改 resolve.alias。Accept 错误观察的 importer 敏感钩子有独立保留理由 |
| React 渲染 | 源码邻近组件/Hook、集成组件、页面 entry、rerender、卸载 | 普通组件使用框架 render/renderHook/act/cleanup；23 处 createRoot 为独立页面 realm 的真实入口 |
| 订阅与派发 | sessionRealtime、lib/events、Tauri mock、请求进入和注销 | 生产订阅链 + 官方 mock；未保留假 subscriptions/sessionRealtime 或自写 callback 表。延迟 listen 为明确竞态输入 |
| 输入与状态隔离 | data fixture、Host 输入、全局变量、env、storage、clipboard | 纯输入保留；Node 全局交 vi.stubGlobal/stubEnv/spy。Rust permission log 改脚本相对 URL，不污染进程环境 |
| 时间与正向等待 | 微任务、setImmediate、RAF、固定睡眠、轮询、请求完成、真实状态 | 原 Promise、Vitest/Playwright 等待、Node interval/AbortSignal、Rust 原 Condvar/channel；原生无法直接接管项逐类列明 |
| 负向观察与故障输入 | 迟到结果、不可重试、不重复读取、取消、慢响应、乱序 | 原观察窗口、故障延时和受控 resolve/reject 保留；不以立即检查制造通过 |
| 临时与保留文件资源 | temp_dir、别名、/tmp、PID/时钟/UUID 名称、返回 PathBuf 工厂、Drop | 24 处临时根交 tempfile；5 处保留证据分配交 Builder.keep。原显式清理仍用 close 传播失败；保留证据仍保留 |
| 子进程、socket、协议 | runner/material/maintenance、HTTP/TCP、stdio、看门狗、原生/live | Node events.once/readline/asyncDispose；Rust TCP 用既有 Tokio accept/select；看门狗 recv_timeout。真实身份、协议和停止边界不模拟 |
| 执行控制 | Catalog 原生步骤、预算、超时、取消、退出收束、native probe | 不新增调度器；已有 owner 的 wait_settled/finish_all/finish_work/idle close 接管。真实并发锁和跨进程观察保留 |
| 报告与证据 | 框架 JSON、叶结果、初始化/清理失败、独立 live 回执、证据文件 | 消费框架真实报告；删除 Swift stdout 断言计数门禁。未运行、不确定和失败不转换为通过 |

## 复扫发现与修复

| 同根因组 | 改动 | 独立静态 CR |
| --- | --- | --- |
| 截图故障注入 | fake-cua-sdk 发送 SIGTERM 后，以现有 processIdentity（启动身份、排除 zombie）配合 Node interval/100ms 超时确认目标退出；真实观察错误传播，超时不当成功 | 通过 |
| Worker 双轨 | Vite library IIFE 接管单脚本；scenario-page-ipc、Workspace Settings 同步消费；删除 inline-worker、bundleScript 和 Markdown 测试中的第二装配分支 | 通过，旧导入问题已关闭 |
| 固定模块解析 | Storage Preparation、App Exit、Agent Initialization 的固定替换及 Accept desktop 映射直接使用 resolve.alias | 通过；正则覆盖完整路径，10 个初始化目标存在 |
| Swift 自写执行器 | 原 22 处 check、4 处 rejects 及输入迁为 XCTest 原检查，按行为拆为 22 个方法；删除 @main、断言计数和 TS 元测试；保留原 3 个真实 helper 进程场景 | 通过；实际 SwiftPM 发现和链接未验证 |
| 临时根生命周期 | 11 文件 24 处 PID/时钟/UUID/计数器命名与手写清理交 tempfile；permission 工厂把 TempDir 所有权返回消费者；Git Repository 删除纯目录 Drop | 通过；两处无用途路径变量已清理 |
| 已有通知未消费 | Core service closed、authority reader close、Drain Pending read 改用原 Condvar/channel；权限取消由真实 update 驱动，不再猜 300ms | 通过；读者 Barrier 在接收失败时仍会释放，取消未抢在注册前 |
| 全局环境 | controller 的 FAKE_PERMISSION_LOG set/remove 删除；脚本用自身 URL 定位原日志 | 通过 |
| 保留证据分配 | Host failure diagnostics 使用 tempdir_in(...).keep；四个 probe 用保留 TempDir 分配路径，原 hard_link/write 与输出回执保留 | 通过 |

差集补追发现的 14 个等待点也已全部关闭，并由两组独立 CR 交叉覆盖：

| 范围 | 原等待与接管 | 保留语义 |
| --- | --- | --- |
| stop_history_independent、round_progress_browser、round_progress_unbound | 3 处 Browser child/accept/期限循环改 Tokio wait/select/timeout | 120 秒预算、真实子进程、超时 kill/reap；同步 Host handlers 位于 block_on 外，独立读线程保留 |
| stage_tools/ready_handoff、round_progress | 2 处真实 projection listener 通知 Condvar | 原 2/3 个 payload 聚合条件、5/15 秒预算、先监听后触发、unlisten；不以任一通知替代条件 |
| worker_play_recovery（2）、ready_destination（2）、human_start_ready、round_progress、round_definition_revisions | 7 处等待 Session inactive 直接调用 SessionController.wait_for_sessions_inactive | 原 session id、15 秒预算及超时失败语义；不新增取消或派发 |
| acceptance_execution/cleanup_probe、diagnostic_probe | 2 处 finished 轮询改真实 projection 通知与 Condvar 谓词 | release 前监听、原 finished 条件、5 秒预算；同锁通知防丢唤醒，结束时注销 |

这些改动仅把原等待的超时失败检查迁至上游返回处，没有补充功能断言。Acceptance 的事件链已追到真实 RegistryState.app_handle → emit_projection → Tauri Rust callback；SessionTurnGuard 在真实移除 active_turns 后通知；projection 的 work/settle 在 Tokio future 中执行，owner.poll 不是投影生产者。不同 owner 的完成语义没有混用。


临时根批次的文件范围：agent_runtime 的 acp_history/tests、controller_tests、cursor_tests、
permission_tests、protocol_tests；agents/adapters/opencode/tests、agents/tests；
git/extensions/tests、runtime_log/cursor_tests；quality Rust 的 agent_runtime/live_tests、
acp_updates/plan_windows/live。

`previews/tauri/package.json` 的 `test:native` 为 SwiftPM 独立入口，没有接入 fast/full；
原 Preview Tauri Vitest 文件仍被正式项目排除。没有把模型检查迁入首发路径。

## 有明确理由的保留边界

### 框架标准调用与薄适配

- 普通 fixture 声明、数据构造、真实 React.act、框架 cleanup，以及标准库 channel/Condvar 不是自研执行器。
- 独立 Playwright 页面必须创建自己的 React realm；其 createRoot 不属于 Browser Mode 组件挂载遗漏。
- Accept 的错误观察模块必须导入真实 errorReporting，同时让其他模块进入观察模块；保留一个带 importer 排除的 resolveId，避免简单别名产生自递归。固定路径 desktop 分支已移除。
- safe-steering 的真实 ACP 请求配对需要独立 cwd、stderr 与通知观察；当前生产 Peer 不提供同等边界，仓库没有已采用的等价 ACP client。保留薄协议适配，不新增客户端框架。
- Node maintenance 退出仍需记录 error 后等待 close；直接 once(close) 会在 error 时提前拒绝，丢失实际关闭及诊断归集语义。逐行解析和缓冲上限已交 readline/流处理。

### 真实原生观察

- Rust 子进程启动文件、日志、EOF、Child 回收仍读取真实外部事实。范围包括 candidates/npm、ACP history/timeout/plan recovery、providers、Agent preparation/model discovery、native preview、process command/effect/output、临时材料、Codex preparation/cancellation/Host failure/workspace live 与 Git cleanup。当前 Rust 没有已采用的文件 watcher；不为删循环新增线程或改写真实协议。
- 必须观察未回收 zombie、setuid 或 PID 身份的用例不能改为 child.wait，后者会消耗被测状态。ACP observation、process_observation、busy closing 继续使用真实状态。
- ACP force_started 没有即时通知；observe_once/observe_group 本身推进原 owner 的 reap，并在读者或 permit 被持有时观察中间状态。最终 settled 不等于这些中间态，不另发 close 替代原 observation。
- Core 写队列 enqueue、部分锁/准入关闭没有现成通知；对应实际锁/准入谓词保留。已有 closed 通知的两个 Core 路径已替换，不能混同。
- FIFO 的 O_NONBLOCK/ENXIO 是真实 reader 已打开的握手；finish_work 不等价。释放 FIFO 后的最终完成等待已接现有 supervisor。
- Core TestCommandExecutor 的 std::Child 预算、kill/reap 与 runtime_log Drain 的真实 JoinHandle poll 保留，未绕过 owner 新建等待执行器。
- probe 中其余泛型等待仍有真实职责：work_round_start/worker_failure 消费日志、文件、持久状态及 JoinSet 诊断，部分场景有仍在运行的 Service/Maintenance/文件门，不能改成等待全体 settled；plan_material_exit 同时观察真实退出请求和推进 owner，preparation 的 snapshot 早于活动计数 Drop，不能用该通知冒充归零。
- Ready handoff 的 prompt_count 来自真实 Node 日志，期间还要求 Submission 保持 Working；ready_dirty、新 worker failure 观察持久故障或锁尚未释放的中间态。new_worker_failure 的 300ms 是受控配置锁期间的读窗口，没有同等完成通知；不换成等待整个任务结束。
- acceptance probe 的 marker/release 是实际 shell 忽略停止、进入文件门的证据。native_release/probe_support 已用 channel 释放 Provider effect；revision_probe_bridge 是实际认证 MCP TCP/BufReader/读超时。保留其真实协议与资源清理。
- Python fixture 的 fork/setsid、选定 Node 与文件释放属于原生输入；当前未采用 Python watcher，不用 Node fs.watch 冒充其执行环境。
- AppKit 目录面板已接启动、key window 与前台恢复通知；真实 NSWindow/NSOpenPanel/信号源不替换。Go To Folder 和目录切换的两处 500ms 尚无经实际 AX 快照确认的就绪事件，保留原生限制。

### 三处明确的概率性启动时序

以下三处不是已完成的确定性同步，也不以虚假线程开始消息替换实际就绪。独立 CR 已追到 owner，确认当前没有可直接消费的就绪通知：

| 位置 | 保留原因与限制 |
| --- | --- |
| agent_runtime/controller_tests.rs，10ms | Condvar 只通知 Turn 状态改变，不通知 wait_for_sessions_inactive 已进入等待。删除会保留最终 inactive 检查，但可能完全绕过原先尝试观察的唤醒交错 |
| agent_runtime/acp_process/closing_tests.rs，20ms | request_stop 只准备关闭事实；normal observer 是否已进入，requesters/notification_started 没有即时通知。同步 request_stop 或线程启动消息不能证明原交错 |
| resource_owner/process.rs，200ms | Spawned 与写 GO 都不能证明 shell 已安装忽略 TERM 的 trap；现有日志/进程身份没有这个就绪事实 |

继续保留这些已有时序输入，不通过添加产品测试 hook、轮询包装或新调度机制来消灭数字。本次“可直接接管项关闭”不承诺消除原生场景的所有概率性时序。

### 负向窗口、慢输入与范围外

- 队列三个 12 秒禁止派发窗口、writer-lock 150ms、native channel 1200ms idle、work-round 50ms、lifecycle-guide 500ms 等仍保留。
- ACP late reply/disconnect/heartbeat、空 interval 保活、TCP body_delay、SQLite busy 与 Git index.lock/时间输入都是原场景输入；不改成立即完成。
- 真实布局、滚动、ResizeObserver 的 RAF，以及注销/迟到结果后的一轮事件循环观察保留。
- 迁移专项及共享保护依赖（含 assertions、旧格式转换材料）不动。production owner 的等待、文档图片生成工具 export-readme-banner 与 workbench 产品 UI 不扩为测试整改。

## 静态证据与未运行范围

- 当前低成本解析覆盖 1,412 个 JS/TS 文件（quality/apps/packages/previews/tooling/third-party；排除 generated schema），441 个相对阶段基线变化或新增文件无新增解析诊断、非 async await 或失效相对 import/export。仅 createSourceFile，没有 Program、类型检查、转译或 emit。
- 63 个相对阶段基线变化的 Rust 文件经过 rustfmt 的解析输出检查，未执行编译，未写入格式化结果；无解析错误。
- 此前 12 个内嵌 Node 文件门生成片段经仅语法解析，无诊断；本轮 controller 的 2 个脚本也在正确展开 Rust format 转义后仅解析通过；初次直接解析模板转义的诊断不属于生成 JS 语法错误。
- 相对阶段基线变化的行为文件没有达到 900 物理行；未以压缩格式规避上限。
- 阶段 4 静态发现对账仍为 438 文件：393 个单项目命中、45 个正式配置排除。目录迁移后各项目选择不变；新增 Swift 独立入口不在 Catalog 的 fast/full 中。
- 旧 cases/preview、cases/browser、fixture-realtime、built-app、productionSignals、inline-worker、bundleScript 运行时引用已反查。历史施工记录保留为追溯，不视作运行入口。
- 没有运行 fast/full、Vitest 实际发现、TypeScript typecheck、SwiftPM test、Rust 编译、App 构建、真实 Agent、迁移专项或隔离验证。没有拿历史结果证明本轮通过。
- 最终 git diff --check 通过；所有本轮确认的可接管项均经独立静态 CR 关闭，文档整体复核通过。
- 当前没有形成混合 commit。最终阶段需在获批范围内补必要验证，审查只含本任务的 staged diff 后提交；并发/既有差量仍按基线区分。
