# Scenario coverage

> 2026-10-18 MCP 衔接已按 [Current 工具结果](../../specs/agent-tool-access/spec.md)、[Current 错误报告](../../specs/error-reporting/spec.md)、[Current Ready](../../specs/ready-acceptance/spec.md)及 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)收敛。实际执行、保留失败及 Provider/原生未验证范围见本次实施记录；下文旧验证仍只覆盖原阶段，不代表本 Change 其余差量已推广或全部 Catalog 通过。

状态：**默认全局错误策略已实现，工程验证完成；安装版 WebView 与真实 Provider 验收待补**。下表记录已确认的 delta 及后续补充场景。记录区分直接执行的源码/Host 契约、真实 React 组件与模拟 Host 的浏览器回归，以及尚未执行的原生和真实 Agent 验收；不据工程提交推进 Current、Ready 或 Human Accept。

## 本修订的 Scenario 验证

| Proposed Scenario | 已执行的工程验证 |
| --- | --- |
| Structured failure appears in multiple surfaces | `structured-error-consumers` 通过默认读取通知与原诊断的源 envelope/复制检查；`error-projection` 验证 causes、handlingErrors、脱敏 |
| A failed step projects its execution failure | `error-projection` 的主错误匹配与独立步骤用例、`preview-lifecycle` 的失败步骤与流式进度通过；观察和详情共用 actions 下的 `executionFailure` |
| Text-only error has no supplied code | `global-error-notifications` 与 `errorReporting.test.ts` 通过纯文本无 code、不同无源 ID 失败不按文字合并的验证 |
| A caller has no local notification code | `application-error-boundaries` 调用真实 `invoke`，拒绝及非零 envelope 均通知且 catch 保留原诊断；`response-i18n` 实际调用验证成功解包、普通成功值不变、错误原样透传 |
| An admitted Preview operation later fails | `application-error-boundaries` 使用真实 ManagedExecutionPreview，start/stop 分别在受理后快速失败，精确回读通知且回执仍可查看；调用数证明未重放操作 |
| A current failure is recovered by exact observation | `executionErrorObserver.test.ts` 覆盖乱序、先读后受理、未先见 active 的 failed 与缺失记录；应用级浏览器用例在 Preview 卸载及丢事件后按原 executionId 回读，不替换成其他最新记录；旧回读晚到时保留读取途中才受理的新 ID |
| The first startup diagnostic read precedes a Host update | Host `preparation_diagnostics_are_readable_when_the_change_event_arrives` 覆盖替换、追加、清空及空追加；浏览器 `a startup diagnostic committed during the first read appears once` 通过首读在途、后续通知补读、同源重复观察及关闭后不重弹的验证 |
| A result carries a failure despite successful transport | `applicationErrorResults` 和浏览器用例覆盖 StartupTest、Preparation、Exit、Agent/Action；真实 `mcpToolResult` 编码器产生的失败经共用解码器保留源 ID，未打开 Session 的工具失败与当前 Turn 最终结果去重 |
| A new read or subscription fails | 应用级浏览器用例调用真实共享读取与订阅入口；同源重复与不同 ID 的相同文字分别验证；权限、StartupTest、设置读取回归保留重试 |
| A frontend operation or exception fails | 应用级浏览器用例执行实际提交校验、WorkspaceErrorBoundary、unhandledrejection；全局消息用例覆盖复制/链接；偏好存储单测保留原异常且不覆盖保存材料 |
| An error occurs inside a constrained panel or dialog | `global-error-notifications` 通过 390px 明暗主题、裁切父级和 HTML modal 的位置、复制、关闭、详情及焦点检查；已查看本次截图 |
| The initiating component closes during an operation | 全局消息用例通过实际 PlanConfirmationCard 卸载后拒绝；应用级 Preview/Agent 用例证明页面不存在时仍报告；队列订阅跨 Session 生效 |
| A failure precedes the visual outlet | 真实 `invoke` 先失败后挂载 ErrorNotifications；reporter 单测同时覆盖关闭与重新订阅，消息不丢、不重新执行 |
| Human dismisses and explicitly retries | 全局消息、Guide、权限和外观复制用例通过显式关闭/重试；成功不新增消息，新失败仍可报告，草稿保留 |
| One source failure is reported more than once | reporter、Action observer、MCP 及浏览器用例通过响应/事件/回读去重、追加诊断、关闭后同源不重弹；旧载荷只按确切请求或对象关联，不编造 errorId |
| Independent failures exceed the visible notification limit | 全局消息用例产生 5 条独立失败，最多 3 条可见，关闭后全部可达；操作仍只执行 5 次，焦点和草稿保留 |
| Background refresh follows a reported failure | 全局消息、Guide、队列、权限与设置目录用例验证刷新、成功、导航和卸载不自动清除通知，用户显式关闭可移除消息 |
| Human reopens historical or blocked work | Action observer 初始历史基线、Preview 历史回执、成功读取 Agent transcript 和全局历史诊断用例通过，不把旧记录宣布为新失败 |
| A current blocked request is first observed through a snapshot | Preparation 首读 blocked 立即报告；同 request 重读/关闭及旧修订快照不重弹、不覆盖新的观察；启动诊断保留原现场 |
| A new failure occurs while a diagnostic remains visible | 更新面板的轮询诊断与新命令失败、StartupTest、读取和复制失败通过同源合并或独立新增，原现场仍可复制和恢复 |
| Diagnostic copying fails and Human recovers | ErrorCopyButton 的真实 clipboard 拒绝产生独立消息，原诊断保留可选文本和重试；恢复后成功复制，不自动复制或递归通知 |

