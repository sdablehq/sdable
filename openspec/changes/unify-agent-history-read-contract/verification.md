# Verification

状态：实施中，2026-11-05。记录提案文档、能力探测与受控实现验证；不代表真实 Provider 全链路、连接器交付、原生 UI 或 Human Accept。

## Baseline

- 工作区开始时 `git status --short` 无文件改动。
- `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate --specs --strict --json --no-interactive`：44/44 Current Spec 通过，0 失败；已有长 Requirement 的 INFO 提示保留。
- 经 `loadCatalog`、`validateCatalog`、`inspectCurrentScenarios` 与 `scenarioSetDigest` 实际读取：3087 个 Current Scenario、65 个 Test Definition、2 个测试集、1699 项 needsMaintenance。
- Current Scenario 文本摘要：`90607383a940bb5b893ff134fd95aae02ac9e6a2574d41868b2607b356642483`。
- 1699 项待维护是本次修改前已有目录事实，本任务不扩展调查或修复；不能据此宣称全量行为覆盖通过。

## Document Checks

- `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate unify-agent-history-read-contract --strict --json --no-interactive`：exit 0，1/1 通过，无 issue。
- 修改后再次执行 Current strict：exit 0，44/44 通过、0 失败；只有既有 INFO 提示。
- 使用既有 `loadCatalog` / `validateCatalog` / `inspectCurrentScenarios` / `scenarioSetDigest` 再次核对：3087 Scenario、65 Definition、2 个测试集、1699 项 needsMaintenance，与修改前完全一致；Current 文本摘要不变。
- 一次性只读文档检查：8 个新文件、3 个同期对齐文件；23/23 Proposed Scenario 与 coverage 表精确一一对应；3 个 MODIFIED Requirement 保留全部 6 个 Current Scenario；18 个相对链接可解析；元数据 schema/created、换行及个人绝对路径检查通过。该检查不是产品测试。
- `git diff --check`：通过；提交前另审查 staged diff，仅包含本 Change 及重叠读取条款对齐。

## Existing Related-Change Failure

`node apps/desktop/.runtime/openspec/package/bin/openspec.js validate delegate-conversation-history-to-agents --strict --json --no-interactive` 返回 exit 1。以下 7 个缺失 Scenario 的校验 issue 在本次修改前已存在：

| 位置 | MODIFIED Requirement | 缺少的 Current Scenario |
| --- | --- | --- |
| agent-activity-presentation/spec.md | Provider activity retains its observed identity through the shared Turn | 原生失败与缺少终态分别保留 |
| agent-connection/spec.md | 浏览会话仅恢复 Agent 历史 | 回收通知不反向预热会话；有缓存的会话返回前台；轮次刷新不扩大历史恢复范围 |
| agent-connection/spec.md | 本地 Agent 通过能力协商后的统一 ACP Host 连接 | 闲置回收后恢复原会话 |
| agent-conversation/spec.md | 消息来源独立于行为类型持久化 | 普通交互接续不构成新的授权 |
| agent-conversation/spec.md | Session 独立拥有普通消息队列 | Turn 失败后继续队列；派发准入失败与重试 |
| agent-conversation-presentation/spec.md | 问答历史保留明确配对并直接呈现 | 迟答通过接续位置进入对话；原位置与接续位置共同可见；关联不可证明时不隐藏必要回答；回答位置来自原请求而非回答时现场 |
| agent-tool-access/spec.md | Host 能力目录由当前执行入口派生 | 两个发现入口表达同一效果；按名称读取所需工具契约；已获得契约的 Agent 直接调用；组解析结果与实际工具入口一致 |

最小基线核对已实际执行：在独立临时目录以 `git ls-tree` / `git show HEAD:<path>` 取修改前该 Change 原文，使用相同 CLI、strict 参数和未改变的 Current 运行，再将 issues 完整数组与工作区结果逐项比较；基线同样 exit 1，7 个 issue 完全相同，比较检查 exit 0。临时目录已删除，未修改或跳过验证器。

