# Verification

状态：Running Change 的实施与验证记录，2026-12-11。范围是把仍留在公共 ACP 路径的 Steering 私有语义归还所属适配器，并按模块归属检查生产依赖。冻结的 `proposal.md`、`design.md`、`tasks.md` 与 Spec 差量未改写；本记录不代表 Human Accept、合并或发布。

## 归属结果

| 原共享位置 | 原先由公共层决定的事实 | 现在的 owner | 处理 |
| --- | --- | --- | --- |
| `steering/negotiation.rs` | 解释 `_meta/steering` 的 `nativeHook`、`hostCommit`、`hostOwnedIdle`，并按 `AgentSteeringIntegration` 分流 | `providers/codex_steering.rs`、`providers/claude_steering.rs` | 公共层只校验声明存在与连接制品身份，再调用所属适配器的 `verify_steering_declaration`；中央 `AgentSteeringIntegration` 不再参与协商 |
| `providers/native_boundary.rs` | 两家共用的 `_session/steering` 回执解码、`boundaryId` 识别、输出屏障与放行 | 各 Provider 模块 + `acp_transport/native_steering.rs` 协议编解码 | 删除共享 `native_boundary`；Codex/Claude 各自解码本家回执并持有、释放本家原生边界。ACP 传输只保留 wire 方法、屏障通知与提交请求的编解码 |
| `steering.rs` 公共结果 | `SteeringResult::Injected { boundary_id }` | `SteeringDelivery { result, 私有 native 句柄 }` | 公共结果只保留归一化的 `Injected`/`NoRunningTurn`/`UnsupportedContent`；`boundaryId` 不再穿过公共端口 |
| `commands/session/session_message_steering.rs` | Host 编排“先 flush、再结算、最后 commit”的原生顺序 | 所属适配器 | 公共端口接收原认领的投递结果与 Core 可回放位置，只在持久结算后反馈 `accepted`；适配器自行等待屏障并释放原生边界，主错误与收尾次生诊断保持 |
| `sdable-acp-bridge.ts` | 两家共用固定 `boundary: "nativeHook"`、`hostCommit: true` 与同形回执 | `codex-steering.ts`、`claude-steering.ts` | 每家声明自己的原生边界标识（`postModelRequest` / `claudeHooks`）并在回执中标注；Bridge 只在装配处按 `provider` 选择适配器 |
| `native.ts` | Codex 原生透传与共享 Hook 入口混在同一模块 | `codex-native.ts` + `native.ts` | Codex 原生透传按包归属拆出，共享 Hook/提交入口保持独立 |
| `agent_runtime.rs` | 公共模块直接构造 Claude/自定义启动配置 | `providers/claude.rs`、`providers/custom.rs` | 按适配器归位模型发现构造；公共根模块不再引用 Provider 私有构造器 |

## 依赖检查

新增 `quality/checks/provider-ownership.ts`，并在 `quality/checks/check-quality-boundary.ts` 的源码边界入口与既有 `vitest-node` 质量入口接入：

- Rust：`agent_runtime` 公共生产文件不得引用 `providers::<provider>` 私有模块，也不得经 `providers/mod.rs` 的私有重导出间接取用；Provider 之间不得经 `providers::` 或 `super::<其它 provider>` 互相引用。装配入口 `agent_runtime.rs`、`providers/mod.rs` 可以选择适配器；标准协议与共享基础模块（`model_discovery`、`context_compaction`、`instruction_hook`、`internal_retry`、传输层）继续可复用。
- TypeScript：`sidecars/acp` 公共模块不得直接 import 或 `export ... from` Provider 私有模块；Provider 模块之间不得互相引用；`sdable-acp-bridge.ts` 作为装配入口可以选择适配器。
- Provider 归属按目录与包声明识别：`providers/<slug>/`、`providers/<slug>*.rs`、`sidecars/acp/<slug>-*.ts`，slug 来自连接器目录与 Host 的 `custom`；新增 Provider 不需要修改共享协商。

## 已执行检查

