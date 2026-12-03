# Scenario coverage

| Scenario | Production path and verification |
| --- | --- |
| Running 初始上下文／当前 Session 存在已索引材料 | Core Agent input tests inspect the actual assembled instructions, Requirement summaries, complete Principles and unversioned discovery. The Host collector test proves an unreadable Spec is bypassed for prompt discovery and surfaced by exact collection. Exact material tests read full Scenarios with existing ref/version rules. |
| Running 讨论与执行的目标一致 | Host context tests verify the non-execution objective and omission of execution material for Running facts. Core Session tests verify mode-specific sections and preserve the explicit task supplied by the owner. |
| 新 Session 首段正文不等待历史补读 | ProjectEntry establishment browser test delays the latest read, delivers the real-scope first delta and rejects foreign or stale scope before merging the late page. |
| Project Stop 遇到未接管 Draft 清理 | Project Stop schedules through the existing Maintenance supervisor; the controlled ACP transport test proves the original owner releases an abandoned process and leaves an adopted Session alone. |
| 正文增量局部更新时保留已定位交互 | Interaction timeline test uses the production delta projector and checks identity reuse, ambiguity rejection and reattachment after a page change. |
| Changes 总体 Session 没有已关联材料 | Core Agent input tests distinguish empty context from material discovery and restrict direct-work instructions to the unbound Changes role. |
| 返工首轮保留精确交接 | Existing Core and Host rework tests read the full committed feedback, prior Review, scene and versioned materials through the production assembly. |
| 首条消息在 Git 写入占用期间提交 | Host routes first Composer acceptance through the existing scoped execution registry without resolving the Git checkout. Existing first-message replay and workspace writer tests cover the two owners separately. A real concurrent native submission has not been observed. |
| 结算清理正文后按首次接纳身份重放 | Core 队列身份测试验证编辑前后仍按原输入匹配，正文清理后拒绝空输入与修改过的输入。 |
| Draft 清理失败不阻断发送 | 受控 ACP 路径在原预留回收确认前复用同一个路由键，并检查已经接管的连接不被 Draft 回收。 |
| 队列展示仅读取必要字段 | Host 队列与快照共享 QueueView，前端队列和历史用例验证实际正文、附件、编辑修订和投递状态。 |
| 写入前按需检查当前同级会话 | 同级摘要由现有 Session owner 提供，独立于精确 Spec 读取。 |
| 首条消息回执丢失 | Host replay tests compare same-ID original queue inputs and reject conflicting model or message input. |
| 明确选定的 Agent 尚未连接 | Host first-message admission resolves cached candidate eligibility, checks replay inside the scoped commit, and leaves live preparation to dispatch when no fallback is possible. Replay and preparation have local tests. Native submit with deliberately delayed Provider initialization remains unobserved. |
| 已接纳 Turn 的展示补读仍在进行 | Host binds the committed live Session from the local cache before sending the Prompt; later history, Board and queue work remains independent. Existing Composer tests and the browser establishment test exercise the UI consumers. Concurrent native projection and Prompt delivery remain unobserved. |
| 普通绑定 Change 的 Turn 按需读取 Guide | Host material assembly reads Guide facts only for exact collection when a scoped entry is already known. Existing scoped discovery and exact material tests exercise the two read surfaces. |
| 返工交接仅在需要时重建 | A controlled ACP peer observes full handoff on first Prompt, compact input on the same basis and Provider session, and a full handoff after a changed basis or restored connection. |
| 新正文 Part 的首个增量到达 | History reducer tests show immediate first nonempty text, ordered draining, rejection of stale generations, and subsequent frame batching. The native WebView observed immediate first-Part publication in the measured short-response turns. |
| 首条消息接管兼容传输 | The controlled ACP peer verifies no Provider Session exists before submission and the first Turn adopts the prepared process. In six real Codex first Turns, the three warm samples finished initialize before Enter and used the prepared process without another launch. |
| Draft 离开或准备依据变化 | The browser establishment test verifies the paired prepare and release requests. The controlled ACP peer checks an abandoned process is stopped and cleanup cannot stop the process already adopted by a Turn. Permission is part of acquisition and release, and Project Stop drains the existing start fence before discarding unclaimed processes. |

