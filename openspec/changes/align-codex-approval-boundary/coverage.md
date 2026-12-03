# Scenario coverage 与验收计划

状态：实施覆盖记录。本文件映射 Proposed Scenario；Current Catalog 基线未推广，实际执行结果与证据边界见 verification.md。下表说明所需证据，不能单凭文件名宣称已验收。

下面表格中的 Requirement / Scenario 必须与本 Change delta 一致。P=协议/模块测试，H=Host 合约，B=浏览器生产组件，N=安装原生 App，A=真实 Codex Agent，S=存储相邻转换。N/A 只按下方实际执行记录计入，不将 fixture 当作原生证据。

| Spec | Requirement / Scenario | 最小证明与计划位置 |
| --- | --- | --- |
| agent-intent-configuration | Agent permission intent has one central meaning / Native automatic review leaves a permission request | P/H：原请求残余处理，明确 FullAccess 不代答。邻近 permission/tests |
| agent-intent-configuration | Agent permission intent has one central meaning / Provider has no native automatic reviewer | P/H：保留 Cursor/OpenCode 不支持拒绝 |
| agent-intent-configuration | Agent permission intent has one central meaning / Full access preserves a native Human decision | H/A：实际原生模式与仍要求 Human 的请求不被吞掉 |
| agent-connection | Provider permission mapping is negotiated before prompting / Configure a supported Provider mode | P/H/A：新建及恢复的 native mode、reviewer、sandbox 实际配置 |
| agent-connection | Provider permission mapping is negotiated before prompting / Provider omits rejects or downgrades a mode | P/H：失败发生在 prompt 前，不改选择 |
| agent-connection | Provider permission mapping is negotiated before prompting / Codex separates Human and automatic review | P/A：两模式实际配置区分，不能只检查环境变量 |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 / Provider 支持 Session resume；Provider 不支持 Session resume；Provider 请求 Permission；Provider 能力不完整 | 复用已有关联合约；Permission 分层由 P/H/A 证明，其余保留 delegate-conversation-history-to-agents 的覆盖边界 |
| agent-connection | 原生权限请求保留操作与可选决定 / Human 选择原生授权选项 | P/H/B/A：toolCall、reason、选项和 Turn/Session/strict 选择回到真实 optionId |
| agent-connection | 原生权限请求保留操作与可选决定 / 选项不存在或协议结构无效 | P/H：错误身份稳定，无自动允许、无未知选项回退 |
| agent-connection | 原生权限请求保留操作与可选决定 / 同一 Turn 有多个原生权限请求 | P/H/B：两个请求独立保存和回答，未知 kind 保留实际标签 |
| agent-connection | 权限等待不阻塞传输且由执行生命周期收束 / 等待时仍接收事件和关闭 | P/H：仿真 Provider 在请求后发通知、EOF；读循环继续且等待被清退 |
| agent-connection | 权限等待不阻塞传输且由执行生命周期收束 / 回答与停止或重复提交竞争 | H：一次接纳/交付，迟到、冲突、错误 Session/连接拒绝；按来源取消 |
| agent-connection | 权限等待不阻塞传输且由执行生命周期收束 / 回答持久化或回包失败 | H/S：落库失败无允许，已落库后传输失败保留事实和未知执行结果 |
| agent-connection | 权限等待不阻塞传输且由执行生命周期收束 / 重载或重启后查看审批 | H/B/N：UI 重载恢复活请求，Host 重启只读历史，不重发或续跑 |
| agent-connection | 自动审核拒绝仅通过已验证原生能力继续 / 拒绝与超时保持原始含义 | P/B/A：ApprovalReview 结构化结果；不猜自然语言，未观察到的 A 结果标未验 |
| agent-connection | 自动审核拒绝仅通过已验证原生能力继续 / 有或没有精确重试能力 | P/H/B；A 仅在能力成立时：无能力无伪入口，有能力限定原拒绝且仍原生审核 |
| agent-subagents | 子任务审批统一由父会话呈现并返回原执行 / 子任务请求 Human 许可 | H/B/N/A：父入口呈现子来源，原子 Session/Turn 收到原决定 |
| agent-subagents | 子任务审批统一由父会话呈现并返回原执行 / 多个子任务同时等待审批 | H/B/A：两个子请求及一个父请求，不串答、不影响其他子 |
| agent-subagents | 子任务审批统一由父会话呈现并返回原执行 / 审批时停止或离开页面 | H/B/N：导航保留、停止清退；父自身结束仍可处理活动子请求 |
| agent-subagents | 子任务审批统一由父会话呈现并返回原执行 / 子继承源 Turn 且授权不跨会话扩散 | H/A：继承原快照，Composer 之后改动及单子 Session grant 不扩散 |
| agent-tool-access | 交互响应验证穷尽已知种类与决定 / 新交互种类不能继承默认接纳 | 邻近 Rust exhaustive/契约与 TS 基础检查；Permission 不走 ElicitationResponse 默认分支 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / 全部保留的既有 Scenario | 复用其原覆盖并增加 Permission 同时在途的组合：问答仍只允许自身一个请求，返回不是权限决定 |
| agent-conversation-presentation | 有效权限请求在后台可发现且只在所属父入口回答 / 在 Projects 和会话中找到待审批 | H/B/N：所属项目行和父会话行计数，只读活索引、不预读其他项目、不抢焦点 |
| agent-conversation-presentation | 有效权限请求在后台可发现且只在所属父入口回答 / 面板显示真实操作与授权范围 | B/N：长命令、差异、网络、未知标签、键盘/主题；逐项匹配实际请求 |
| agent-conversation-presentation | 有效权限请求在后台可发现且只在所属父入口回答 / 请求失效或界面重载 | H/B/N：重读去重、清退；非当前 Session 不显示交叉请求或成功 |
| agent-conversation | 权限回答历史保留接纳语义且不能恢复授权 / 保存并回读精确 Human 决定 | H/S/N：已接纳请求/决定唯一、身份/范围保持，不冒充 Provider 执行成功 |
| agent-conversation | 权限回答历史保留接纳语义且不能恢复授权 / 升级旧标题与 action 记录 | S：真实旧格式、原 JSON/身份保持、范围未知；中间失败/重启/二次启动 |
| agent-conversation | 权限回答历史保留接纳语义且不能恢复授权 / Agent 回放历史权限内容 | P/H/N：历史无新 pending、无批准、无执行重放 |