这些既有缺口不由本次读取条款对齐引入，不阻止新提案的文档交付；它们仍阻止该旧 Change 自身通过 strict/正式归档。本任务不补修、不刷新其历史证据，也不把该失败改记通过。后续若需要旧 Change 正式收口，应另行获得处理范围。


## Claude Capability Probe

以下结果来自 2026-11-05 的本机只读握手与隔离临时安装，不安装到 Sdable 生产连接器目录，也不代表公开发布：

- 本机已安装官方 `@agentclientprotocol/claude-agent-acp@0.79.0`，实际 ACP `initialize` 声明 `loadSession`、`resume`、`list`、`close`、`fork`、`delete`、`subagents`、图片和 MCP，没有消息分页扩展。
- 隔离安装官方 `0.100.0` 后，ACP v1 握手声明同一组核心能力，新增 `systemPrompt`，并声明 `sessionFailure`、`nativeSubagentSessions`、`asyncTasks`、`customInstructions`、`recommendedValue`、`diffPatch`、`planFile`、`backgroundSubagents` 等扩展。v2 握手也成功，声明 session baseline、providers、auth 与相应 session capabilities。
- 官方 `0.100.0` 的 `session/load` 仍通过一次 `getSessionMessages(sessionId)` 读取完整 transcript 后在响应前回放 update；没有 Host 可协商的消息分页方法。
- SDK `0.3.274` 与本机；隔离安装的 `0.3.316` 的 `getSessionMessages(limit, offset)` 都先 `SessionStore.load()` 完整记录，再在内存投影中切片。对一条 7.3 MB、1797 条消息的真实 transcript，独立进程的 `limit=1`、`offset=1796&limit=1` 与全量读取分别耗时 48.74 ms、50.24 ms、50.49 ms；该数值只证明本机固定读取路径量级，不作性能承诺。
- 对 20,963、58,317、66,272 bytes 的三条真实 transcript 执行 ACP v1 `session/load`，均成功且只发送 `initialize` 与 `session/load`，没有 `session/prompt`、权限请求或工具执行。最大样本回放 19 个 update（1 user、5 reasoning、6 tool、6 tool update、1 assistant），保留 7 个 message identity 和 6 个 tool-call identity，耗时 2348.71 ms。
- 结论：Claude 当前可以完整纳入为明确 `FullReplay`；不能把 SDK `limit/offset` 或现有 `session/load` 宣称为分页或 Agent 侧有界 I/O。分页仍需官方上游交付新契约。

## Implementation Verification

- `native_history` 公共契约升级为 `history-read v2`；单纯 Codex 身份判断已删除，旧 `_sdable/read-page`/`readPage v1` 只保留为负向断言，不再授权生产读取。
- Codex Host 在唯一 Provider 能力扩展点宣告完整 `history-read v2`；连接器只接受带正确分页方法和精确 Turn 版本的完整声明。Host 协议测试确认新能力在场且旧 `readPage` 已移除。
- Codex 连接器重建实际通过：TypeScript source-patch 类型检查、9 个文件 56 项测试、7 个文件 37 项上游连接器测试全部通过，并生成新的连接器制品。
- Host build-context `cargo check --locked --offline -p sdable-desktop --lib --tests` 通过。
- 48 项定向 Rust 测试实际通过：Native History、重启投影与 Codex v2 协商 6 项；Claude 完整回放与 ACP 恢复边界 8 项；HistoryCache、窗口、精确 Turn 与读取租约 27 项；冷恢复权限与请求生命周期 7 项。
- 尚未执行：Claude 真实 Agent 经 Sdable 命令入口到页面发布、OpenCode/Cursor 真实完整回放、长历史原生 App、连接关闭/重启的交错实时更新，以及正式连接器安装和发布授权。

## Codex ACP Dispatch Regression (2026-11-09)