## 本修订的执行记录

- 共享报告、Action 观察、明确结果适配、MCP 编解码、偏好存储及相关旧路径的 Node 批次：87/87 通过，日志 `.test-results/global-error-default-contracts.log`。独立 Catalog/项目读取/Agent 入口/引导批次：26/26 通过，日志 `.test-results/global-error-default-catalog.log`。
- Catalog 注册新邻近单测后，Catalog、实际响应解包、About、外观与存储的最终批次 32/32 通过，日志 `.test-results/global-error-default-final-contracts-corrected.log`。前一批次 30/32 的原始失败保留于 `global-error-default-final-contracts.log`：旧静态断言分别要求裸 `getVersion()` 和单行 `throw new AppResponseError`。前者适配到共享执行封装，后者改为真实 invoke 的成功/失败契约，不修改错误行为来满足源码形状。
- `cargo test -p sdable-desktop --lib module_error_ -- --nocapture`：5/5 通过，日志 `.test-results/global-error-default-host.log`；覆盖真实模块错误生产、native response、Action receipt、持久化回读及次生 observation failure 保留主错误。这是 Host 单测，不是安装版运行。
- 初始全局消息/Preview 浏览器批次 30/30 通过；新增应用边界用例早期有一个 fixture JSX 错误，修正后 8/8 通过。补入 Agent 工具用例后的 `application-error-boundaries.spec.ts` 9/9 全部通过，位于后述最终消费者批次。
- 最终观察器审查以可执行用例复现“旧完整列表误删读取途中受理的新 ID”，修复前 4/5，日志 `.test-results/global-error-default-observation-race-before.log`。移除范围绑定到本次读取开始时已知的 ID 后，报告器/结果/观察器/会话批次 30/30 通过；应用边界增加该交错到达用例后 **10/10 通过**，日志分别为 `global-error-default-observation-race-after.log`、`global-error-default-application-final.log`。既有成功、取消、缺失、乱序、历史与恢复用例均保留。
- 扩展消费者批次最初 138/150 通过，原始报告保留于 `.test-results/global-error-default-consumers`。按本次 Spec 更新旧的成功自动清除断言、同源诊断顺序及选择器，并补齐 Guide/队列 fixture 的应用订阅；Agent 安装 fixture 保留源 adapter 诊断。随后 105/108 通过，报告及日志为 `.test-results/global-error-default-consumers-corrected` 和同名 `.log`。
- 该 108 项中的两项通知交互适配已完成：外观测试显式等待旧通知退出动画，Guide 在成功后显式关闭保留通知再操作其下方按钮。最终全局消息、Preview 及这两项回归 **32/32 通过**，日志 `.test-results/global-error-default-final.log`。没有跳过失败用例或更改无关业务断言；第三项无关失败见下节。
- `tsc -b`、`tsc -p tsconfig.app.json --noUnusedLocals --noUnusedParameters --noEmit`、style policy、quality boundary、source size 和 `build-frontend.mjs` 均通过。严格未使用检查曾发现已迁移页面遗留的一个 formatter import，删除后通过。回读竞态修复后再次通过严格类型与生产构建，最终日志为 `.test-results/global-error-default-build-final.log`。
- OpenSpec strict 校验通过。20 个 delta Scenario 与本表逐项对应，3 个继承 Scenario 保留；Catalog Current basis 校验通过，未把 Proposed 当成已成立的 Current。四个报告/结果邻近单测接入既有 `module-errors` Definition，存储邻近单测接入 `about-settings`；浏览器文件仍由 Playwright 自动发现。旧通知 hook/manager 及测试 mock 引用已删除，业务错误格式化没有通知副作用。
- 已查看本次明暗主题窄屏截图：`global-error-default-final` 下的 `global-error-light.png`、`global-error-dark.png`。浏览器的 HTML modal 证据不等于安装版 WebView 验收。

