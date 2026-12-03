# 统一错误报告与诊断留存

状态：**Human 已于 2026-09-30 确认的 Proposed 修订，工程实现与验证完成**。默认所有新错误进入顶部消息，持久诊断额外保留。原生与真实 Provider 验收缺口见 coverage；不据此推广 Current 或宣称 Human Accept。

## 责任与根因

最早的错误边界在前端报告策略：它要求各操作 catch 主动通知，却把成功响应中的失败结果和后续执行事件都作为仅供详情读取的数据。Host 已正确区分受理与完成，无需改变 Preview stop 生命周期。

| 同根因分组 | 已核对的证据 | 修订责任 |
| --- | --- | --- |
| 已受理后的失败被漏报 | `preview_lifecycle::launch` 先发送 executionId，再执行并 observe_failure；`ManagedExecutionPreview.act` 仅 catch 通知，failed receipt 只进入 visibleError | 应用级结果观察者消费既有 ActionExecution；start/stop 使用同一规则，不在 Preview 页面补特判 |
| 读取与阻断被整体排除 | `useStoragePreparation`、`useProjectEntryErrors` 保留局部错误；原方案将 read catch 一律排除 | 命令/读取的新拒绝默认报告；必要的局部错误状态只负责恢复与留存 |
| 成功传输掩盖业务失败 | `test_project_startup` 返回 run；退出请求/结果包含 failures 和 diagnostics，准备快照含 blocked/error | 由所属结果适配器读取明确的业务失败字段，不递归扫描任意 JSON，也不把传输成功推断为业务成功 |
| 报告绑定当前页面 | ActionExecution 订阅按 selectedProject 过滤；队列错误订阅绑定当前 Session，关闭组件后无消费者 | 应用级报告生命周期覆盖当前窗口，页面继续维护自己的业务投影 |
| 前端错误入口不完整 | `WorkspaceErrorBoundary.componentDidCatch` 只写 console；`ErrorCopyButton` 丢弃复制异常，只保留失败标记 | 共用前端报告边界；保留原异常、手动复制和渲染恢复能力 |
| 关闭后可能重弹 | `errorToastManager` 当前只记活动 errorId，关闭即删除 | 展示 owner 保留当前应用运行期已观察的源身份；重复观察补充诊断，不把关闭当作发生新失败 |
| 旧回读误删新观察身份 | 本轮观察器交错到达用例复现：读取发起后受理的新 ID 不在旧列表中，被误当已删除 | 完整列表的移除范围只涵盖该次读取发起时已有的待观察 ID；后受理操作留给后续读取 |

## Spec 与复用检查

- Current `error-reporting`：修改 `Shared error presentation exposes basic identity before expansion`，完整保留三个既有 Scenario；复用源身份、原因树、复制、脱敏、处理失败与业务恢复边界。
- 修改同一个 active Change 的默认通知及持久诊断 Requirements；新增共享失败边界的 Scenario。与 `complete-structured-error-propagation`、`preserve-error-occurrence-identity` 保持一致：分类、传播和业务状态归原 owner。
- Current `preview-runtime` 的 Preview 释放及 `managed-execution` 的启动进度仍为既有事实；通知不会改变停止、Agent 静默等待、失败回执或重试条件。
- 直接复用 `errors.ts`、`ErrorProjection`、`ErrorCopyButton`、`executionFailure`、`executionReadMerge`、现有投影失效/可见性恢复与 Toast 出口。扩展报告职责，不创建第二份 Action/Turn/Preparation 状态或持久错误数据库。

## 默认报告的三个共享入口

| 入口 | 生产者与接入点 | 消费者与职责 |
| --- | --- | --- |
| 应用命令 facade | `src/lib/desktop.ts::invoke` 规范化后的 native rejection 与非零 envelope；直接调用 Tauri/plugin/browser 的共享 facade 需归入同样的最终结果边界 | 统一终端报告器默认发布后透传原失败；业务 catch 可留存/恢复，不再次创建通知。禁止在底层错误构造器、序列化或 `toAppResponseError` 中发布 |
| Host 结果观察 | 既有 ActionExecution progress、Session queue error、Preparation、Exit，以及 StartupTest/启动诊断的明确结果；应用根部订阅，不依赖当前页 | 领域适配器只提取该结果契约已有的失败；统一报告器决定消息生命周期。结果适配同时接入实时事件与有身份的恢复回读，禁止按组件名单决定通知 |
| 前端失败边界 | 复制、链接、输入提交校验等本地操作的共享执行封装；WorkspaceErrorBoundary；应用级 error/unhandledrejection | 默认报告原异常；已由命令/结果入口报告的同一源仅补充上下文。不替代错误边界的恢复视图，不通过 console 文本采集错误 |

