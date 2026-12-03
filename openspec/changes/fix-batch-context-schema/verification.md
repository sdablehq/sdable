# 验证记录

日期：2026-10-13。Change 仍为 Proposed；本次由外部工程流程在隔离分支中完成修复、验证与集成。

## 因果证据

- 原始错误身份：`c407c72f-f3cb-4b45-a2f0-1dcf5dc790ce`。
- 原真实 Codex `0.162.0-alpha.2` 的工具声明把材料分支显示为 `requests: Array<string>`。Host 顶层 schema 有对象 `items`，但 `oneOf` 材料分支只有 `type: array`。
- 对应真实调用在 2026-10-13 12:56:09（Asia/Shanghai）逐项执行 `JSON.stringify({ref, version})`，触发所报错误；12:56:19 改为对象数组后，两个材料均返回 `status: ok`。这些是修复前的诊断及恢复证据，不是新代码的真实 Agent 验收。
- MCP sidecar 与 Rust bridge 原样传递 schema 和参数。修复位于 Host 声明 owner，未修改 Core 反序列化、材料版本、分页、Session 范围或错误投影。

## 实际执行

首次修复验证的基础提交为 `89fac25fa54bcc914c2c52598f4ebab2879456e8`。测试编译在本 worktree 的 `.test-results/batch-context-schema/cargo-target` 中执行；该目录由既有缓存克隆，Cargo 重新编译并检查本 worktree 输入，没有替换正式 App。

Host 构建采用已有 `tooling/build/src/application-build-context.ts --env test run` 入口，设置 `CARGO_PROFILE_DEV_DEBUG=0`、`CARGO_INCREMENTAL=0` 与隔离 `CARGO_TARGET_DIR`。

| 检查 | 实际结果 |
| --- | --- |
| 修复前：`cargo test --locked -p sdable-desktop --lib --no-default-features agent_runtime::context_mcp_tests::batch_context_round_trips_through_stdio_mcp -- --exact --nocapture` | 实际执行 1 项，按预期失败：分支 `items.type` 为 Null，预期 object；见 `red.log` |
| 修复后：`cargo test --locked -p sdable-desktop --lib --no-default-features agent_runtime::context_mcp_tests:: -- --nocapture` | 环境准备完成后 4 passed、0 failed、0 ignored；覆盖真实 tools/list、单项与批量读取、错误传输、字符串项拒绝及对象项恢复；见 `green-mcp-prepared.log` |
| `node --test quality/cases/contracts/batch-context.test.ts` | 3 passed、0 failed；保留部分失败、图片附件和展示投影契约 |
| 锁定 OpenSpec CLI：`validate fix-batch-context-schema --type change --strict --no-interactive` | 通过 |
| Proposed coverage 核对 | 3 个 Scenario 全部有精确 coverage 行，引用的测试存在，原 Requirement 的两个 Current Scenario 均保留 |
| Current Catalog 核对 | 当前两个批量读取 Scenario 仍由已有 `core` Definition 覆盖；没有更新 Current 或 Catalog 基线 |
| `rustfmt --check --edition 2024`（仅两个修改的 Rust 文件）及 `git diff --check` | 通过 |
| `node quality/checks/check-source-size.ts` | 通过；未增加例外 |

以上日志位于本 worktree 的 `.test-results/batch-context-schema/`。实际 MCP 传输测试使用生产 Host 工具、bridge 与既有 sidecar，未用测试自建 schema 代替生产目录。`original tool panic` 是已有错误传输测试主动触发并捕获的用例，测试通过。

## 真实 Codex ACP 验证

用户在首次自动审批拒绝后，明确授权使用当前 Codex 账号连接 OpenAI，发送测试提示词、合成材料及必要运行元数据。本次在该授权后执行，没有绕过原拒绝。

测试基于修复提交 `db6a582c1766ba0c5ae9c9d2123d32bb178d8716`，复用已编译的隔离 Host 测试产物。使用 Codex `0.162.0-alpha.2`、`@sdable/codex-acp 1.12.0-sdable.1`，实际 Provider 为 `openai`、默认模型为 `gpt-6-astra`；测试未显式指定模型。运行时 `SDABLE_CODEX_ACP_CONNECTOR` 和 `SDABLE_CODEX_EXECUTABLE` 分别指向已安装的 connector `dist/index.js` 与 Codex CLI，`PATH` 使用既有 Node `v24.15.0`。

```sh
.test-results/batch-context-schema/cargo-target/debug/deps/sdable_desktop_lib-e8c40b4e5ebf34b8 \
  --exact agent_runtime::live_tests::codex_official_acp_reads_bound_context_material \
  --ignored --nocapture
```

