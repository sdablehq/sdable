# 验证记录

日期：2026-09-29。施工基线：`08cd7b83f9fe6c5203e71b73138eed3e5b2ac5a1`。在独立 managed worktree 施工；原工作区并发改动未纳入。下述 browser 测试使用真实生产组件与受控 Host 返回值，不等于修复后的安装版 Tauri 或 Human Accept。

## 根因与正式历史核验

- Human 最终澄清：原现场的正文存在，整块独立治理记录被渲染到顶端，视觉上像第一轮正文缺失。原生旧构建完整滚动核验也确认两轮正文均在。
- 目标正式 Session 两轮 Turn 均为 completed。精确 Provider 原始文件本次核对为 245 行；首轮有 7 条 commentary 与 1 条 final，次轮有 1 条 commentary 与 1 条 final。先前记录的 244 行、首轮 8 条 commentary 已更正。
- 实际安装 Codex app-server 的 thread/read（includeTurns）回读得到两轮及 73 / 9 个 item。两条 framed 用户输入与 Core 的 Session、Turn、user anchor、fingerprint 均匹配。首轮两次问答的 afterPartId 也与 Provider 的实际消息/工具身份精确匹配。
- 位置失真的责任链为：ReplayMessages 生成临时助手 ID → HistoryCache 重编号未验证身份 → 既有问答 assistantEventId 无法匹配；UI 又把全部独立治理记录置于普通对话之前。次轮工具返回的完整 Review 属于真实工具输出，不作为展示副本删除。
- 独立排查还证实历史读取竞态：stored_turn_result 可先返回 generation 1、notStarted、空 messages 与完整治理记录；旧 useAgentHistory.applyPage 增加请求 generation，使同路由待返回的完整读取失效。受控回归在改动前失败、修复后通过，但这不是已澄清原现场的根因。
- 本次只读核验未执行正式数据修复、修改历史绑定或生成新 Turn。恢复关联仅用于展示，不补写正文、不更改 Core 生命周期或 Human 权限。

## 本批恢复定位验证

本批在上一工程提交上继续施工。身份核验先作用于完整 Provider 快照，再由 HistoryCache 分页；未验证身份维持快照临时 ID。Core 原事实、Provider 正文及权限语义不变。旧版维护已保存的强锚点适用同一展示校验，不新增数据版本或维护步骤。

### 真实会话恢复

初次被动 ACP load 被现有 Provider 写入连接拒绝；Human 退出 SDable 后，同一读取成功。使用已安装连接器及从 Codex App package metadata 解析的运行时，仅执行 initialize 和 session/load，不执行 prompt、历史工具或许可响应。共取得 132 条更新：2 条 user chunk、11 条 assistant text chunk、42 条 thought chunk、40 条 tool call、34 条 tool update，其余为会话/命令通知。chunk 数不是独立消息数。

Core 通过 SQLite 只读连接生成一致备份，再复制到测试临时目录；私有会话 ID、备份、ACP JSONL 和正文均未进入仓库。正常 Provider load 追加一条 thread_settings_applied 元数据，原文件由 245 行变成 246 行，没有生成新 Turn 或用户输入；没有手工修补 Provider 文件或正式 Core 数据。

执行邻近 opt-in 审计 test，经生产 ReplayMessages → project_replayed_inputs → HistoryCache，得到 4 个主事件、2 个持久问答 Part 命中同一首轮助手，逐页回读与完整页一致。测试先编译发现，随后显式 --ignored 实际执行；不是仅登记。日志：.test-results/history-artifacts/private-acp-audit.log。

~~~sh
cargo test -p sdable-desktop agent_runtime::input_replay --lib -- --nocapture
cargo test -p sdable-desktop agent_runtime::session_controller::history::tests --lib -- --nocapture
cargo test -p sdable-desktop audit_private_acp_replay_against_core_part_anchors --lib -- --ignored --nocapture
~~~

前两组分别 8 / 8、7 / 7 通过（第二组另有 1 个显式 opt-in）；第三组 1 / 1 通过。实际运行复用了已构建 CARGO_TARGET_DIR；第三组通过 SDABLE_AUDIT_DB_BACKUP、SDABLE_AUDIT_ACP_UPDATES、SDABLE_AUDIT_PROJECT_ID、SDABLE_AUDIT_SESSION_ID、SDABLE_AUDIT_EXPECT_MATCHES 显式传入私有测试输入，不在文档固化私人路径。

新生产修法之前，持久 Part 经完整链路的回归曾失败：预期 Core assistant identity，实际为 provider-history:2:1；修改后相同测试通过。邻近用例同时覆盖跨 Turn 认领冲突、重复/缺失 Part、同 Core 助手映到多个 replay 事件、用户帧反证、默认及本地 plan ID、LegacyRendered 强锚点、非法输入无部分快照、失败重试和 Provider 切换。

### 界面、合约及静态检查