## 实现测试责任

- 协议生产者与原始响应：扩展 ACP 相关 fixture/邻近权限测试，包含真实 JSON-RPC 往返；不冻结源码字符串或私有函数形状。
- Host：复用 delegation_controller_tests、交互 response/store 测试与权限 role 测试。新增单元测试放在 owner 附近；集成 fixture/runner 留 quality。
- UI：扩展 quality/cases/preview/subagent-interaction.spec.ts 与 Composer 测试；新的后台场景用真实投影边界 fixture，不另造审批组件实现。
- 存储：迁移登记 owner 邻近测试，实际来源 v17 和历史字段不变量；不得只测试新类型生成后再解析。
- Catalog：实现阶段纳入最小场景集，完整 Core/Host/前端构建仍从现有 Catalog 入口执行。Proposed 的覆盖计划不伪装为已绑定 Current。

## 原生与真实 Agent 最小验证顺序

1. 固定验证代码、App 与实际 connector 身份，创建临时工作区及可删除的外部测试目录/目标；不给真实生产数据制造权限挑战。
2. 主 Session 的请求批准：批准、拒绝、取消；确认真实原生操作及授予范围。
3. 两个受管子 Session 并发请求，父 Turn 可先结束；导航到其他会话/项目后仍发现，再回父入口逐个处理。
4. 帮我批准的原生自动审核路径；真实剩余请求、拒绝/超时只记录实际观察到的分支。可控 fixture 的覆盖不替代 Provider 证据。
5. 等待期间 Stop、Provider 退出、界面重载和 Host 重启；验证可取消、无旧请求复活、无盲目重发。
6. 新旧回答历史回读；角色额外权限拒绝单独验证，但不声称 Reviewer 原生材料隔离已验证。
7. 仅在原生 retry 能力核验通过时执行该验证，否则记录“不支持”，不使用提高权限或提示词绕过完成测试。

## 方案阶段文档检查

方案阶段仅完成结构检查；实施阶段使用以下真实测试与验证入口。此前选择器的 7/7 浏览器结果不计入本次权限语义证据。

## 同名 Requirement 保留的其他 Scenario

下列条目随完整 MODIFIED Requirement 保留；本 Change 不额外扩展其业务范围。

| Spec | Requirement / Scenario | 覆盖处理 |
| --- | --- | --- |
| agent-connection | 本地 Agent 接入统一 ACP Host 并按协议协商能力 / 协议版本不被支持 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-connection | Operation 决定对话连接复用与治理工具范围 / 进入新的执行 Operation | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-connection | Operation 决定对话连接复用与治理工具范围 / 同一 Operation 连续 Turn | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-connection | Operation 决定对话连接复用与治理工具范围 / 治理工具面随阶段变化 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-connection | 普通对话历史归 Provider 持有 / 首次启动存在旧 Session JSON | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-connection | 普通对话历史归 Provider 持有 / 旧 Session JSON 导入失败 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / Agent 在不同讨论场景发起选择 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / 自定义回答在选项列表原地输入 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / 简明选项不强制附属说明 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / 回答后在同一工具调用继续 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / 取消与停止 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / 无效回答与失败恢复 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |
| agent-tool-access | 通用用户输入工具向普通 Chat 提供选项交互 / Session 切换与界面恢复 | 保留既有 Current/相关 active Change 的同一场景覆盖；实现阶段确认共享交互与 ACP 改造未改变原语义，不重复增加同义测试。 |

## 实施覆盖索引