终端报告器是前端呈现适配，不是新的 Core 实体。应用初始化在业务请求之前安装报告出口和必要订阅；早到错误不得因 Toast 组件尚未挂载丢失。共享 facade 通过这一呈现契约接入，避免反向依赖具体 React 页面。Base UI 继续拥有可见队列和 UI 消息 ID，业务 owner 继续拥有执行、数据与恢复。

实现落在 `src/lib/errorReporting.ts`、`applicationErrorResults.ts` 与 `applicationErrorReporting.ts`：报告器只保存当前运行期的呈现身份、早到错误和追加诊断；Toast 的 context manager 负责可见队列。`src/actions/executionErrorObserver.ts` 只维护观察修订及待回读的精确 executionId，以现有 `list_action_executions` 补足事件竞争和可见性恢复；`executionFailure.ts` 提到同一 actions 边界供观察与详情共同使用。

Agent 工具结果的现有直接 JSON、Provider envelope 与 MCP envelope 解码收敛到 `src/lib/agentToolResult.ts`。应用根部消费既有 `sdable-agent-turn-delta`；当前 Turn 命令的返回 transcript 只补读由 Host `visible_event_id` 绑定的本次 assistant event，其他历史消息不发布通知。显式失败 envelope 保留原始 errorId；普通 incomplete 状态、任意嵌套 error 字段和成功历史读取不推断成工具失败。历史加载本身的 `historyError` 独立报告。该路径没有新增 Host 事件、持久格式或 Provider 协议。

明确结果适配还覆盖 Preview/Verify 的 Action、StartupTest、Preparation、Exit、Update、批量停止的 failures、Accept progress、日志批次读取错误和启动诊断。复制、链接、原生窗口/plugin 调用、偏好存储、明确提交校验、渲染和未处理异常使用同一终端报告契约。旧通知 hook 和 manager 已删除；局部读取错误、草稿、失败回执和恢复控件继续归原 owner。

旧 `useErrorNotification` 调用按来源迁移：公共边界已接管的 native 失败删除组件级报告；真正的本地操作改用同一个报告契约。不得长期保留“旧逐组件通知 + 新默认通知”两套路径。

## 新失败、重复观察与历史

1. 新命令拒绝及本地操作失败默认通知。事件携带的新终态失败也默认通知，不要求已打开对应页面，也不要求先见到 active 事件。
2. 同一源 errorId 的响应、事件和回读共用一次呈现；未关闭时更新追加诊断，关闭后不因相同失败的后续观察自动重开。errorId 不变成 UI ID；新独立失败即使文字相同仍通知。
3. 旧载荷缺少 errorId 时保持原样。仅有明确的同一请求/执行/结果对象关联时，适配器可防止该观察被重复发布；这种关联不冒充源 errorId，也不合并独立失败。缺少关系时不得用消息、code 或路径猜测。
4. 初始历史列表建立读取基线，不批量弹出旧 Action/Turn 失败。当前正在打开、启动、准备或恢复的请求，即使首个结果已是 failed/blocked，也属于当前请求结果，须通知并留存。
5. 订阅先于新操作；即时完成的 receipt 精确回读补足事件竞争。可见性恢复沿既有 reconciliation 读取已知当前执行；只能报告该请求的新失败，不能把“最新失败记录”当作本次结果。完整列表只移除读取开始时已知且确已缺失的 ID，不清除读取途中才受理的身份。切页和关闭弹窗不停止当前运行的报告。
6. 同一次失败的重读不会新增消息；一个新的读取请求若真实失败并产生新的源错误，仍须报告。后台读取不因其“后台”属性获得静默豁免。
7. 普通取消/未提交输入约束不创造失败；一次明确提交被校验拒绝则通知，并可保留字段定位。已处理的正常控制流不从日志重新包装成失败。

展示记忆只负责当前应用运行期的通知幂等性，不回写业务记录，不保存跨重启的错误收件箱。纯历史渲染和错误格式化始终无通知副作用。

## 持久诊断的额外留存表

默认只需要顶部消息；以下场景继续保留已有现场。表中没有“禁止顶部通知”的条目。留存沿用原状态，不给所有调用方新增必须维护的 persistent 字段，也不把“持久”解释为新建持久通知存储。