~~~sh
./node_modules/.bin/playwright test quality/cases/preview/session-feedback.spec.ts quality/cases/preview/agent-history.spec.ts quality/cases/preview/agent-history-refresh.spec.ts quality/cases/preview/subagent-detail.spec.ts --output=.test-results/governance-ui --reporter=line
./node_modules/.bin/playwright test quality/cases/preview/session-feedback.spec.ts --grep 'Settings Chat receives' --output=.test-results/governance-ui --reporter=line
./node_modules/.bin/playwright test quality/cases/preview/session-feedback.spec.ts --grep 'history without question metadata' --output=.test-results/governance-fallback --reporter=line
node --experimental-strip-types --test src/features/chat/interactionTimeline.test.ts quality/cases/contracts/chat-activity.test.ts quality/cases/contracts/chat-governance.test.ts quality/cases/contracts/definition-review.test.ts quality/cases/contracts/test-catalog.test.ts quality/cases/catalog/scenarios.test.mjs
~~~

浏览器组 22 / 22；补强即时回答断言后单项 1 / 1；末尾折叠视觉复验单项 1 / 1。后两项是复验，不合计为额外独立场景。Send 返回后的刷新仍挂起时，已持久问答已经在原 Part 位置可读；释放读取后仍唯一。不能将此即时展示证据替换成“读完后才出现”。

Node 合约 85 / 85 通过。新增纯投影单测位于源码附近并接入既有 chat-activity Catalog；从 App 浏览器编译排除 Node 单测，未新增依赖。覆盖未加载/合成/歧义锚点、早页补齐后的重投影、同文不同身份、缺失/不完整/不同 Review 与工具返回材料的保留。parts 存在时只比较真实显示的完整 text Part；仅聚合 content 完整或 Review 跨 Part 被拆开不足以删除独立副本。

已目视检查锚定回答、未定位记录的折叠和展开截图。首次加载、读取失败的可见 retry、分页、跨 Session 与子详情路径由上述浏览器组验证。App/Node TypeScript、source-size、style-contract、diff 检查通过；ProjectEntry 为 835 行，未触发 900 行结构门禁。OpenSpec 严格校验和 Current Catalog basis 检查通过，新增 Proposed Scenario 与本批测试逐项对应，未推广 Current。

真实 Agent 回放已执行；新的安装版原生 UI、发布与 Human Accept 未执行。浏览器组件截图和真实 Host 回放不能合称原生 App 验收。

## 上一批浏览器执行

以下命令在施工工作树执行，使用现有依赖；未安装或替换共享依赖。

```sh
./node_modules/.bin/playwright test quality/cases/preview/user-input.spec.ts quality/cases/preview/session-feedback.spec.ts quality/cases/preview/chat-turn-presentation.spec.ts quality/cases/preview/chat-surface-interactions.spec.ts --output=.test-results/feedback-final-ui --reporter=line
```

33 / 33 通过。包括明暗主题、完整边框、窄窗与短窗、键盘、自由回答、失败重试、取消、历史配对/字面正文以及未知顺序说明。后续 AgentHistoryStatus 的无效重复分支清理由下面的 session-feedback 复验覆盖。

```sh
./node_modules/.bin/playwright test quality/cases/preview/execution-content.spec.ts quality/cases/preview/execution-workspace.spec.ts quality/cases/preview/preview-lifecycle.spec.ts --grep 'completed chat cards|progress, chat|startup steps preserve|step selection survives' --output=.test-results/feedback-final-progress --reporter=line
./node_modules/.bin/playwright test quality/cases/preview/execution-content.spec.ts --output=.test-results/feedback-progress-visual --reporter=line
```

核心 4 / 4 通过；补齐 execution-content 夹具的真实卡片样式与品牌资源后，2 / 2 再次通过。完成态无灰色重复图、额外完成状态及空的状态行，依赖诊断、失败、Human 后续动作与耗时仍可读。

```sh
./node_modules/.bin/playwright test quality/cases/preview/execution-content.spec.ts quality/cases/preview/chat-capability-views.spec.ts quality/cases/preview/execution-workspace.spec.ts quality/cases/preview/preview-lifecycle.spec.ts quality/cases/preview/domain-content-appearance.spec.ts --output=.test-results/progress-artifacts --reporter=line
```

65 / 67 通过；两个失败在下节列出。该组的 domain-content-appearance 包括 default/custom、light/dark、360px 窄窗、对比度与焦点验证，均通过。该组先于折叠入口简化文案与空状态行收尾；最终进度代码由上面的 4 项及补齐样式后的 2 项复验。

```sh
./node_modules/.bin/playwright test quality/cases/preview/agent-history-refresh.spec.ts quality/cases/preview/agent-history.spec.ts quality/cases/preview/session-feedback.spec.ts quality/cases/preview/session-speed.spec.ts quality/cases/preview/session-execution-feedback.spec.ts quality/cases/preview/definition-confirmation.spec.ts --output=.test-results/feedback-final-history --reporter=line
```

33 / 36 通过；三个失败在下节列出。其中新增历史回归 11 / 11、既有历史回归 5 / 5、回答展示 5 / 5 和新 Session 路由选择 4 / 4 通过。覆盖 NotStarted 回执先到、读取失败与重试、旧/同代次快照、同代次 metadata、迟到失败、新快照期间的旧分页、首次绑定同批次、Session/Provider 切换与连续刷新。