- 实际执行：2026-10-13 13:33（Asia/Shanghai），1 passed、0 failed、0 ignored，耗时 27.20 秒；日志为 `live-codex.log`。
- 合成输入：临时目录中构造 120 项目录，仅要求读取 alpha、beta 两项的随机 token。测试实际观察到 index 调用 1 次、materials 调用 1 次，每批 2 项。
- Agent 可见工具目录于 `2026-10-13T05:33:19.457Z` 返回完整对象声明（下面仅摘录材料项类型）：

```ts
requests: Array<{
  offset?: number;
  ref: string;
  version: string;
}>;
```

- 首次材料调用 `call_3724919caa714911a465e34e1bbade19` 在 `2026-10-13T05:33:28.045Z` 直接传入两个对象，没有逐项 `JSON.stringify` 或错误重试。两个结果均为 `status: ok`，最终回复按 alpha、beta 顺序准确返回原始随机 token。
- 会话证据身份：`01a133c0-1996-7552-a1e7-349bbeedb246`。已提取相关工具声明、调用、材料结果与最终回复到 [evidence/live-codex-context.json](evidence/live-codex-context.json)，不纳入原始会话全文；该摘录仅为测试证据，不是产品 schema 或治理 receipt。
- 本次已覆盖真实 Agent 的类型发现和首次成功读取。字符串项拒绝与修正后恢复由上述生产 MCP 集成测试证明；不把一次成功 live 调用声称为所有失败路径的真实 Provider 验收。

## 环境准备及证据边界

- 初次隔离构建缺少 `@sdable/node-operations` 依赖链接，尚未运行回归。补齐既有 workspace 依赖链接后完成构建。
- 第一次修复后 MCP 套件为 3 passed、1 failed：同文件的 Service schema 测试缺少 Preview Web 的 `@sdable/service-runtime` 依赖链接。仅补齐隔离环境链接后，4 项全部通过；原失败记录保留于 `green-mcp.log`，没有修改该测试或 Service 实现。
- 编译保留了未触及文件中的 1 条 Core 和 9 条 Host warning（unused import、unused mut、dead code）；修复前后均出现，未借本任务清理。
- 原生 App 尚未验证或更新。工程测试、真实 Codex ACP 测试与 commit 不代表 Current 推广、SDable Ready、Human Accept 或发布。

## init 集成验证（2026-10-13）

- 目标基线：`init` 的 `e19d701b7b9e5c583471edc0f6893d57926e763c`。
- 修复分支：`codex/fix-batch-context-schema` 的 `6ad150d58e92236b31bea27a9cfc52d01e0ef941`，包含实现与真实 Agent 证据两个提交。
- 共同祖先为 `89fac25fa54bcc914c2c52598f4ebab2879456e8`。目标仅新增窗口布局提交，与修复分支无文件重叠。两个参与集成的 worktree 均无未提交改动。
- 复用原隔离 worktree，从目标基线创建 `codex/merge-batch-context-schema`，以 `--no-ff --no-commit` 合入修复，无冲突。原修复分支保持原身份。
- 集成后的生产工具声明、MCP 回归、真实 Agent 测试源文件和 `agent-tool-access` Current Spec 与修复分支一致；仅整合目标已有的独立窗口布局变化。

实际在集成树执行的验证：

| 检查 | 结果 |
| --- | --- |
| 既有隔离构建入口重新编译并运行 `agent_runtime::context_mcp_tests::` | 4 passed、0 failed、0 ignored；编译 45.20 秒，测试 0.36 秒；见 `merge-context-mcp.log` |
| `node --test quality/cases/contracts/batch-context.test.ts` | 3 passed、0 failed；见 `merge-batch-context-contract.log` |
| OpenSpec Change strict validate | 通过 |
| Scenario coverage、Current Catalog 关联及既有真实证据摘录检查 | 3 个 Proposed Scenario 与 2 个 Current Scenario 关联保留，证据 sourceCommit 未改写 |
| 两个受影响 Rust 文件的 rustfmt、staged diff 检查及 source-size | 通过，无新增例外 |

日志仍位于本 worktree 的 `.test-results/batch-context-schema/`。本次编译保留原有 1 条 Core 和 9 条 Host warning。没有再次执行真实 Provider 调用；前述真实 Codex 证据仍绑定原修复提交，不改写成集成提交的新运行结果。合并身份以包含本节的 Git merge commit 为准；更新 `init` 时再次检查目标身份和干净状态，并仅允许 `--ff-only` 推进。Change 仍为 Proposed，原生 App、Human Accept 和发布边界不变。

## Context 迁移

批量读取条款在切换副本中的完整基线与旧键相同。将原差量原样重定位到 agent-collaboration/context-materials，保留本 Change 的 Proposed 身份和原验证记录。归档后的三条 Scenario 与原提案的官方投影一致，目标叶的其他 Requirement 逐项保持。
