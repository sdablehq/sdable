# 测试框架装配盘点

审查基线为 `ad3392af5`。本文是本次整改的内部取证记录。产品行为以 OpenSpec 为准。

## 盘点范围和证据

- 通过 `inspectRunSelection` 解析 `fast`、`full` 的当前 Catalog 定义，再用 Vitest 原生发现覆盖配置内的所有项目。分别记录已被发布测试集选择的项目、仅能独立运行的项目，以及暂缓文件。
- 从被发现的测试继续检查共享 fixtures、打包浏览器入口、Browser Mode 日志、Rust 原生测试 owner 和独立命令。搜索挂载/卸载、监听/派发、浏览器准备、固定等待和手写轮询。产品正常运行时的 React 入口不属于测试装配。
- 真实 Host、Agent、Playwright 应用进程和单次时序故障注入保留原来的产品边界。迁移专项保持原有入口和证据。
- 将“框架能接管且完成替换”“本次验证失败或仍待替换”“由真实外部边界要求保留”分别记录。发现结果只能证明选择，执行结果单独记录。

## 独立审查修复

| 场景 | 改动 |
| --- | --- |
| 自动读取第一份会话快照 | Tauri 测试发布器只推进 Host 序列并发事件。队列等待挂载启动的实际读取；待答用例在挂载前准备响应并等待 loaded。保留明确命名的主动刷新场景。 |
| 快速正文与运行提示 | 在提交正文后分段推进虚拟帧和时钟，总计保持原来的 180 ms 观察窗口。 |
| 历史回调晚于退订 | 通过官方 Tauri mock 正常投递通知，只在单个用例暂停这一次已取得的回调，在退订后恢复该次调用。 |

## 本轮整改与复验

- 从旧基线浏览器报告逐项核对 71 条失败。17 条删除或合并，54 条按现行行为保留并复验通过。下文保留原用例标题，便于和旧报告核对。
- 方案读取改用 Host 登记，修订改用精确变更身份与现行待答交互。删除只读实现计数、私有 lease、旧独立按钮与旧 Turn 查找的装配。保留验收、恢复、键盘、草稿和长会话的用户可见验证。
- 从测试入口沿共享夹具复查挂载、事件、等待、进程和目录。额外将历史阅读、权限外的投影通知、返工查看、进度阅读、会话反馈和编辑器中的手写生命周期交给现有框架。
- 两条已删除的方案调整重复路径由 `useProjectEntrySessionActions.planAdjustment.browser.vitest.test.tsx` 验证精确请求身份与显式重试。两条 Board 重复路径由 `ChangeBoard.failureIsolation.browser.vitest.test.tsx`、`changeQueryRequests.resources.vitest.test.ts` 和 `changeQueryRequests.vitest.test.ts` 验证。
- 终检以最后一次定向报告按完整路径合并，31 个文件共 241 条通过。定向测试涵盖当前修改与保留证据的相邻用例。TypeScript 项目构建、OpenSpec strict 校验与 Scenario coverage 命令完成。原生发现列出 392 个 Vitest 入口，包含独立项目。
- 直接调用 `inspectRunSelection` 核对实际定义。fast 的 Vitest 步骤只选 Node 项目。full 同时选择 Node、`apps/desktop-browser`、`quality-browser` 和 `quality-ui*`。项目内的首发过滤继续生效。本轮只运行定向测试和发现，未执行 fast/full 计划。
- 清零尚未达到。部分原有 React 根仍在，包括 `TurnMetadataWork`、`sessionNavigation`、`definition-plan-accessibility`、`action-order`。`OrchestrationControls` 换装造成额外读取与监听时序偏差，保留其原装配并定向复验。诸如 `WorkRoundHeaderControls` 和 `permissionAttention` 的测试级监听仍待迁移。
- 真实原生进程、Agent 协议、应用产物启动入口和明确的单次外部故障注入继续保留。Rust 源码和原生入口仅作静态复扫。迁移专项不在本次施工范围内。

## 71 条旧失败逐项对账

### OrchestrationSidebarLayout

- 人工启动计数在最窄侧栏与大字号下仍完整处于第二行。 保留最窄栏大字号的可访问计数和换行，使用框架挂载。

### PresentationTailWork

- 100 messages: actual tail slot and consumer work stays local。 保留正在生成的尾部正文追加，移除实现计数，使用框架挂载。
- 1000 messages: actual tail slot and consumer work stays local。 保留正在生成的尾部正文追加，移除实现计数，使用框架挂载。
- 100 tool Parts: actual tail update and append stay scoped。 删除。该条的变更后验证只读取计数器与分配量。
- 1000 tool Parts: actual tail update and append stay scoped。 删除。该条的变更后验证只读取计数器与分配量。