## 修改前已存在的失败

在精确基线的独立工作树执行以下两个命令；核对 HEAD 与源码树，均与上述基线一致。未修改断言、跳过测试或改产品错误行为来制造全绿。

```sh
./node_modules/.bin/playwright test quality/cases/preview/chat-capability-views.spec.ts quality/cases/preview/execution-workspace.spec.ts --grep 'Definition stages, inline Capture|historical runtime errors do not spill' --output=.test-results/baseline --reporter=line
./node_modules/.bin/playwright test quality/cases/preview/definition-confirmation.spec.ts quality/cases/preview/session-execution-feedback.spec.ts --grep 'confirmation rejection is visible|idle admission publishes|revision refresh and failure' --output=.test-results/baseline-extra --reporter=line
```

分别 2 / 2、3 / 3 失败，与修改后的症状相同：

| 测试 | 同一基线失败 |
| --- | --- |
| chat-capability-views / Definition stages, inline Capture | 错误详情期望 `Error: Capture file is missing`，实际无 `Error:` 前缀 |
| execution-workspace / historical runtime errors | 预览区期望无 alert，实际有 1 个 |
| definition-confirmation / confirmation rejection | summary 期望纯错误文案，实际包含稳定错误码与诊断标识 |
| session-execution-feedback / idle admission | 夹具将 AppResponseError 转字符串后，期望包含原始 admission failed，实际为统一错误摘要 |
| session-execution-feedback / revision refresh and failure | 夹具期待的 detail alert 不存在 |

这些存量问题超出本轮根因与修改边界；完整组结果未标记为全绿，也没有放宽测试门禁。

## 合约、类型与规格

```sh
node --experimental-strip-types --test quality/cases/contracts/execution-startup-graph.test.ts quality/cases/contracts/chat-activity.test.ts quality/cases/contracts/chat-governance.test.ts quality/cases/contracts/chat-capability-views.test.ts quality/cases/contracts/test-catalog.test.ts quality/cases/catalog/scenarios.test.mjs
node --experimental-strip-types --test quality/cases/contracts/execution-read-merge.test.ts quality/cases/contracts/entity-read-projection.test.ts
./node_modules/.bin/tsc --noEmit -p tsconfig.app.json
./node_modules/.bin/tsc --noEmit -p tsconfig.node.json
node quality/checks/check-source-size.mjs
node quality/checks/check-style-contract.mjs
git diff --check
```

合约分别 72 / 72 与 16 / 16 通过。类型、源码行数、样式与 diff 检查通过；本次修改的历史行为文件为 258 / 672 行，locale 使用既有中央声明式目录例外。`src` 中 StepGraph、旧图形样式与重复折叠完成文案零命中。

使用仓库既有 OpenSpec CLI 执行 `validate <change> --strict --no-interactive`，refine-conversation-feedback、unify-domain-content-rendering、delegate-conversation-history-to-agents 均通过。Current Catalog 的完整文本 basis 检查通过；新增/修改的 Proposed Scenario 在各自 coverage 逐项对应实际测试。保留 Current、不升级为已成立能力。

## 视觉与验收边界

已查看 question-panel-light、question-panel-dark、governance-answer 和 completed-steps 的浏览器截图。问题面板保留主题细边框、编号选择及原响应语义；回答呈现为浅青色普通气泡，问题弱化单行、答案完整显示。没有引入没有生产能力的语音按钮。

安装版原生观察属于修复前证据；本批修复后的 Host 已通过真实 ACP 历史回放，UI 已通过浏览器组件回归。修复后的原生 App、新的真实 Agent Turn 和 Human Accept 尚未执行；代码提交不代表安装、合并、发布、Definition 确认或 Accept。

## 2026-09-30 合并到 init

合并前功能分支含 1e6dd4b5f 与 99bc0dd6e 两次提交；init 已先完成独立 Preview 配置合并。等该合并结束、暂存区与跟踪文件干净后，才执行本批 merge。保留既有未跟踪文件并核验 SHA-256 和权限未变，未将其纳入提交。

两处文档冲突仅涉及同一 delta 的新增 Requirement 和 coverage：同时保留 init 的轻量历史加载提示、本批治理事实定位规则及全部 Scenario；统一表补入已有的回执交错和未知位置问答两行。完整 Proposed 精确地址校验为 149 / 149，Current Catalog basis 无诊断。Current 未推广。

合并后实际执行：浏览器 63 / 63（user-input、session-feedback、agent-history、agent-history-refresh、subagent-detail、execution-content、preview-lifecycle、markdown-task-lists）；Node 合约 85 / 85（邻近 interactionTimeline、chat-activity、chat-governance、definition-review、test-catalog、scenarios）；Rust input_replay 8 / 8、history cache 7 / 7。私有真实 ACP 审计本轮为既有 opt-in ignored，前一批真实回放结果不冒充本轮重跑。

App 与 Node TypeScript、source-size、style-contract、三个相关 Change 的 OpenSpec strict 和 staged diff 检查通过。日志保存在 .test-results/conversation-merge-20260930/。本轮完成代码合并，不包含重新打包、安装或原生 Human Accept。