本轮实际通过 Core 的 Session 上下文、精确材料、返工和消息队列定向测试，以及 Host 的受控 ACP 上下文、首条消息回放和实际 Turn Git 写入门禁测试。端到端启动耗时和真实并发下的原生首条提交尚未测量。

绑定 Spec 的定向检查由 Host 的目标读取测试覆盖，验证无关正文损坏不阻断接纳，以及缺失、越界目标被拒绝。普通 Turn 复用 Session owner 读取与 Change 准备快照，写入协调和 Reviewer 绑定继续由既有 Host 测试覆盖。

启动路径续查通过 40 项 Host 定向测试，覆盖 Project 关闭、队列回执、目标 Spec、准备输入与失效、工作区门禁、写入互斥及 Reviewer 准入。本仓库 44 份 Spec 的 Rust debug 微基准中，旧全目录扫描的 30 次热缓存中位数为 107.297 ms，同目标路径检查为 0.093 ms。该结果只对应目标校验步骤。

显式启用 `SDABLE_AGENT_TIMING=1` 后，首轮链路的 Host 诊断包含入队、claim、准入、Prompt 已写与首个可见 delta，另保留 Provider 进程启动与会话建立记录。Prompt 已写日志由持久派发检查点发出。原生队列验证脚本会显式开启诊断，普通发送省去诊断日志文件 I/O。定向测试与诊断覆盖不代表原生 App 冷启动、热启动或首字延迟已实测。

此前本地执行通过 66 项 Host 定向测试（含受控 ACP）和 40 项 Composer 与会话建立前端测试。两份 active Change 严格校验、Scenario 覆盖矩阵和源码大小检查通过。复跑的 3 项既有 Core 失败仍影响完整验证门禁，分别涉及 Accept 恢复、Stop 后 Ready 准入和 Accept 进度投影。
Host 执行边界 Clippy 另报告 7 处受禁阻塞调用，均位于本轮未改动的生产文件。当时真实 Codex ACP 复跑未执行。后续隔离实测见下节。


## 原生时延对照

同一原生构建、同一隔离 Project、默认自动审批及 Codex `gpt-6-sol`，每组 3 个新 Session，草稿打开到 Enter 约 0.95–1.02 秒。关闭与开启草稿传输预热时，Enter 到 Prompt 写入检查点的中位数为 852 ms 与 603 ms。关闭预热的三个样本为 713、852、864 ms，开启预热的三个样本为 573、603、686 ms。两组均在接纳首条消息后打开 Provider Session。六个真实 Turn 的首个流式更新都在 Host 路由注册后到达。快速发送的另外三组首轮和同一 Session 次轮未显示稳定的端到端收益。Connector 到 WebView 仍是毫秒量级，DOM 与布局帧单独观测。

本次收尾通过 59 项 Host 定向测试、77 项前端单测、22 项浏览器用例及桌面产品源码类型检查。全仓前端构建仍在本次未改动的测试类型和测试 fixture 源码门禁失败。

完整 Core Catalog 再现 Accept 恢复、Stop 后 Ready 准入和 Accept 进度投影三项既有失败，随后在存储用例阶段因运行器写入租约丢失中止。Host 执行边界与原生命令一致性检查继续报告本次未改动的路径。未通过全仓门禁，未创建提交。

## 聊天条目、计时与交互