### 本轮保留的无关失败

`appearance.spec.ts` 的 `approval, think tools, reasoning and unknown tools keep their own visible facts` 仍期待中文审批活动主标题为 `Guardian Review`，实际为 `自动审批`。负责该标题的 `activityPresentation.ts`、`AssistantActivity.tsx`、中文 locale，以及该测试的对应断言与本轮起点相同；本轮只改该测试文件中另一项错误通知/复制用例。原始失败保留在上述两次消费者报告中，未修改审批映射或放宽断言。它不阻断默认通知的 Scenario 验证。

此前记录的 `change-operation-isolation` 与 `session-execution-feedback` 两项问题没有重复调查或修改；下方保留原始位置与证据。

### 原生与真实 Agent 验收缺口

本轮重新检查 `SDABLE_NATIVE_CUA_SOCKET` 仍未配置。既有 `quality/checks/verify-change-history-native.mjs` 要求 Host-owned Cua socket 才能执行隔离安装包与真实 Codex ACP 回合，因此没有执行安装版 WebView 或真实外部 Provider 验收。当前闭合的 Agent 证据是生产 MCP 编码器契约、Host 错误契约，以及真实 React/应用报告器配合模拟 Host 结果的浏览器运行；这些证据不替代上述两项验收。

## 前一版本的工程证据

以下记录属于此前 Human 确认的“即时操作通知、历史诊断保留”范围及实现 commit `3e703d3f`，当时的 11 个 Scenario 名称原样保留。后续已确认 Preview 受理后失败未进入通知；该遗漏不能由以下通过结果否认。安装版 WebView 与真实 Provider 的缺口仍保留，未推广 Current，也未宣称 Human Accept。

