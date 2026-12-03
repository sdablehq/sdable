# 对话内复核摘要的展示位置

状态：Proposed；本记录仅对应此次读取和渲染优化，不改变正式结果、消息、Agent 上下文或执行生命周期。

## 原因与范围

原入口把 Change 目录直接放入 AssistantThread.threadFooter，读取与聊天历史互不等待。因此摘要可能在历史加载期间先出现，再被加载完成的消息推到末尾。Reviewer 原入口同样放在 footer。来源 Ready 请求身份已经保存在 Core，只是导航读取投影没有暴露。

本次将来源关系和已观察的工具回执用于位置匹配：

- Worker：Host 提供的 requesterSessionId 和 readyRequestId，加上同一 Session 的 sdable_request_ready submit 完整回执。status 轮询不新增入口。
- Reviewer：自身 sdable_submit_evidence_review 工具的 accepted 回执，匹配 reviewerSessionId 与可用的 readyRequestId。
- 同一记录匹配到多个调用、重复消息/Part、截断回执、缺少身份或普通正文 JSON 时不推测位置。未加载来源的结果在历史读取结算后仍可由独立入口查看；更早分页补齐后移到已确认位置并去重。

正式状态、逐需求意见和适用性继续由同一 Host/Core 记录决定，传输回执只证明位置。没有新持久字段、消息写入、steering 或 Provider 上下文改变。未改变 Requirement 入口、复核执行或 Ready/Human Accept 条件。

## 复用与责任

- 读取：evidence_review_projection 透传既有 Ready 请求 ID；保留原来源 Session 验证。
- 身份解码：复用 sdableMcpToolName、sdableToolResult。共享结果解码器区分传输 envelope 和业务自有的 result/error 字段，保留 Ready 回执身份。
- 展示：interactionTimeline 沿用 Human 交互回答的展示拆分，额外边界不构造 SessionEvent；AssistantThread 在消息组件外渲染结果入口。
- 领域：调用方沿用既有 reviewer 分类；EvidenceReviewConversation 选择 Session 自己的 Change 范围，复用目录、单条读取、摘要和 Modal。目录外但来源已可见的记录按精确身份读取。
- 接口核对：参考 [assistant-ui 消息原语](https://github.com/assistant-ui/assistant-ui/blob/main/apps/docs/content/docs/primitives/thread.mdx) 的 Messages render callback；本地安装版本为 0.15.4，实际构建与浏览器验证负责证明本仓库用法。

## 文件所有权

主 Agent 负责共享投影、身份匹配、展示拆分、复核组件、Spec、Catalog、统一审查及 commit；接线子 Agent 负责 ProjectEntry、SubagentDetail 和既有浏览器 fixture；合约子 Agent 负责邻近 TypeScript 与 Host 测试。子 Agent 不独立提交或修改共享生产代码。

## 验证记录

执行日期：2026-10-03。最终生产 TypeScript 在同一 Catalog Run 中构建；其后只收束本记录和本次 Rust 测试新增断言的 rustfmt 排版。

| 检查 | 实际结果 |
| --- | --- |
| `node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-evidence-review-contract --strict --json` | 1/1 Change 有效 |
| Proposed Scenario 与 coverage 完整地址逐项核对 | 48/48，缺失 0、重复 0 |
| `node quality/typecheck.ts` | 4 projects、692 maintained sources 通过 |
| F1/F2/F3 的 `node --test`，并在最终 `chat-activity` Catalog Run 内执行 | 本次相关 11/11 通过：唯一回执、截断/重复/跨会话/轮询拒绝、分页重放、原消息与 Human 回答、正式传输解码 |
| `cargo test --manifest-path src-tauri/Cargo.toml evidence_review_projection::tests:: --no-default-features` | 3/3 通过，798 filtered out；既有 unused/dead-code warnings 保留 |
| `pnpm exec playwright test quality/cases/preview/evidence-review-entry.spec.ts quality/cases/preview/subagent-detail.spec.ts --config .test-results/playwright/chrome.config.ts` | 最终 10/10 通过；临时配置使用系统 Chrome channel，原两个测试文件、原断言及受控 IPC |
| 最终 Catalog 的 `source-size` | 通过，6 个叶子检查通过 |
| 最终 Catalog 的 `frontend-build` | 通过，构建、产物边界和 chunk 检查共 3 个步骤通过 |
| 本次两个 Rust 文件的 `rustfmt --check --edition 2024 --config skip_children=true`；`git diff --check` | 通过 |

最终 Catalog 使用仓库既有 `quality/runner/execution.ts` 的 `startRun({selection:"full", definitionIds:["chat-activity","source-size","frontend-build"], workers:2, report:false})`，共享同一 Run 的材料与调度，没有增加调度实现。证据目录：`.test-results/runs/2026-10-03T08-02-45-865Z-11ad182b`。总 Run 为 **failed**：三个 Definition 均已实际执行，其中 `source-size` 与 `frontend-build` 通过，`chat-activity` 为 55 passed / 1 failed，不将局部通过写成整个 Catalog 通过。

## 保留的失败与限制

- `quality/cases/contracts/enum-mapping.test.ts:50` 的既有工具名称编译 fixture 失败。它用裸 `rustc` 编译 `tool_name.rs`，但该源文件依赖 `sdable_core::error::ErrorInput`；实际诊断是 `E0433: cannot find module or crate sdable_core in this scope`。单独复现仍失败；用例、tool_contract.rs 和 tool_name.rs 均逐字节等于 HEAD。本次未改这些文件，未跳过、修改断言或追加修复。这不影响已经实际通过的复核定位合约，但较宽聊天套件仍未全绿。
- Current coverage 只读检查发现 1548 个 Scenario 中有 33 个未关联 Test Definition，涉及 Settings、视觉系统、行为目录、Principle 和 Project 入口。本次没有修改 Current 或这些 coverage 关系，记录后停止调查；本 Change 的 48 个 Proposed 地址均有账目，不把账目或关联本身当作执行通过。
- 默认 Playwright 首轮因仓库 Chromium headless shell 缺失，9 个用例均未启动；随后通过 ignored 临时配置使用已安装 Chrome。早页 fixture 初次缺少真实 Host Page 的 `messageRevisions`，补齐后重跑；最终两文件 10/10 通过。初次 TypeScript fixture 字段缺失及新增 Rust 断言排版问题已在本次文件内修正并复验。
- 首次单项 Catalog `chat-activity` 在材料复制期间遇到仍在修改的 fixture，0/1 未执行；并发 `source-size` 等待 Service operation 超时，0/1 未执行。两者分别保留于 `2026-10-03T07-56-39-391Z-a69c9cbc`、`2026-10-03T07-57-06-942Z-e3ac84b2`；文件稳定后使用上述最终单 Run 重跑。早一轮 `frontend-build` 曾通过，最终 Run 再次证明收束后的生产代码可构建。

未重新运行完整 Core/Host 套件，未运行原生 App 或真实 Provider；浏览器使用真实 React 组件与受控历史/IPC，不能替代这些证据。本次没有改变 Agent 输入模型或生命周期，原 active Change 的隔离、真实 Provider/native 验收及 Current 推广仍保持未完成，不推断 Ready、Human Accept 或发布。