| Scenario | 生产路径与验证 |
| --- | --- |
| 空闲发送不被先到的 Assistant 事件移动／时间 block 与 blocker 不越过新 Turn 的起始输入 | `AssistantThreadWindow` 依次交付乐观输入、Turn 投影和正文，验证 Codex、Claude Code、最小 ACP 的起始条目与时间区身份、文本顺序及目录文案。 |
| 运行用时固定在输出顶端／正常执行尚未到达正文 | `AssistantThreadWindow` 模拟无原生时间归属的先到通知与后到正文，验证首个确切原生时钟进入固定时间区。 `ExecutionFeedback` 验证快速正文不闪等待、实际渲染后撤下等待，以及独立历史失败仍可恢复。 `NativeTurnTime` 验证原生计时与完成时刻。 |
| 运行中默认 Steering 不产生第二 Turn／队列回退只在发布时进入时间线一次 | `AssistantThreadWindow` 验证两个乐观插入在同轮原位确认且仅有一个时间区。`sessionQueue`、`SessionMessageQueue` 和历史 Steering 回归覆盖队列接纳、正文交接和精确持久切点。 |
| 有来源时原位显示状态并从 Composer 处理／操作结果与恢复可读 | `AssistantThreadWindow` 通过 Session reader 验证已知来源的 pill、未知来源不伪造位置、处理后原地更新，以及同一身份只在 Composer 保留一个待处理入口。交互 reader 及浏览器套件保留原接续与错误处理覆盖。 |

最终定向验证通过 15 个测试文件和 114 项用例。长会话性能套件的四项槽读取预算失败已在改动前源码投影中复现。全量测试类型检查仍报告原有 `nativeTurnTime.vitest.test.ts` 的可选字段类型以及 Host 的 JavaScript fixture 门禁。

隔离的原生 App 分别使用真实 Codex、真实 Claude Code 和仅实现标准 ACP 的本地测试 Agent，在每种 Agent 的首轮及同一 Session 次轮检查了输入、唯一顶部时间区及回复的 DOM 顺序。Codex 的两轮均同时显示顶部原生用时与底部完成时刻。最小 ACP 的两轮均保留时间区位置，且没有原生用时或完成时刻。三个隔离 App 均已停止。跨 Agent 文案、同轮 Steering、带来源的交互及无来源回退通过浏览器的可控场景验证。

全量门禁仍失败，未创建提交。

## 合并门禁复查

保留原有性能预算。交互回显复用展示索引的候选集合，历史发布只核对待交接输入，活跃轮次状态只重绘所属消息。持久 Parts 在现有更新路径维护原生轮身份的一致性，原生边界在混合身份时仍按真实 Part 切分。追加、替换、截短、读历史和定位交互继续使用既有 Scenario。

全量 TypeScript 检查、历史读写与队列定向用例、生产模式四组浏览器性能用例均通过。共享 MCP attribution 夹具迁到质量工程 TypeScript 验证范围，继续调用同一生产协议投影。

冷打开先准备真实阅读锚点或末条消息，随后按实测窗口补齐。最终定向功能验证 136 项和生产模式性能验证 22 项通过。冷打开后按真实就绪条件开始尾部预算测量，原有工作量与 DOM 身份断言保留。

Catalog 仍报告 Host 执行边界和原生命令一致性失败，Core 重跑复现 Accept 恢复、Stop 后 Ready 准入及 Accept 进度投影失败。Host lint 命中的已改文件中，报错调用均能在 init 基线找到。原生命令检查报告两个未识别的注册，其中 get_project_related_projection 在项目关联读面有生产调用。提交门禁仍未通过。

迁移后的夹具通过两项 Rust Host 契约测试，分别验证归因拒绝后的结算与恢复、迟到原生回执到交互消费者。


## 实时接收与职责分流复核

本轮通过 Core 上下文 64 项、Host 上下文 4 项、受控 ACP 5 项、任务监督 6 项，以及前端定向 30 项和桌面产品源码类型检查。OpenSpec 严格校验、Scenario coverage 矩阵与源码大小检查通过。

浏览器夹具延迟历史读取，先交付当前会话正文，再合并迟到的历史页。独立读者测试覆盖 WebView 接管前的增量。未重新测量原生 App 的首段正文时延，也未在原生 App 中注入 Draft 进程回收失败。

## 独立复审后验证

复审覆盖上下文与职责分流、Host 队列及 ACP 所有权、WebView 历史接管与渲染。回归验证覆盖原始输入重放、原子 Steering 接纳、旧队列投影迟到、首段正文早于建立事件、接管后历史迟到及正式 Provider 绑定变更。