| Proposed Scenario | 已执行的验证 |
| --- | --- |
| Structured failure appears in multiple surfaces | `structured-error-consumers.spec.ts` 通过：读取诊断与全局通知复制相同源 envelope；`error-projection.test.ts` 保留 causes、handlingErrors 和脱敏 |
| A failed step projects its execution failure | `error-projection.test.ts` matching primary receipt 用例、`preview-lifecycle.spec.ts` fast failure / streamed steps 用例通过 |
| Text-only error has no supplied code | `global-error-notifications.spec.ts` source identity 用例通过：纯文本不产生 code，相同文本的两次失败各自保留 |
| An operation fails inside a constrained panel or dialog | 专项 light/dark 和 native modal 用例通过：390px、父级裁切/transform、顶部位置、焦点、复制/关闭控件、弹窗内诊断交互 |
| The initiating component closes during an operation | 专项 actual operations 用例通过：真实 PlanConfirmationCard 卸载后延迟拒绝仍显示；Guide、Definition 和自定义 Agent 的关闭/取消/重开保留已发布消息，关闭无重发 |
| Human dismisses and explicitly retries | 专项 actual operations / Agent question submission、Guide、Definition 和 Agent connection 回归通过：关闭、再次失败、成功、输入保留与原命令身份 |
| One source failure is reported more than once | 专项 source identity 用例通过：同一 errorId 单条显示，附加诊断可复制；新 ID 与无 ID 失败保持独立 |
| Independent failures exceed the visible notification limit | 专项 independent failures 用例通过：5 次独立失败只显示 3 条，逐次关闭后 5 条均可查看，调用数保持 5，输入焦点与草稿保留 |
| Background refresh follows a reported failure | 专项 navigation 与队列刷新用例通过：切换路由、卸载/重挂源组件、反复开关历史详情后仍只有原消息；Bundle 与权限刷新回归不清除消息，显式重试可清除 |
| Human reopens historical or blocked work | 专项 history、Preview 历史失败重开、startup status read、settings startup 与 queue uncertain 用例通过：原诊断和恢复控件仍在现场，不因重开发布通知 |
| A new operation fails while a diagnostic remains visible | 专项 clipboard fallback / startup actions / Markdown link、实际 UserInputPanel / PlanConfirmationCard、Session queue / submission / Node folder 用例通过：新操作用统一出口，历史诊断不变 |

### 前一版本执行结果

下列均为本次直接执行的工程检查，未据此创建正式 Run、推进 Current、声明 Ready 或 Human Accept。浏览器用例调用实际 React 组件与操作函数，Host/Provider 回包由 fixture 提供。

#### 方案确认后的补齐与最终核对

- `global-error-notifications.spec.ts`：11/11 通过，结果目录 `.test-results/global-error-approved`；补齐超过显示上限后的可达性，以及已发布消息经历路由切换、历史重开与源组件重挂的场景。
- 对本次所有通知报告者的清除调用逐一审查，发现 Guide、Definition、自定义 Agent 编辑开关与 Project 选择仍保留局部重置语义；已统一删除呈现切换触发的通知清除，Project 读取恢复归原 owner。Guide 修复前的失败 trace 保留在 `.test-results/global-error-reset-before`。
- `guide-inline`、`definition-revision`、`agent-connection-layers`、`agent-connection-notice`、`settings-agent-catalog`：最终批次先得 41 通过、1 项新 fixture 定位失败；Guide、Definition、Agent 连接的实际失败/关闭/恢复均通过。自定义 Agent fixture 的关闭操作与同名 Toast 定位在后续批次修正并通过。
- `settings-agent-catalog`、`settings-dependencies`、`settings-closeout`、`workspace-settings`、`agent-intents`、`app-update`、`native-preview-permissions`：66 项中 64 通过，2 项 fixture 断言修正后目标重跑 2/2 通过，目录分别为 `.test-results/global-error-settings-final` 与 `.test-results/global-error-settings-corrected`。修正分别区分真实设置弹窗和同名 Toast，并等待旧消息退出动画完成；未放宽业务断言。新操作消息与持久更新诊断分别复制并保留同一个源 errorId，权限请求失败与读取失败的展示边界分别验证。
- 最终 `openspec validate global-operation-error-messages --strict` 通过；`session-feedback`、`agent-connection-entry`、`setup-guide`、`project-entry-errors`、`test-catalog` 五个合约文件 34/34 通过。最终类型、样式、源码尺寸与生产构建均通过。

#### 已有消费者回归