### TurnMetadataWork

- 100 messages: existing-body body and Turn lifecycle in the same frame stay local。 保留正文、Turn 阶段和阅读位置，移除实现计数；该文件仍有原挂载。
- 1000 messages: existing-body body and Turn lifecycle in the same frame stay local。 保留正文、Turn 阶段和阅读位置，移除实现计数；该文件仍有原挂载。
- 100 messages: first-body body and Turn lifecycle in the same frame stay local。 保留正文、Turn 阶段和阅读位置，移除实现计数；该文件仍有原挂载。
- 1000 messages: first-body body and Turn lifecycle in the same frame stay local。 保留正文、Turn 阶段和阅读位置，移除实现计数；该文件仍有原挂载。

### AcceptFlowLease

- 未提交的验收确认持续消费目标，关闭时释放。 删除。只核对私有 cache lease；现行消费归 project scope。

### ReviewerContinuation

- 恢复发现正式结果已保存时只展示结果，不派发也不进入接续。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。
- Host 不允许接续时显示原因；活动只允许停止一次。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。
- 正式通过且活动中，发送等待保持只读。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。
- 正式通过且活动中，无发送等待保持只读。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。
- 正式否定且活动中，发送等待保持只读。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。
- 正式否定且活动中，无发送等待保持只读。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。
- 停止失败晚到不会显示到另一个 reviewer。 保留 Host 准入、正式结果和活动停止隔离，以当前可见状态验证。

### SessionViews

- Host membership alone creates ordered views and releases reads when switching sessions。 Host 登记身份驱动入口和键盘阅读顺序，使用框架挂载。
- view entry DOM and keyboard order remains stable after return。 Host 登记身份驱动入口和键盘阅读顺序，使用框架挂载。
- view entry DOM and keyboard order remains stable after membership。 Host 登记身份驱动入口和键盘阅读顺序，使用框架挂载。

### acceptRecovery

- interrupted closed request releases mounted pending and reopens qualification。 保留中断后恢复和避免重复提交，移除私有 lease 检查。

### sessionNavigation

- 历史记录按身份打开终态会话，失败可重试且不回填活跃 Rail。 补齐 Host 方案登记，通过实际按钮定位器打开和重试，仍用原挂载。

### useCardPreparation

- Recover Startup IPC 返回真实阻碍时，未选中 Change 的 Board 仍显示检查弹窗。 保留真实启动 IPC 阻碍及弹窗诊断，使用框架挂载。

### useChangeQueryPage.isolation

- identity failure stays in Draft while real Running hook pages and retains Stop。 合并。实际 Board 的 Draft 故障隔离，以及查询资源的隔离、游标和刷新由各自 owner 验证。
- an unrelated resource preserves real hook history cursors; an in-page update refreshes only its column。 合并。实际 Board 的 Draft 故障隔离，以及查询资源的隔离、游标和刷新由各自 owner 验证。

### useProjectEntryModel.establishment

- 早到的首段正文接管到已建立会话，迟到历史与重进保留正文 (changesNewSession)。 准备当前 application config IPC，保留早到正文承接和重新进入的行为。
- 早到的首段正文接管到已建立会话，迟到历史与重进保留正文 (changeNewSession)。 准备当前 application config IPC，保留早到正文承接和重新进入的行为。

### useSessionActionExecutions

- 读取期间通知被保留，并只为仍被消费的会话补读。 通过真实 Tauri 事件链送达修订缺口，保留在途补读。

### action-order

- HTML modal 的取消、返工、检查和最终确认维持 DOM、坐标、Tab 与原 owner 回调。 以可见按钮文案检查实际浏览器交互次序，仍用原挂载。

### definition-confirmation-refresh

- 过时确认在旧材料读取中要求追读且不重放保存。 Host 登记随真实材料刷新传入，框架管理挂载、重入和等待。
- 重开方案时在途旧读取之后追读持久变化。 Host 登记随真实材料刷新传入，框架管理挂载、重入和等待。
- 材料在途时卸载并重入会追读，多个消费者不额外读取。 Host 登记随真实材料刷新传入，框架管理挂载、重入和等待。

### definition-confirmation