以下按同一责任边界归组，不新建与 Current 相冲突的 Catalog 场景基线。完整 Core/Host 套件由现有 core Definition 执行；独立 live 路径保留自己的环境准备。

| 边界 | 实际实现/测试入口 | 可证明与限制 |
| --- | --- | --- |
| 原生模式及角色 | ../../../src-tauri/src/agent_runtime/permission_tests.rs；protocol_tests.rs；providers/codex.rs | 模式协商失败、恢复后配置、残余请求原样回传及 Reviewer 拒绝。真实 Codex requestApproval 另由 live 证明；真实 autoReview/fullAccess 结果未凭 fixture 推断。 |
| 原请求与回包 | ../../../src-tauri/src/agents/permission.rs；../../../src-tauri/src/agent_runtime/acp_permission.rs及 controller_tests.rs | 相同 kind 的不同 optionId、非法/未知结构、非阻塞事件、多请求、EOF、Stop、迟到回答、回包失败与精确 MCP 准入。 |
| Host 持久回答 | ../../../src-tauri/src/agent_runtime/capabilities/interaction_permission_tests.rs | 决定先落库、存储失败可重试、重复/冲突响应、一次交付、系统取消无伪 Human 事实、投影清退。 |
| 受管子会话 | ../../../src-tauri/src/agent_runtime/delegation_controller_tests.rs | 父 UI 到原子 Session/Turn 路由、父结束与子活动、原身份 Stop、子详情无独立控制入口。 |
| 历史及迁移 | ../../../crates/sdable-core/src/storage_compatibility/sqlite/session_permission_history/tests.rs；project_layout_v6/tests.rs；../../../src-tauri/src/agent_runtime/capabilities/interaction_projection_tests.rs | 冻结 v17 来源、身份/JSON/锚点保留、失败无部分提交、重试/二次回读、旧记录明确范围未知且只读。 |
| 面板与后台发现 | ../../../quality/cases/preview/subagent-interaction.spec.ts；session-feedback.spec.ts；user-input.spec.ts | 生产组件原生选项、多个子来源、读取失败不保留旧可操作提示、返回父入口、重载无幽灵。已知旧表单失败单独记录。 |
| 自动审核展示 | ../../../quality/cases/preview/approval-review-presentation.spec.ts | 结构化 denied/timedOut/aborted、原生 rationale、无虚构精确重试按钮；只证明组件 fixture。 |
| 真实 Codex | ../../../quality/cases/rust/desktop/agent_runtime/permission_live_tests.rs | 使用真实 CLI/ACP，受控临时目标，一次允许、恢复会话后原生拒绝；测试响应器不是 Human Accept，也不是原生 App。 |
| 安装原生 App | ../../../quality/checks/verify-permissions-native.ts；../../../quality/cases/rust/desktop/native_preview/runtime/tests.rs | 独立 App、实际安装 connector、生产 IPC 与界面；是否完成以 verification.md 中实际结果为准。 |

历史 display 复核发现旧文本仍宣称 this operation only；原始文本保留，新的只读投影明确原生 option 与 grant scope 未知。Codex standalone permissions 的真实 rawInput.permissions 与 command additionalPermissions 均在同一权限面板显示，不猜授权范围。

## OpenCode 适配修订覆盖（2026-10-07）

以下为新增 Proposed 场景；协议、浏览器与真实 Provider 结果分别记录在 verification.md，未完成真实路径不得按 fixture 记为通过。

| Spec | Requirement / Scenario | 最小证明与证据位置 |
| --- | --- | --- |
| agent-connection | OpenCode 主 Agent 选择与权限意图分离 / 原生与插件提供默认 Agent | `quality/cases/rust/desktop/agent_runtime/opencode_adaptation_tests.rs`：生产 AcpHost 不发送 mode，模型照常设置；`opencode_live_tests.rs` 记录真实 OpenCode 两种环境 |
| agent-connection | OpenCode 主 Agent 选择与权限意图分离 / 恢复与后续 Turn 保留 Agent | 上述 Host fixture：同一 Provider Session 新建、续接和恢复；真实 OpenCode 原生与插件环境均通过同一 Session 的恢复及后续 Turn |
| agent-connection | OpenCode 主 Agent 选择与权限意图分离 / 原生权限决定独立于 Agent 选择 | 上述 Host fixture：原 optionId 或 cancelled，批准/拒绝结果；真实原生与插件环境均通过允许、拒绝、取消及对应文件结果 |
| agent-connection | OpenCode 主 Agent 选择与权限意图分离 / 显式配置无效时拒绝并可重试 | 上述 Host fixture：无效模型、无效推理强度与原生拒绝在 prompt 前失败，有效配置可重试 |
| agent-intent-configuration | Agent permission intent has one central meaning / OpenCode 只声明已实现的审批语义 | `apps/desktop/host/src/agent_runtime/permission_tests.rs` 与 `quality/cases/preview/composer-selectors.spec.ts`：仅 requestApproval，不支持已提交意图无启动；草稿沿用现有能力投影 |