- `node node_modules/@playwright/test/cli.js test global-error-notifications.spec.ts preview-lifecycle.spec.ts guide-inline.spec.ts --workers=2 --reporter=line --output=.test-results/global-error-final`：31/31 通过，其中全局消息专项 9 项。
- Agent connection layers / notice、Definition revision、structured error consumers、subagent interaction：38/38 通过；同批 Guide 的旧局部消息断言在迁移后更新，上述最终 31 项已含其 3 项回归。
- `input-focus.spec.ts`：5/5 通过；`appearance.spec.ts` 的 storage read recovery / clipboard failure 目标用例通过，复制拒绝的原始 cause 保留且成功重试清除通知。
- `node node_modules/@playwright/test/cli.js test session-message-queue.spec.ts session-execution-feedback.spec.ts settings-startup.spec.ts --workers=2 --reporter=line --output=.test-results/global-error-queue-settings-final`：24 通过、1 项既有 fixture 失败，见下文；新消息入口、队列刷新后消息保留、显式重试和设置目录操作均通过。
- `node --test` 执行 `error-projection`、`project-entry-errors`、`response-i18n`、`session-feedback`、`agent-input-selection`、`preview-lifecycle`、`test-catalog` 七个合约文件：46/46 通过。
- `session-message-queue.test.ts`、`settings-startup.test.ts`：7/7 通过。
- `node node_modules/typescript/bin/tsc -b`、`node scripts/build-frontend.mjs`、`check-style-contract.mjs`、`check-source-size.mjs` 均通过。
- `test-catalog.test.ts` 证明 Current Scenario basis 与 Catalog 一致。最终 Proposed 的 11 个 Scenario 逐项映射于上表；逐项核对确认 3 个继承 Scenario 均保留，仅按已确认 delta 将跨展示场景的入口改为 operation notification，另两个保持原文。新浏览器文件由既有 `preview-browser` Definition 的 Playwright 配置自动发现。
- 已查看明暗主题的窄屏截图；未执行已安装 Tauri WebView、真实外部 Provider 或 Human 验收。浏览器里的原生 HTML dialog 不等于原生 App 证据。

### 前一版本记录的既有失败

1. `quality/cases/contracts/change-operation-isolation.test.ts` 的 `resume and acceptance semantic preflights share the verified Attempt basis` 仍期待 `semantic_fingerprint` 后紧接 `selected_principles`，但 Rust 当前调用包含 `frozen.principle_keys`。已核对该测试及 `src-tauri/src/commands/execution_and_acceptance.rs` 与任务初始 HEAD 相同；未修改 Rust 或放宽断言。该失败不涉及通知出口、错误载荷或前端恢复路径。
2. `quality/cases/preview/session-execution-feedback.spec.ts` 的 `revision refresh and failure preserve detail DOM; switching identity hides it` fixture 原已用 `<span>{detail.error}</span>` 直接渲染 `AppResponseError`。trace 记录 `Objects are not valid as a React child (found: [object Error])`；同一 fixture 还缺少事件 mock 的 `transformCallback`。`useChangeProjection.ts` 及该读取展示表达式与任务初始 HEAD 一致。本次仅为此文件中的提交失败场景接入应用出口，未修复其读取 fixture。相同生产读取组件在 `structured-error-consumers.spec.ts` 使用真实 `ErrorProjection` 的失败/重试回归通过。

保留以上失败结果，未跳过用例或调整无关断言。

### 前一版本的原生与真实 Agent 边界

当前会话位于 macOS，Preview Provider 已暂存，但 `SDABLE_NATIVE_CUA_SOCKET` 未配置，也没有可用的 Host-owned Cua socket。仓库既有隔离原生验收入口 `quality/checks/verify-change-history-native.mjs` 明确要求该 socket，并通过 `native-packaged-app.mjs` 构建隔离身份的安装包；本次没有该入口所需的会话连接，因此未执行安装版 WebView 或真实外部 Provider 回合。

真实 React 的 Agent 问答、方案确认、连接、失败重试和草稿保留已在浏览器执行；它们的 Host/Provider 仍由 fixture 提供，不能代替安装版、真实 Agent 或 Human 验收。上述两项保留为独立验收缺口，不据工程 commit 推广 Current。