- background material reading keeps the original confirmation editor mounted。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- opening and reopening the exact proposal requests material refresh。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- the original command keeps the exact progress entry and partial creation through close/reopen。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- the opened reader retains tabs while authority failure and a registered replacement arrive。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- replacement and close/reopen preserve unsent adjustments on their exact historical proposal。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- stale references and conflicting Host payloads stay read-only; explicit retry targets the original submission。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- a readable candidate without a plan identity cannot be confirmed or revised。 删除。旧装配先要求打开未登记方案的 reader，现行界面无此入口。无身份路径有同文件的明确负例。
- an already admitted historical save retains original command recovery without new candidate qualification。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- restored tool positions add only compact anchors and never create readers from chat fences。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- new revisions and earlier pages retain long-document reading position in the open modal。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。
- unknown revision admission keeps the displayed draft and replays the frozen Turn and target after metadata advances。 合并。旧装配依赖已退出真实路径的 list_agent_turns 查找，按原请求核对由方案修改 owner 验证。
- a recovered admitted Turn is never resent and a later edited draft stays on the original displayed proposal。 合并。旧装配依赖已退出真实路径的 list_agent_turns 查找，按原请求核对由方案修改 owner 验证。
- historical candidates and slots without a submission identity offer no directed retry。 补齐 Host 登记，保留精确方案阅读、重开、调整和恢复。

### definition-plan-accessibility

- zh-CN light: compact anchors expose only the latest version, real interaction feedback and long accessible titles。 补齐 Host 登记，保留键盘、进度与正文读取；仍用原挂载。
- zh-CN dark: compact anchors expose only the latest version, real interaction feedback and long accessible titles。 补齐 Host 登记，保留键盘、进度与正文读取；仍用原挂载。
- en-US light: compact anchors expose only the latest version, real interaction feedback and long accessible titles。 补齐 Host 登记，保留键盘、进度与正文读取；仍用原挂载。
- en-US dark: compact anchors expose only the latest version, real interaction feedback and long accessible titles。 补齐 Host 登记，保留键盘、进度与正文读取；仍用原挂载。
- narrow long proposal permits keyboard tabs, exact progress entry and focus restoration without commands。 补齐 Host 登记，保留键盘、进度与正文读取；仍用原挂载。
- overview preserves every field, empty requirements stay readable and interrupted Host records reopen with exact qualification。 补齐 Host 登记，保留键盘、进度与正文读取；仍用原挂载。

### definition-revision-action-order

- Running / zh-CN：撤销先于确认，真实 Tab 与窄宽几何一致，原命令失败后显式重试。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- Running / en-US：撤销先于确认，真实 Tab 与窄宽几何一致，原命令失败后显式重试。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- Ready / zh-CN：撤销先于确认，真实 Tab 与窄宽几何一致，原命令失败后显式重试。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- Ready / en-US：撤销先于确认，真实 Tab 与窄宽几何一致，原命令失败后显式重试。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- 精确提案 unavailable 时仅禁用确认，撤销仍可达且原 payload 不变。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- 精确提案 processed 时仅禁用确认，撤销仍可达且原 payload 不变。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- 精确提案 missingComparison 时仅禁用确认，撤销仍可达且原 payload 不变。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- 精确提案 wrongRevision 时仅禁用确认，撤销仍可达且原 payload 不变。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- 精确提案 readError 时仅禁用确认，撤销仍可达且原 payload 不变。 删除。旧独立撤销/确认按钮和命令顺序已退出当前入口，现行待答交互及显式恢复保留。
- Running / zh-CN：已批准后只保留恢复投影，不重开撤销或重新判定确认资格。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- Running / en-US：已批准后只保留恢复投影，不重开撤销或重新判定确认资格。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- Ready / zh-CN：已批准后只保留恢复投影，不重开撤销或重新判定确认资格。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- Ready / en-US：已批准后只保留恢复投影，不重开撤销或重新判定确认资格。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- chat 入口读取同一完整修订，accept 后重开只回读原处理结果。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- chat 入口读取同一完整修订，decline 后重开只回读原处理结果。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- chat 入口读取同一完整修订，cancel 后重开只回读原处理结果。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- detail 入口读取同一完整修订，accept 后重开只回读原处理结果。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- detail 入口读取同一完整修订，decline 后重开只回读原处理结果。 以真实修订身份、待答处理和原命令恢复验证现行契约。
- detail 入口读取同一完整修订，cancel 后重开只回读原处理结果。 以真实修订身份、待答处理和原命令恢复验证现行契约。

### draft-visual-result

- 快速新增只有写入成功才清稿，取消零写入，失败留稿并显式重试。 保留取消、失败留稿和显式重试，去掉私有刷新任务状态。

## 合入 init 后的装配复扫