- 本机已安装的 `1.12.0-sdable.6` 在真实 Codex 后端握手中声明 `history-read v2`，随后通过标准输入输出发送 `_sdable/read-history` 得到 `-32601`。根因是 CLI 的 ACP 路由未注册该方法；既有直接调用 `extMethod` 的测试不经过路由。
- `quality/checks/verify-codex-history-wire.ts` 在旧制品重现同一错误；修复后的构建通过同一制品检查，验证实际握手声明、原生有界读取参数、返回正文和续读边界。后端是受控替身，连接器是实际 bundle。
- 用真实本机 Codex 后端和故障会话的隔离副本（仅该会话的 rollout 与原生分页索引）验证新制品：最新页返回 45 个 ACP update；精确 Turn 首次读取和按游标续读成功；非法页大小被拒绝，随后重读最新页成功。该样本只有一个 Turn，没有更早的普通消息页。验证未运行 Prompt，也未安装、发布新制品或验证原生 App 界面。
- 连接器构建的类型检查、93 项既有测试和 1 项制品回归通过；质量工具 TypeScript 检查、Current strict（44/44）、本 Change strict、23/23 Proposed Scenario coverage 映射通过。Current Catalog 仍报告 1846 项需维护；本修复不改 Current 或其覆盖绑定。

## Known Unrelated Failure

- `agent_runtime::acp_history::tests::claude_first_turn_opens_without_a_premature_provider_resume` 当前失败于配置阶段：要求 effort `low`，观测为 `default`，未进入历史读取。该测试函数不在本 Change 的 diff 内，仓库既有报告 `quality/reports/idle-session-reclamation-review-rust-final.txt` 已记录相同失败；本轮记录但不扩张范围修复。

## Unverified Scope

- CC 公共分页映射、OpenCode/Cursor 的真实完整回放、真实 Agent 错误/恢复及原生 App 零残留展示仍是待验收项。
- Claude SDK 的真实有界读取、最新页定位与续读一致性、上游 ACP 扩展的可交付性及精确版本兼容尚未证明；现有上游原包交付约束保持。
- 未提交上游 PR、未执行 npm 发布或 stable 更新；目录与实际协商证据分别属于既有 owner。
- 不改 `openspec/specs/`、不更新 Current Catalog 绑定、不推广 Current，不宣称 Definition 确认、Human Accept、合并或发布。


## 同轮 Steering 重载（2026-11-12）

- Host 的 `input_replay` 与 `session_controller::history` 定向测试通过，共 78 项。验证同一原生 Part 在多次 Steering 前后追加、原生时间缺项时保留已观察值、已关联 Core 助手事件保留中断事实，以及完整回放与分页发布同一种 Steering 边界。
- `steeringTimeline` 与 `AssistantThreadWindow` 通过，共 23 项。浏览器重新挂载后保留同轮正文顺序、用时、完成时刻和末段唯一操作栏。补页测试验证同一 Core 输出前插更早的原生 Turn 后仍可定位边界。
- 本 Change 及受影响的两个 Current Spec strict 校验通过。本 Change 的 Scenario 与 coverage 表 25 项逐一对应。
- 相邻的 `useAgentHistory.steering.vitest.test.ts` 有一项既有失败。换绑 Provider 后预期清空的旧历史仍可见。用 HEAD 的时间线实现运行相同断言，得到同一失败。
- 真实 Codex 测试涉及已登录账号访问外部服务，执行被自动审批拦下。真实 Codex 冷读与原生 App 重启的显示一致性待验证。


## 官方 Codex 完整回放对照（2026-11-12）