Core 定向 58 项、Host 定向 12 项、前端定向 263 项和 IPC 接线复验 43 项通过。工作区 TypeScript、两份 OpenSpec 严格校验、Scenario coverage 与源码规模检查通过。前端生产构建及产物门禁通过，Catalog 证据为 2026-11-10T16-23-52-595Z-c3c224ea。

隔离 Git 夹具中的真实 Codex ACP 通过分流验证，包含仅要求完整方案、明确实施、普通讨论与影响未知。仅要求方案时工作区和 HEAD 保持原样。本轮沿用已有跨 Agent 原生展示证据，未重新测量原生端到端时延。

隔离复跑开始前的源码时，旧方案导航及准入套件 5 项和 ACP 诊断测试 1 项复现原有失败。开发模式下原有 12 项性能测试也复现失败，相应的生产模式性能测试通过。

## 启动与派发责任收敛

| Scenario | 生产路径与验证 |
| --- | --- |
| Human Change 讨论首次有效输入触发预热／当前 Agent 目录尚未 Ready | Composer 记录有效输入，Project Chat 以 Draft 身份保存输入事实并在目录 Ready 后准备传输。浏览器通过实际 Project Entry 验证打开和聚焦不预热、首次输入触发和离开后释放。同一浏览器场景在目录未 Ready 时粘贴，再验证 Ready 后补触发。 |
| 总体讨论从 Board 接管预留传输 | Project Entry 取得默认讨论意图的 Agent 和权限，使用同一个 Draft 身份预留并提交。浏览器验证连续两次取得不同的预留，以及离开第一次后释放原身份。 |
| 两个 Session 复用监听端口／一个 Session 结束而同 Provider 仍有其他 Session | 共享监听测试验证固定 Session 路由、另一个 token 不能切换当前连接，以及关闭第一条连接后第二条继续调用。生产 sidecar 的打包合约测试验证它在首个工具请求前认证。 |
| 内部状态改变而窗口保持打开 | Session 队列消费持久提交和 Turn 释放通知，重试等待真实到期；Settings 和存储准备消费 Host 事件，页面可见或读取恢复时对账。独立复核覆盖 Steering 迟到结算后待派发输入的唤醒。 |
| 关闭和 Turn 注册同时发生 | Host 定向注册测试覆盖 Project 与 Change 关闭、Reviewer、Definition 写入排他及工作区写入。独立复核追查并修正 Accept 集成对账、未完成清理、Definition 已提交门禁，以及 MCP 监听的退出竞争。 |
| 执行入口复用准备后的工作区／Attempt 准备命令仍在运行或失败 | Working Git 校验发布目录和权限根。Preview owner 发布已提交的 Attempt 准备回执，并从现有 Project RuntimeStore 快照恢复。手动工作区用量检查继续真实校验 Git。 |

最终前端定向执行包含 96 项会话建立、草稿动作、存储准备和队列测试，以及 1 项打包 MCP sidecar 合约测试，桌面产品源码类型检查通过。全仓类型检查仍报告独立 Board 改动涉及的测试夹具问题。两项既有 MCP 投影断言与 `quality/reports/change-orchestration-coverage.json` 中的原始失败相同，相关测试直接调用未改动的请求投影。此次实现经过三个独立审查上下文及复查。

Host 最终定向执行 107 项通过，另有 3 项 opt-in 真实 Agent 用例保持忽略。排除项仅为上段已记录的两项既有断言。OpenSpec 严格校验、Scenario coverage 矩阵、源码大小及 staged diff 检查通过。

隔离真实 ACP 冒烟通过 Codex 和 Claude Code 各一轮。Codex 使用测试参数显式选择当前可用的 `gpt-6-sol`，验证只读 Echo 经实际 Session MCP 注册执行恰好一次，并收到原生最终回答。Claude Code 使用已安装 Connector 的发布入口，验证实际首轮正文及连接正常关闭。另一次 Codex 并发工具验证观察到 wait 与 query 同时执行，写入型 ask 被 Provider 取消，未取得该场景要求的三方重叠证据。本轮未重新测量从 Enter 到渲染的时延。