| 需要留存的原因 | 所属现场与恢复入口 | 新失败时 |
| --- | --- | --- |
| 执行结果属于历史事实 | Action/Turn/StartupTest/Preview 执行详情、步骤与显式重试 | 顶部消息 + 原 receipt/详情 |
| 错误解释当前不可用状态 | Project/Change/Session 加载、日志读取、Agent 连接/投递恢复 | 顶部消息 + 当前失败/阻断原因及重试 |
| 需要停写、备份、恢复或退出决策 | 启动/存储准备、备份恢复、退出清理与未释放资源 | 顶部消息 + 原阻断/恢复对话框 |
| Human 需要定位并修正材料 | 明确提交失败后的字段、编辑草稿、原问题与答案 | 顶部消息 + 错误定位/输入，不重置草稿 |
| 错误展示或复制自身发生失败 | WorkspaceErrorBoundary、手动复制诊断 fallback | 顶部消息可用时发布 + 原恢复视图/可选文本 |

关闭消息不改变业务状态；业务成功按所属 owner 清除当前阻断，历史回执照常保留。读取恢复不自动清除已有消息；用户关闭或所属显式重试/成功可清除关联通知。

## 成熟模式与约束

TanStack Query 的 QueryCache / MutationCache 提供不依赖具体 observer 的全局错误回调，体现“共享执行 owner 报告、组件负责自身视图”的职责划分。[QueryCache](https://github.com/TanStack/query/blob/main/docs/reference/QueryCache.md)、[MutationCache](https://github.com/TanStack/query/blob/main/docs/framework/angular/reference/interfaces/MutationCacheConfig.md)。本次经 Context7 核对；仓库没有该依赖，而且 Tauri 事件、已受理执行及准备/退出快照不全是 query/mutation，故采用其责任约束而不迁移全仓状态框架。

现有 `@base-ui/react` 1.7.0 Toast 已支持应用级 manager，继续负责 UI 队列。原生 modal 的 inert 与裁切问题继续由现有共享 Portal 处理；全局错误策略不重新实现 Portal、Toast 调度或弹窗。[Toast](https://base-ui.com/react/components/toast)、[HTML inert](https://html.spec.whatwg.org/multipage/interaction.html#inert-subtrees)。

## 有限施工批次与文件所有权

1. **共享报告闭环**：通知 manager/报告契约、命令 facade、应用根部接线及其契约测试。先证明直接拒绝、非零 envelope、同源多投影、关闭后重复到达、无身份错误及成功/重试；Toast 视觉规则沿用。
2. **异步结果闭环**：应用级 Host 观察者、已有领域结果适配器和相关契约测试。先闭合 Preview start/stop 的受理后失败、快速失败、卸载、乱序/丢事件恢复，再覆盖同一 ActionExecution 路径及 StartupTest、准备、退出、队列。Agent Turn finished 事件本身没有诊断，须复用 Action/Turn 权威结果，不能由结束事件推断失败。
3. **调用方与留存收束**：删除已被公共入口接管的逐组件发布；审查剩余 local/plugin/browser 失败并接入其最近共享边界。按留存表保留必要状态与控件，普通操作旧内嵌错误入口删除；不得把保留 `ErrorProjection` 误当通知接入。
4. **整体验收**：全部新 Scenario 与既有视觉/身份/复制回归；OpenSpec、coverage、类型、样式、源码尺寸和构建；原生与真实 Agent 单列执行结果或具体阻塞。

按职责分配文件：报告层不写业务状态；领域适配器不创建第二错误身份；页面不注册全局重复报告器。公共契约先收敛，再迁移消费者；新增证据改变责任边界时先更新本方案。

## 防遗漏验收

- 不维护逐组件通知白名单。检查错误跨出的公共边界：invoke/native/plugin、业务失败结果、Host 事件、本地异步操作、渲染/未处理异常；每类用真实生产者—传输—实际消费者验证默认通知。
- 新增一个未写任何 toast 代码的调用方，其命令拒绝仍须弹出；新 ActionExecution kind 的 failed 结果同样走统一规则。
- 搜索既有 catch、错误 setter、ErrorProjection、失败状态和静默拒绝，逐项确认属于共享报告、保留诊断或正常控制流；不按错误字段名递归触发，也不扩展修复错误本身。
- 复制失败保留主错误并能手动复制；报告器不得自动递归报告自身失败或执行任何业务重试。
- 每批验证失败、成功、恢复与未重复执行；两项已知无关基线失败沿用 coverage 中的记录。旧测试通过不代替新增默认范围的验收。