- 在隔离临时会话中使用本机已安装的 `@agentclientprotocol/codex-acp@2.6.0` 和合成提示。真实 Codex 在同一 Turn 确认两次 Steering。实时 Host 有三段助手正文，共 70 个 UTF-16 码元，两条 Steering 各一条，Core Turn 已结算为 `completed`，接纳至结算 13,186 ms。
- 关闭原会话运行资源后，新建 Host 并从同一个 Project SQLite 注册原 Session。Host 协商 `FullReplay`，在原 Provider Session 上执行标准 `session/load` 并成功发布历史。三个用户输入均在，助手只剩最后一段（19 个 UTF-16 码元），前两段的 Part 身份缺失。Core Turn 回读与实时结算后完全相同，恢复的助手事件使用独立历史 ID，缺少可验证的原 Turn 关联和 Steering 边界。
- 将这两份实际 Host 页面分别交给同一个 `AssistantThread` 在 Chromium 中重新挂载。实时页面有三段助手输出、一个用时、一个完成时刻和一个操作栏。冷回读页面只有一段助手输出，三个反馈元素均缺失。浏览器比较通过，真实回放一致性验收失败。该次验证使用真实 Codex 和新 Host，页面展示通过浏览器夹具观察。
- 可确认的差异发生在页面渲染前。完整回放发布的消息已经缺少前两段及助手到 Core Turn 的关联；两段在哪个上游环节丢失，仍需对照原始回放更新与 Provider 历史。真实验证的合成样本和探针差量保留在本地 `.runtime/chat-reload-real-codex.json` 与 `.runtime/chat-reload-real-codex-probe.patch`。
- 关闭第一条连接时，连接器曾记录一次 app-server 在 SIGTERM 后仍运行并关闭管道的诊断。随后新 Host 成功读取原会话。


## 官方 Codex 回放根因定位（2026-11-12）

- 在 `codex-cli 0.167.0-alpha.4.1` 与已安装的 `@agentclientprotocol/codex-acp@2.6.0` 上重新执行隔离样本。采集同一会话的原生 app-server 消息、ACP 更新、Codex rollout 和 Host 投影。协议探针保留事件身份、状态、长度、合成标记和摘要。
- **正文在 Codex 持久化之前丢失。** 两次 `turn/steer` 都由原生 app-server 接纳，两条输入都写入 rollout。三个助手 Part 都有原生 `item/started` 和流式增量，Host 实时展示 25、30、19 个 UTF-16 码元。前两个 Part 在流式响应被接续输入打断后没有 `item/completed`，rollout 也没有对应的助手 `response_item`。同版本 Codex 源码的采样抢占分支在相应条件下进入下一次采样，已开始输出的 Part 若未到 `OutputItemDone`，不会经过该条目的正常完成路径。Sdable 的 `settle_completed_prompt` 以整轮成功结束为依据把当时仍为 Running 的文本标为 Complete，导致实时终态仍显示这两段临时正文。 [Codex 采样抢占和条目完成逻辑](https://github.com/openai/codex/blob/rust-v0.167.0-alpha.4.1/codex-rs/core/src/session/turn.rs#L2822-L2915) · [Host 文本结算](../../../apps/desktop/host/src/agent_runtime/acp_host.rs#L12)
- **时间和操作归属在原生协议转 ACP 时丢失。** 原生 `turn/completed` 提供 Turn ID、起止时刻及 11,498 ms 耗时，`thread/items/list` 的每条历史记录也有 `turnId`。连接器完整回放在 `itemsOfEntries` 只取 `entry.item`，给 Host 的标准 `session/update` 保留消息 ID，但不携带原生 Turn ID、时间或 `sdable.dev/native-facts`。本次握手和实时消息同样没有声明或传出该事实。Core 保存了自己的 `completed` 状态和接纳、结算时刻，但缺少 Provider Turn 绑定，冷回放的助手消息以历史 ID 进入前端，无法用原 Turn 投影时钟和操作栏。 [Host 原生事实读取](../../../apps/desktop/host/src/agent_runtime/providers/codex_native_facts.rs#L34) · [历史归属](../../../apps/desktop/host/src/agent_runtime/input_replay.rs#L65) · [聊天轮次查找](../../../apps/desktop/src/features/chat/AssistantThread.tsx#L651)
- 逐条断言比对通过。Codex rollout、原生列表、ACP 回放和冷 Host 中最后一个助手 Part 的 ID 与正文 SHA-256 一致，前两个只存在于实时路径。合成证据位于本地 `.runtime/chat-reload-root-cause/`。该结论限定在本次已验证的连接器、CLI 和生成中 Steering 路径。