- 复扫以合并提交 `66bfb2f0b` 为基线。393 个 Vitest 入口由正式项目配置列出。fast 选择 Node 组。full 选择 Node、`apps/desktop-browser`、`quality-browser` 和 `quality-ui*`。四个暂缓 Browser 文件和一个暂缓 Node 文件只通过本地定向配置复验。正式 Catalog 和首发过滤保持原样。
- 测试文件已无直接调用 `createRoot`。组件和 Hook 交给 Vitest Browser React，重挂载显式卸载旧容器。盘点中仍命中的浏览器 fixture `entry.tsx` 是页面导航所需的应用入口。React 的同步用户事件、受控提交及边界故障保留真实行为。
- Browser Mode 和 Node 套件中针对 Tauri 监听模块的 `vi.mock` 已移除。权限、工作轮次、变更详情、看板、验收恢复、Preview 活动和 Rail 经正式事件订阅接收官方 mock 的通知。只在测试明确要求订阅失败、延迟安装或退订后迟到时拦截对应调用。
- 删去一个把暂停期间的通知和详情重试绑在一起的重复用例。分别由 `projection-notification-recovery.browser.vitest.test.tsx` 的暂停缺口回放、失败保留旧内容与显式重试验证。消息追加保留原阅读位置验证，随后以同一批消息重进最新窗口验证新正文可读。滚动本身沿用已有独立滚动用例。
- 47 个改动后的测试文件定向复验共 489 条通过。TypeScript 项目构建、两个相关 OpenSpec strict 校验和 Scenario coverage 完成。
- 项目窗口、Workspace 投影生命周期、Change Description 的三组打包页复用一次 worker 级浏览器夹具。官方 Tauri mock 管理事件注册、退订与投递，真实 App 构建、页面导航和窗口协议继续参与验证。窗口回包和场景回包按固定层级组合。首轮 26 条中 23 条通过，3 条独立讨论用例因快照缺少现行的 `activeSessionIds` 未通过，补齐 Host 快照后定向复跑 3 条通过。
- 整体清零尚未验收。复扫仍发现其他打包 App 的入口拦截、部分独立页面的无效事件分支，以及需要区分 owner 等待和真实进程时序的原生测试。未运行 fast/full 整组或 Rust 测试，迁移专项留在原路径。

### 继续复扫与待验证改动

- 其余打包 App 的批准执行、Change 工作区、实体详情读取、Git 引用和草稿绑定已接入同一 IPC 夹具。批准执行的独立项目切换页只由使用它的用例初始化。详情读取和暂缓的 Workspace Settings 改为受控回包，保留原有加载、失败、重试或刷新验证。
- 已删除官方 mock 接管后的多余事件分支。会话队列和待答交互删除固定间隔广播，首次状态从 Host 形状的快照取得，后续状态变化通过正式事件订阅投递。原先依赖重复到达的两个交互场景仍显式重发一次，沿用原断言。
- 用户暂缓上述定向执行。本批改动留在工作区，待实际复验及提交。Workspace Settings 只能用本地定向配置发现，正式发布入口仍将其排除。
- 单独列出的九项已改完源码。横向状态列表、Clipboard 和 Lifecycle Result 使用官方 Tauri mock，Node 全局由 Vitest 恢复。ACP History 等待原生关闭 owner。打包浏览器的弹窗关闭、滚动和同 URL 导航使用 Vitest 条件等待，继续通过实际打包进程读取结果。Appearance 直接采样浏览器动画时间轴，Lifecycle Opening 先确认退出对话框就绪，再用 Playwright 时钟推进原有观察窗口。
- 九项沿用原有断言和用例发现配置。静态检查通过，未执行对应 Rust、独立打包协议、Browser Mode 和 Playwright 用例，改动与上批一起留在工作区。

## 当前候选清单

以下定位取自提交前当前工作树。已发现指 release Catalog 选择的 Vitest 项目发现文件。辅助／原生／独立包括共享入口、原生测试和独立项目。词法命中需要按场景判断，真实进程关闭、定时器故障注入与产品启动入口属于必要边界。

### React 根与清理