## 2026-10-01 Preview 一次性投递收束

| delta Scenario | 实现与验证边界 |
| --- | --- |
| Preview reopens after an application restart | `application-error-boundaries.spec.ts` 在新页面读取历史失败、卸载/重挂载及重新加载；`execution-workspace.spec.ts` 检查 Service/Preview 历史错误不进入画面。浏览器 reload 只证明新前端实例，不冒充原生 Host 重启。 |
| Preview failure delivery has no component callback path | 使用生产 `installApplicationErrorReporting`、`invoke` 与 `ManagedExecutionPreview` 覆盖拒绝、已接纳后失败、事件缺口、离开视图、关闭通知和显式新重试；扫描移除 Preview error/onError 状态链。 |

历史 execution、步骤和恢复入口仍由已有领域事实投影；本批不推广 Current，不把通知交付视为业务恢复或 Human Accept。

合入 init 的隔离候选在 2026-10-01 执行上述三个 Playwright 文件，60/60 通过（38.2 秒）。它们使用生产应用报告入口与 Tauri API 的测试边界，证明浏览器中的通知行为；未执行安装版 Host 重启或真实 Agent 验收。日志为本地 .test-results/init-consolidation/browser.log。

### 用户明确保留的关联冲突

2026-10-01，用户对截图删除后的过期读取失败选择“仅记录，保留现状”。现有 `src/lib/desktop.ts::invoke` 在 `read_preview_capture` 拒绝时先投递通知，调用方随后识别截图已删除也无法撤销该次投递；Current `preview-runtime` 的“删除截图时按需读取仍在进行”要求忽略已删除截图的过期读取失败。本批不调整这个读取/通知边界。

`preview-capture-deletion.spec.ts` 仍使用旧局部错误状态夹具，未迁移为应用级通知验收，不能作为本批全局通知行为通过的证据。该冲突与本批新回归集分开保留，不改断言、跳过用例或宣称已修复。

既有 entity-read-projection.test.ts 的投影 fixture 缺少 actionExecutions，与已合入的应用观察器契约不一致；此前定向运行已失败。本次候选未修改该测试、观察器或投影实现，未将其计为通过，也不追加修复。

## Warning 分级

| Scenario | 验证 |
| --- | --- |
| Optional Agent catalog discovery degrades only its capability | 浏览器 `draft preserves input while Settings owns Agent discovery failure and retry`，Host 日志 `scoped_report_keeps_component_when_projected_from_the_current_log` |
| Recoverable required work is still an Error | 浏览器 `model discovery is one warning while required project preparation remains an error`；应用结果适配的更新检查与安装分级测试 |
| Warning and Error share the notification queue | 同一浏览器用例以命令回复、诊断事件和快照重复观察同一故障，验证只出现一个 Warning，独立的 Error 可继续保留 |

2026-11-11 执行结果：前端报告与结果适配 25/25，Host 诊断发布和日志回读 3/3，Agent Settings 聚焦浏览器 1/1。全局 Toast 浏览器套件 13/14，失败为旧的 Preview 在途列表补读次数断言，未修改的 Git 基线同样得到 1 次、断言要求至少 2 次。保留原断言。TypeScript、两个 Change strict 校验、Scenario coverage 和差异格式检查通过。浏览器使用模拟 IPC，原生桌面真实 OpenCode 503 恢复未执行。


## 启动诊断发布时序

2026-11-11 执行结果：Host 启动、应用准备和任务诊断聚焦测试 19/19 通过，包含通知回调中立即读取新快照。默认 Host 测试编译遇到磁盘空间不足，使用仅关闭 sdable-core 和 sdable-desktop 调试信息的测试配置重跑。浏览器诊断与 Toast 回归 3/3，Project 打开回归 21/21，前端错误报告测试 25/25。TypeScript、OpenSpec strict 和 Scenario coverage 通过。浏览器使用模拟 IPC，未执行安装版 WebView 验证。
