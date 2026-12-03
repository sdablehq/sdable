# Codex 异步交互生命周期验证

日期：2026-11-13。基线为 init 的 7adfcf593；在隔离 checkout 完成，复用该基线已合入的安全 steering 与回放实现。本记录是内部 Change 验证，不是 Human Accept、Current 推广、发布或所有 Provider 认证。

## 根因与修复边界

旧 init 的 e59372d7f 用原 Turn 是否仍有效来决定所有普通 Modal 的可答性，把原生等待 RPC 的生命周期应用于立即返回的持久异步请求。旧实现上的新增 Host 回归实际失败于 expired 断言。修复删除 pending_modal_expired 和 is_turn_scoped_modal，普通 Questions/Form/URL 保留 Session 权威、原始身份与来源；原生 waiter 仍受原执行控制。没有新增数据库字段、版本、兼容回退或第二生命周期状态机。

Host 的单次发送先原子保存结果与稳定接续身份，再复用消息队列；运行中使用已确认的 steering，空闲时派发后续 Turn。精确答案由同一个输入准备函数提供；已接纳、未知与失败沿队列原有语义处理。保存后尚未入队的重载可仅重试发送。普通问题关闭、跳过和 Escape 仅改变本地展开状态。治理 blocker 的专用决定不由普通回答替代。

## 实际执行结果

| 检查 | 结果与证据 |
| --- | --- |
| Codex 参考行为 | 本机生产模块探针 10 项通过；真实 Codex 完成后回答和 accepted steering 会话证据见 codex-reference.md。模块探针不等于桌面 E2E |
| OpenSpec | 主 Change 与 align-codex-approval-boundary、delegate-conversation-history-to-agents、focus-agent-turn-context、route-change-discussion-by-spec-impact、workround-blocker-coordinator-73cbc5969214 均 strict valid |
| Scenario coverage | 执行 Catalog coverage 矩阵生成成功；新增 delta 逐项映射见 coverage.md。未改写 Current Catalog 历史凭据 |
| 持久交互专项 | 实际 Rust 模块 session_controller::interaction::durable::tests：26 passed，0 failed。覆盖完成、中断、Host 丢失、重载、旧问题、精确答案、保存冲突、投递观察及未入队恢复 |
| 原生与队列边界 | native::tests、permission_tests、native_elicitation_wire、steering::delivery_tests、session_message_queue::admission、agent_interaction::continuation_queue：18 passed，0 failed |
| 前端单元 | interactionTimeline 与 useAgentInteractions：25 passed，覆盖同轮回答无第二 Core Turn、唯一来源、去重及失败状态 |
| 浏览器组件 | 初次相关四文件 15 passed；新增未入队恢复后 AgentInteraction 与 AssistantComposerLifecycle 两文件 13 passed。后者含答案、skip、Escape、completed、stopped 五条真实组件路径；草稿及附件保留 |
| TypeScript | pnpm typecheck：12 projects、1481 maintained sources 通过 |
| 前端生产构建 | node quality/run-test-plan.ts frontend-build --no-report：PASSED 1/1；Catalog 产物 run 2026-11-13T07-09-13-373Z-ecc02282，包含构建及 quality boundary |
| 文件职责与差量 | source-size checker 通过；本次行为文件均低于 900 物理行；旧清理函数、旧拒答文案与旧 steering 拒绝入口零残留；git diff --check |
| 真实 Agent 同轮回答 | Codex ACP 2.6.0 / Codex 0.167.2，gpt-6.1-sol：通过。模型输出精确 interactionId 和已保存答案；只有一个 Core Turn，真实接纳记录、实时/冷启动文本及边界一致 |
| 真实 Agent 后续新轮 | 同一固定版本：1 passed。模型返回精确已保存答案；真实 Core Turn、送达记录、官方完整回放和冷启动用户消息来源全部验证通过 |

## 可复查命令

使用标准 runtime prepare 后编译 Host，未修改正式应用数据或原会话。Rust 环境使用 CARGO_PROFILE_DEV_DEBUG=0、CARGO_PROFILE_TEST_DEBUG=0、CARGO_INCREMENTAL=0。

- node apps/desktop/.runtime/openspec/package/bin/openspec.js validate change-ef4ca48d7afa --strict --no-interactive（其余五个 Change 同参数）
- node quality/run-test-plan.ts coverage
- node tooling/build/src/application-build-context.ts run cargo test -p sdable-desktop --lib session_controller::interaction::durable::tests
- 编译所得 Host libtest 二进制按上表完整模块过滤，--test-threads=1；直接运行同一语言原生测试入口，没有更改 ignore、断言或 Catalog 门禁
- pnpm --filter @sdable/quality test:vitest 加对应文件过滤（unit 与 browser 使用各自现有 project）
- pnpm typecheck
- node quality/run-test-plan.ts frontend-build --no-report
- node quality/checks/check-source-size.ts
- live：Host libtest 的 real_safe_steering_survives_cold_host_replay --ignored --nocapture --test-threads=1，SDABLE_STEERING_MODE=interaction；另运行 real_codex_async_answer_starts_followup_and_survives_cold_replay。独立临时 Codex profile、固定版本 executable/connector、生产 ACP bridge；测试后删除临时认证文件

本地原始日志为 /tmp/sdable-codex-modal-*.log；同轮 proof 为 /tmp/sdable-codex-modal-steering-proof.json，新轮 proof 为 /tmp/sdable-codex-modal-followup-proof.json。这些是当前机器执行产物，非仓库发布材料；本记录保留结果和边界，不提交认证、原对话或本机日志全集。

## 失败及未验证范围

较宽过滤实际执行有三个非 live 失败，均与已有基线对照中的同名首个诊断一致，未修改、跳过或修复：

1. 默认能力摘要：测试从默认 capabilities 摘要读取 inputSchema，得到空值。
2. 查询其他会话：fixture 的 other-session 不可用。
3. MCP 响应：旧 result envelope 断言得到 Null，而非 submitted。

原始结果分别为 interaction 过滤 62 passed / 1 failed / 3 ignored，以及相关路径过滤 24 passed / 2 failed / 1 ignored；现成基线对照 /tmp/sdable-steering-review/host-baseline-comparison.json 对上述三项标记 sameFirstDiagnostic=true。不能把专项通过描述为全 Host 套件通过。

在先前以 questions 复用旧 continuation live 时，FinalAnswer 阶段断言失败：本次官方连接器返回 Text 且 phase=None。生产 Host 只接受实际元数据，不根据文本猜阶段；本次没有修复或制造阶段信息。保留原 Definition live 测试的阶段断言，新异步回答 Scenario 单独验证精确答案、送达和回放。最新单独执行原 Definition live 模式仍失败于 Invalid Definition proposal reference：既有 fixture 用伪 proposal 引用，调用既有 interaction_answers 读回时被拒绝；不属于本次异步问题，未修复该治理 fixture。过程修正了异步验证绕过正式投递 envelope、错误要求未协商原生分页的接线；没有修改原 Definition 阶段断言、伪造 Provider 阶段或把失败记成通过。

一次命令用文件名 durable_interaction_tests 作过滤，实际 0 tests，明确不计入通过，随后按发现的真实模块执行 26 项。最初 cargo-nextest 不可用，后续使用编译所得 libtest 入口实跑并核对数量。

未运行全 Core/Host 套件；未进行 Sdable 原生桌面点击 E2E；真实 Agent 仅验证 Codex 当前固定版本，未声明 Claude 或其他 Provider 同等 live 认证。未用 Agent 或测试替代 Human Definition/Accept。当前 Spec 未推广，仍由本 Change delta 表达这次已实现的拟议差量。