- 发布项目已发现 `apps/desktop/src/features/chat/AssistantMarkdownWindow.browser.vitest.test.tsx` 第 338、341、343、346、350 行
- 发布项目已发现 `apps/desktop/src/features/chat/DefinitionPlanAnchor.browser.vitest.test.tsx` 第 15 行
- 辅助／原生入口 `quality/cases/browser/fixtures/board-query/entry.tsx` 第 36 行
- 发布项目已发现 `quality/cases/preview/change-description-presentation.browser.vitest.test.tsx` 第 13、21 行
- 辅助／原生入口 `quality/cases/preview/fixtures/accept-preflight/entry.tsx` 第 67 行
- 辅助／原生入口 `quality/cases/preview/fixtures/agent-connection-layers/entry.tsx` 第 89、91 行
- 辅助／原生入口 `quality/cases/preview/fixtures/agent-connection-notice/entry.tsx` 第 43 行
- 辅助／原生入口 `quality/cases/preview/fixtures/agent-initialization/entry.tsx` 第 35 行
- 辅助／原生入口 `quality/cases/preview/fixtures/agent-intents/entry.tsx` 第 51 行
- 辅助／原生入口 `quality/cases/preview/fixtures/app-exit-progress/entry.tsx` 第 71 行
- 辅助／原生入口 `quality/cases/preview/fixtures/appearance/entry.tsx` 第 41 行
- 辅助／原生入口 `quality/cases/preview/fixtures/application-error-boundaries/entry.tsx` 第 74 行
- 辅助／原生入口 `quality/cases/preview/fixtures/approve-and-run/scope-entry.tsx` 第 23 行
- 辅助／原生入口 `quality/cases/preview/fixtures/blocker-presentation/entry.tsx` 第 95 行
- 辅助／原生入口 `quality/cases/preview/fixtures/change-deletion-progress/entry-2.tsx` 第 10 行
- 辅助／原生入口 `quality/cases/preview/fixtures/change-deletion-progress/entry.tsx` 第 11 行
- 辅助／原生入口 `quality/cases/preview/fixtures/change-description-presentation/entry.tsx` 第 28、29 行
- 辅助／原生入口 `quality/cases/preview/fixtures/chat-surface-interactions/entry.tsx` 第 50 行
- 辅助／原生入口 `quality/cases/preview/fixtures/domain-content-appearance/entry.tsx` 第 33 行
- 辅助／原生入口 `quality/cases/preview/fixtures/execution-workspace/entry.tsx` 第 145 行
- 辅助／原生入口 `quality/cases/preview/fixtures/internal-activity-history/entry.tsx` 第 19 行
- 辅助／原生入口 `quality/cases/preview/fixtures/lifecycle-opening/entry.tsx` 第 129 行
- 辅助／原生入口 `quality/cases/preview/fixtures/project-opening/entry.tsx` 第 242 行
- 辅助／原生入口 `quality/cases/preview/fixtures/project-session-rail/entry.tsx` 第 549 行
- 辅助／原生入口 `quality/cases/preview/fixtures/session-feedback/entry.tsx` 第 470 行
- 辅助／原生入口 `quality/cases/preview/fixtures/session-speed/entry.tsx` 第 93 行
- 辅助／原生入口 `quality/cases/preview/fixtures/storage-preparation/entry.tsx` 第 124 行
- 辅助／原生入口 `quality/cases/preview/fixtures/subagent-detail/entry.tsx` 第 279、280 行
- 辅助／原生入口 `quality/cases/preview/fixtures/workspace-settings/entry.tsx` 第 327 行
- 发布项目已发现 `quality/cases/preview/subagent-detail.browser.vitest.test.tsx` 第 13、21 行

### 事件替身或直接派发入口

- 发布项目已发现 `apps/desktop/src/actions/changeQueryRequests.summaries.vitest.test.ts` 第 145 行
- 发布项目已发现 `apps/desktop/src/features/orchestration/OrchestrationControls.browser.vitest.test.tsx` 第 321 行
- 发布项目已发现 `apps/desktop/src/features/projects/WorkRoundHeaderControls.browser.vitest.test.tsx` 第 148 行
- 发布项目已发现 `apps/desktop/src/features/projects/history/useAgentHistory.idle.browser.vitest.test.tsx` 第 44 行
- 辅助／原生入口 `apps/desktop/src/state/project/previewActivity.vitest.test.ts` 第 44、45 行
- 发布项目已发现 `apps/desktop/src/state/project/sessionRealtime.vitest.test.ts` 第 84、85 行
- 辅助／原生入口 `quality/cases/contracts/preview-activity-projection.browser.vitest.test.tsx` 第 31 行
- 辅助／原生入口 `quality/cases/preview/fixtures/accept-preflight/signals.ts` 第 4 行
- 辅助／原生入口 `quality/cases/preview/fixtures/application-error-boundaries/entry.tsx` 第 52 行
- 辅助／原生入口 `quality/cases/preview/fixtures/storage-preparation/entry.tsx` 第 91 行
- 辅助／原生入口 `quality/cases/preview/fixtures/subagent-rail/entry.tsx` 第 23 行

### 固定等待、轮询和真实时间测试

- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_history/request_lifecycle_tests.rs` 第 217 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_history/tests.rs` 第 510 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_host/timeout_tests.rs` 第 77、231 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/app_shutdown.rs` 第 221 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/closing_tests.rs` 第 67、109、202、364 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/idle_tests.rs` 第 35、50 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/observation_tests.rs` 第 17、239 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/ownership_tests.rs` 第 651、684 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/plan_recovery/tests.rs` 第 111 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/registry.rs` 第 561、646 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process/workers.rs` 第 165 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/acp_process_tree.rs` 第 385 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/capabilities/durable_interaction_tests.rs` 第 658 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/connection_shutdown.rs` 第 60、73 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/connection_shutdown_tests.rs` 第 108、140 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/controller_tests.rs` 第 248 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/delegation_controller_tests.rs` 第 144 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/providers/cursor/closing_tests.rs` 第 119 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/providers/model_discovery/tests.rs` 第 121 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/session_controller/idle_reclamation/maintenance_tests.rs` 第 112、118、139 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/session_controller/idle_reclamation/tests.rs` 第 535、582 行
- 辅助／原生入口 `apps/desktop/host/src/agent_runtime/session_controller/native_observation/category_process_tests.rs` 第 367 行
- 辅助／原生入口 `apps/desktop/host/src/agents/adapter_process/tests.rs` 第 60 行
- 辅助／原生入口 `apps/desktop/host/src/commands/application/agents/agent_connector_updates/tests.rs` 第 40、48 行
- 辅助／原生入口 `apps/desktop/host/src/commands/application/agents/agent_model_discovery/tests/closing_tests.rs` 第 31 行
- 辅助／原生入口 `apps/desktop/host/src/commands/application/agents/agent_preparation/entry_change_tests.rs` 第 60、68 行
- 辅助／原生入口 `apps/desktop/host/src/commands/application/agents/agent_preparation/tests.rs` 第 227 行
- 辅助／原生入口 `apps/desktop/host/src/commands/application/lifecycle/app_exit/progress/tests.rs` 第 89、107 行
- 辅助／原生入口 `apps/desktop/host/src/commands/application/lifecycle/app_exit/shutdown/tests.rs` 第 40、79 行
- 辅助／原生入口 `apps/desktop/host/src/commands/change/acceptance/acceptance_execution/mod.rs` 第 637 行
- 辅助／原生入口 `apps/desktop/host/src/commands/change/definition/definition_materials/temporary/process.rs` 第 386 行
- 辅助／原生入口 `apps/desktop/host/src/commands/change/definition/definition_materials/temporary/tests.rs` 第 568、616 行
- 辅助／原生入口 `apps/desktop/host/src/commands/project/orchestration/mod.rs` 第 588 行
- 辅助／原生入口 `apps/desktop/host/src/commands/session/agent_turn_registration_tests/definition_projection.rs` 第 60 行
- 辅助／原生入口 `apps/desktop/host/src/commands/session/subagent_communication/tests.rs` 第 139 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/preview/native_release.rs` 第 459 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/preview/stopping.rs` 第 368 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/closing_tests.rs` 第 20、313、450 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/command_execution.rs` 第 72、162 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/command_execution/tests.rs` 第 155、265 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/effect/tests.rs` 第 70 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/output.rs` 第 324、378 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/output/tests.rs` 第 81、214、355、484、548、716 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/process/ownership.rs` 第 460、553、671、720、795 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/shutdown/tests.rs` 第 59 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/task_supervisor.rs` 第 420、527 行
- 辅助／原生入口 `apps/desktop/host/src/control_plane/task_supervisor/tests.rs` 第 35 行
- 辅助／原生入口 `apps/desktop/host/src/git/entry/tests.rs` 第 73 行
- 辅助／原生入口 `apps/desktop/host/src/git/synchronization.rs` 第 317 行
- 辅助／原生入口 `apps/desktop/host/src/git/tests/integration.rs` 第 657 行
- 辅助／原生入口 `apps/desktop/host/src/managed_tilt/cancellation_tests.rs` 第 39、75 行
- 辅助／原生入口 `apps/desktop/host/src/native_preview/runtime.rs` 第 184 行
- 辅助／原生入口 `apps/desktop/host/src/native_preview/sessions/indicator_tests.rs` 第 216、284 行
- 辅助／原生入口 `apps/desktop/host/src/native_preview/sessions/tests.rs` 第 193 行
- 辅助／原生入口 `apps/desktop/host/src/preview_browser/tests.rs` 第 198 行
- 辅助／原生入口 `apps/desktop/host/src/preview_bundle/delivery/publication/tests.rs` 第 101、133 行
- 辅助／原生入口 `apps/desktop/host/src/process_observation/tests.rs` 第 107、151 行
- 辅助／原生入口 `apps/desktop/host/src/resource_owner/process.rs` 第 663 行
- 辅助／原生入口 `apps/desktop/host/src/resource_owner/process/os_process.rs` 第 115 行
- 辅助／原生入口 `apps/desktop/host/src/resource_owner/process/protocol.rs` 第 371 行
- 辅助／原生入口 `apps/desktop/host/src/response/native/admission_tests.rs` 第 156、170 行
- 辅助／原生入口 `apps/desktop/host/src/runtime_log/drain/tests.rs` 第 16、114 行
- 辅助／原生入口 `apps/desktop/host/src/workspace_tilt.rs` 第 489 行
- 辅助／原生入口 `apps/desktop/host/src/workspace_tilt/ownership.rs` 第 237、353 行
- 辅助／原生入口 `apps/desktop/host/src/workspace_tilt/shutdown.rs` 第 38、136、215、224 行
- 辅助／原生入口 `apps/desktop/host/src/workspace_worker.rs` 第 212 行
- 发布项目已发现 `apps/desktop/sidecars/acp/bridge.vitest.test.ts` 第 43 行
- 发布项目已发现 `apps/desktop/src/features/chat/autoRead.vitest.test.ts` 第 5 行
- 发布项目已发现 `apps/desktop/src/features/chat/presentation/markdownLatest.vitest.test.ts` 第 84 行
- 辅助／原生入口 `crates/sdable-core/src/authority/repository/busy_tests.rs` 第 15 行
- 辅助／原生入口 `crates/sdable-core/src/authority_storage/owner/tests.rs` 第 212、245 行
- 辅助／原生入口 `crates/sdable-core/src/project_storage/busy/tests.rs` 第 28 行
- 辅助／原生入口 `crates/sdable-core/src/session/sqlite/project/scoped_tests/busy_tests.rs` 第 65、156 行
- 辅助／原生入口 `quality/cases/contracts/native-directory-sequence.vitest.test.ts` 第 119、123 行
- 发布项目已发现 `quality/cases/contracts/work-round-coordinator.browser.vitest.test.tsx` 第 175 行
- 辅助／原生入口 `quality/cases/runtime/preview-tauri/provider-writer-lock.vitest.test.ts` 第 39 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/capabilities/tests.rs` 第 25、312 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/codex_cancellation_live_tests.rs` 第 107 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/codex_preparation_live_tests.rs` 第 78、141 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/host_failure_live_tests.rs` 第 100 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/lifecycle_live_tests.rs` 第 67 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/mcp_bridge_tests.rs` 第 45 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/mcp_request_isolation_live_tests.rs` 第 109、112、118、121 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/permission_live_tests.rs` 第 88 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/spec_impact_live_tests.rs` 第 201 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/user_input_tests.rs` 第 92、549 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/web_preview_live_tests.rs` 第 61 行
- 辅助／原生入口 `quality/cases/rust/desktop/agent_runtime/workspace_execution_live_tests.rs` 第 26、62 行
- 辅助／原生入口 `quality/cases/rust/desktop/commands/app_update_tests.rs` 第 112 行
- 辅助／原生入口 `quality/cases/rust/desktop/git/cleanup_integration_tests.rs` 第 106、178 行
- 辅助／原生入口 `quality/fixtures/browser-component.ts` 第 48 行
- 辅助／原生入口 `quality/fixtures/fake-cua-sdk.ts` 第 71 行
- 发布项目已发现 `tooling/build/src/prepare-local-delivery.vitest.test.ts` 第 151 行

### 浏览器、临时目录和清理边界

- 发布项目已发现 `apps/desktop/sidecars/acp/bridge.vitest.test.ts` 第 13、34、78、120 行
- 发布项目已发现 `apps/desktop/sidecars/npm/registry-operation.vitest.test.ts` 第 23 行
- 发布项目已发现 `packages/service-runtime/src/process-group.vitest.test.ts` 第 10 行
- 辅助／原生入口 `previews/tauri/scripts/stage-cua-sdk.vitest.test.ts` 第 26、60 行
- 发布项目已发现 `quality/cases/contracts/build-cache.vitest.test.ts` 第 10、31、49、89、117、142 行
- 发布项目已发现 `quality/cases/contracts/mcp-tool-annotations.vitest.test.ts` 第 13 行
- 辅助／原生入口 `quality/cases/contracts/native-channel-lifecycle.vitest.test.ts` 第 29、118 行
- 辅助／原生入口 `quality/cases/contracts/native-cua-agent.vitest.test.ts` 第 21 行
- 辅助／原生入口 `quality/cases/contracts/native-cua-official-loop.vitest.test.ts` 第 40 行
- 辅助／原生入口 `quality/cases/contracts/native-directory-sequence.vitest.test.ts` 第 33 行
- 发布项目已发现 `quality/cases/contracts/openspec-bundle.vitest.test.ts` 第 25 行
- 辅助／原生入口 `quality/cases/contracts/preview-runtime-resources.vitest.test.ts` 第 10、25 行
- 辅助／原生入口 `quality/cases/contracts/preview-startup.vitest.test.ts` 第 26、50 行
- 发布项目已发现 `quality/cases/contracts/projection-notification-recovery.browser.vitest.test.tsx` 第 58、162、216 行
- 发布项目已发现 `quality/cases/contracts/read-settlement.vitest.test.ts` 第 44、53、67、85 行
- 发布项目已发现 `quality/cases/contracts/stage-third-party-notices.vitest.test.ts` 第 24、59 行
- 辅助／原生入口 `quality/cases/contracts/tauri-application-identity.vitest.test.ts` 第 20 行
- 辅助／原生入口 `quality/cases/contracts/tauri-preview-window-management.vitest.test.ts` 第 22、139、170、195、219、246、271、286、308、326 行
- 发布项目已发现 `quality/cases/preview/agent-intents.vitest.test.ts` 第 145、146 行
- 发布项目已发现 `quality/cases/preview/appearance.vitest.test.ts` 第 440、514 行
- 发布项目已发现 `quality/cases/preview/chat-surface-interactions.vitest.test.ts` 第 110、112 行
- 辅助／原生入口 `quality/cases/preview/fixtures/builtAppServer.ts` 第 17 行
- 独立项目已发现 `quality/cases/runtime/packaged-browser.vitest.test.ts` 第 18 行
- 独立项目已发现 `quality/cases/runtime/packaged-integration.vitest.test.ts` 第 15 行
- 辅助／原生入口 `quality/cases/runtime/preview-tauri/error-diagnostics.vitest.test.ts` 第 19、152、168、183 行
- 辅助／原生入口 `quality/cases/runtime/preview-tauri/preview-agent-indicator.vitest.test.ts` 第 25 行
- 辅助／原生入口 `quality/cases/runtime/preview-tauri/provider-writer-lock.vitest.test.ts` 第 19 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/environment.vitest.test.ts` 第 82 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/host-cascade-exit.vitest.test.ts` 第 28 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/managed-json.vitest.test.ts` 第 14 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/native.vitest.test.ts` 第 40、68 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/operation.vitest.test.ts` 第 25 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/publication.vitest.test.ts` 第 9、20 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/shell.vitest.test.ts` 第 12、19 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/state.vitest.test.ts` 第 15 行
- 辅助／原生入口 `quality/cases/runtime/service-bundle/storage-maintenance.vitest.test.ts` 第 33 行
- 发布项目已发现 `quality/cases/scripts/build-frontend.vitest.test.ts` 第 33 行
- 发布项目已发现 `quality/cases/scripts/stage-cua-driver.vitest.test.ts` 第 12 行
- 发布项目已发现 `quality/cases/scripts/stage-tilt.vitest.test.ts` 第 16 行
- 发布项目已发现 `quality/cases/scripts/storage-distribution.vitest.test.ts` 第 14 行
- 发布项目已发现 `quality/cases/scripts/tilt-notices.vitest.test.ts` 第 14 行
- 发布项目已发现 `quality/cases/typescript/staging.vitest.test.ts` 第 10 行
- 辅助／原生入口 `quality/fixtures/generate-session-history.ts` 第 21 行
- 辅助／原生入口 `quality/fixtures/release-packaging.ts` 第 7 行
- 辅助／原生入口 `quality/fixtures/tilt-upstream.ts` 第 9 行
- 辅助／原生入口 `quality/fixtures/ui-test.ts` 第 25、30 行
- 发布项目已发现 `tooling/build/src/application-build-context.vitest.test.ts` 第 32、96、129 行
- 发布项目已发现 `tooling/build/src/connector-catalog.vitest.test.ts` 第 67、80、102 行
- 发布项目已发现 `tooling/build/src/prepare-local-delivery-registry.vitest.test.ts` 第 11 行
- 发布项目已发现 `tooling/build/src/prepare-local-delivery.vitest.test.ts` 第 29、95 行
- 独立项目已发现 `tooling/build/src/prepare-local-preview-delivery.vitest.test.ts` 第 19 行