| 检查 | 命令 / 方法 | 结果 |
| --- | --- | --- |
| Host 编译 | `cargo check -p sdable-desktop --lib --no-default-features` | 通过，无新增警告 |
| Host 测试编译 | `cargo test -p sdable-desktop --lib --no-default-features --no-run` | 通过 |
| 适配器与协商 | `cargo test -p sdable-desktop --lib --no-default-features agent_runtime::providers` | 60 passed，1 ignored |
| 同轮投递与结算 | `cargo test -p sdable-desktop --lib --no-default-features agent_runtime::steering` | 17 passed，1 ignored（真实 Agent 用例保留 ignored）；`codex_steering_projection_and_wire_follow_the_current_connection` 现覆盖投递→输出屏障→Core 结算→commit 放行，以及屏障关闭后的失败 release(false)；`late_success_after_the_claimed_turn_finished_stays_uncertain` 覆盖迟到成功不结算 |
| 连接能力矩阵 | `cargo test -p sdable-desktop --lib --no-default-features agent_runtime::connection_capabilities` | 12 passed；新增 `steering_matrix_reads_supported_unknown_identity_and_undeclared_separately` 直接读回 supported、未声明、制品身份未知、身份不符与异家边界的矩阵事实 |
| ACP Host / 传输 | `cargo test ... agent_runtime::acp_host`、`agent_runtime::acp_transport` | 19 / 19 passed |
| 协议回归 | `cargo test ... agent_runtime::protocol_tests` | 13 passed |
| Host Clippy 边界 | `cargo clippy -p sdable-desktop --lib --no-default-features --no-deps -- -D clippy::disallowed_methods -D unused_must_use -D unfulfilled_lint_expectations` | exit 0；仅既有 warning |
| 依赖归属（真实仓库） | `node -e 'import("./quality/checks/provider-ownership.ts")...'` | 1780 个生产文件，0 issue |
| 依赖归属规则测试 | `vitest run --config quality/vitest.config.ts --project=quality quality/cases/contracts/provider-ownership.vitest.test.ts` | 4 passed：真实仓库、合法装配/共享协议、公共直接与重导出、跨 Provider 直接依赖 |
| ACP sidecar 单测 | `vitest run --config quality/vitest.config.ts --project=apps/desktop apps/desktop/sidecars/acp` | 6 files / 48 passed |
| sidecar 生产打包 | esbuild bundle `sidecars/acp/sdable-acp-bridge.ts`（write:false） | 成功，新增模块进入产物 |
| Change 校验 | `openspec validate provider-0ab8159c5493 --strict` | valid |
| 格式与空白 | 对本次改动 Rust 文件 `rustfmt --check`；`git diff --check` | 通过 |

## Scenario coverage

| Scenario | 本次证据 |
| --- | --- |
| 初始化后能力矩阵可查询 | `connection_capabilities` 既有矩阵测试；Steering 事实仍由 `AgentCapabilityProfile::initialize` 写入 |
| 单 Provider 能力不要求其他 Provider 补齐 | `connection_capabilities` / `providers` 能力矩阵测试；无 Steering 的 Provider 保持默认 `IntegrationUnverified` 或 `unsupported` |
| 不支持或未知不伪造事实 | 既有能力矩阵测试；未新增估算字段 |
| Provider 方言只在适配器解释 | `codex_steering`/`claude_steering` 各自验证声明与回执；`steering/negotiation/tests.rs` 证明同一形声明只对声明它的适配器成立 |
| 未知不被当作不支持 | 未声明/制品未知/身份不符分别返回既有 `SteeringUnavailable` 变体 |
| 安装声明与目标声明不一致 | 既有 `ConnectionCapabilities::negotiate` 交付差异记录，本次未改动 |
| 两家连接器返回同形的私有回执 | 两家的 `decode` 测试：只有带本家 `boundary` 标记的 `injected` 回执才报告已消费；异家标记与缺失标记保持错误/未知，不结算输入 |

## 未验证范围

- 工作区没有真实 Codex/Claude CLI、连接器凭据或认证环境，未执行真实 Agent 的安全时序、取消/断连、重复或迟到回执、实时位置与冷回放；`steering_history_live_tests` 已按新公共端口更新并继续 `ignored`。原输入“最多结算一次”由 Core 既有 `SteeringSettlement` 路径与本次单测覆盖，真实 Provider 证据仍缺失。
- 按 Human 指令未运行全量测试、真实原生 App、连接器安装/发布或全仓类型检查。
- `node quality/checks/check-quality-boundary.ts` 源码模式仍报告与本次无关的既有失败：`crates/sdable-core/src/session/test_support.rs` 缺少首行 guard，`scripts/check-release-framework.ts` 与 `scripts/export-public-source.ts` 依赖 `quality/`。新增的 Provider 归属检查在同一入口返回 0 issue。
- 全仓 `tsc -b quality/tsconfig.json` 存在既有错误（如 `initiativePlanView.browser.vitest.test.tsx`、`OrchestrationAdoption.browser.vitest.test.tsx` 等）；本次改动的 TypeScript 文件没有出现在错误列表中。
- `openspec validate --specs --strict` 的既有 `Purpose` 占位失败未处理；本次没有修改 Current Spec。
