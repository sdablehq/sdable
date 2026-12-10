# Verification

状态：Running Change 的实施与验证记录，2026-12-10。范围为规范归属迁移、Scenario coverage 投影与接口审查；不代表 Current 推广、Ready 之后的 Human Accept、合并或发布。本轮未修改运行时代码。

## 基线

- 基线提交：`f9aff028c`（提案声明的 `dev@6933eefeb` 之上一个诊断修复提交）。
- 工作区开始时只有本 Change 目录未跟踪；`git status --short` 为 `?? openspec/changes/sdable-provider-acp-e24a1439ef6f/`。
- 冻结 Definition 为 Core revision 1。初次实现未修改 Description 或 delta 的 Requirement/Scenario 文本；round 1 formal review 发现一处迁移遗漏后，按评审的最小复验要求仅补入被遗漏的 Scenario（见下文），未改变其他条款或 Description。

## 已执行检查

| 检查 | 命令 / 方法 | 结果 |
| --- | --- | --- |
| 本 Change strict 校验 | `openspec validate sdable-provider-acp-e24a1439ef6f --strict` | 通过，`Change ... is valid` |
| Current Spec strict 校验 | `openspec validate --specs --strict` | 110 passed，0 failed |
| Scenario coverage 一一对应 | 只读脚本解析本 Change 12 份 delta 与本文件同目录 `coverage.md` | 181/181 Scenario 均有且仅有一个表行；无缺失、无跨地址重复 |
| REMOVED Requirement 场景迁移 | 只读脚本比较 Current 的 15 个被移除 Requirement 的 72 个 Scenario 与 delta | 71 个同名迁移，1 个按评审接受改名（`非 Codex Provider 提供可验证归属`→`适配器提供可验证归属`）；round 1 发现遗漏的「并发刷新和运行时切换」已补入公共条款与 coverage，合计 72/72 |
| MODIFIED Requirement 场景保留 | 只读脚本比较 Current 的 14 个 MODIFIED Requirement 的 77 个 Scenario | 77/77 均保留，0 缺失 |
| 文档一致性 | `git diff --check` 分文件检查、相对链接与表格检查 | `coverage.md`、`verification.md`、`tasks.md` 无空白错误；冻结的 `provider-runtime/spec.md` 与 `turn-admission/spec.md` 末行空行由既有 delta 保留，本次未改写规范文本。 |

本轮没有运行完整 Core/Host 套件、前端构建、真实 Agent 或浏览器。原因：本次仅重排规范归属与验证投影，未改动生产代码或测试装配；按用户“不准运行全量测试”和最小验证要求，复用相关 Change 已有的实际执行结果，并在下文逐项标明未重跑范围。表中测试名称只证明验证 owner 与既有入口，不证明本轮重新执行成功。

## Formal review repair（round 1）

- **发现**：REMOVED「Agent 接口大版本仅在显式接入或刷新时确认」的 Current Scenario「并发刷新和运行时切换」没有迁入任何承接条款或 coverage。评审指出这与 Migration 的“迁移对应 Scenario”及 tasks 的“保留原来可单独失败的条件”不符。
- **修复**：按评审最小复验建议，将原 Scenario 的 WHEN/THEN/AND 原样补入公共「按所属接入的版本记录选择原生接口」；在 `coverage.md` 增加对应行。该行状态为“部分”：`custom_discovery_keeps_shared_deadline_and_fences_superseded_results` 覆盖旧结果不覆盖当前记录，`saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback` 覆盖保存版本路由；“切换到另一入口不借用旧大版本”仍无独立用例。
- **复验**：delta 场景数由 180 变为 181；`coverage.md` 同步为 181 行并逐地址对应；REMOVED 的 15 个 Requirement、72 个 Current Scenario 现为 71 个同名迁移 + 1 个评审接受改名 + 1 个本次补入，72/72 有承接；MODIFIED 的 14 个 Requirement、77 个 Current Scenario 保持 77/77。
- **边界**：本次修复只改 delta 中被遗漏的 Scenario 与 coverage 文档，未改运行时代码、测试装配或 Current Spec。评审逐 Requirement 指出的“未执行运行时证据”不在本次修复范围：本 Change 只做规范归属，用户明确不准运行全量测试；相关测试的实际执行结果仍以各 owner 与相关 Change 的记录为准，不在本记录中重新宣称。

## 接口走读：页面 → Host → 适配器 → ACP

### 模型目录与所选参数

| 调用方 | 实际入口 | 作用域与结果 |
| --- | --- | --- |
| 页面读目录 | `apps/desktop/src/lib/desktop.ts` 的 `ensure_agent_models({ adapter })`；Host `commands/application/agents/agent_model_discovery/mod.rs::ensure_agent_models` | 只有接入身份，没有 `modelId`；返回当前进程内目录或真实发现结果。 |
| 页面读参数 | `load_agent_intent_model_parameters(adapter, model)` 与 `load_agent_draft_model_parameters(projectId, adapter, draftId, permission, model, changeId, contextChangeIds)`；`parameters.rs` | 参数查询才传目标模型；草稿作用域由 `draftId` 标识，并准备可交接的原生会话。 |
| Host → 适配器 | `agent_runtime/model_discovery.rs::discover_provider_model_parameters_with_budget` | 当前仅 Cursor 走 `read_cursor_model_parameters_with_budget`；其他 Provider 明确返回“不提供按需参数”，不伪造目录。 |
| 适配器 → ACP | `acp_catalog.rs::with_catalog_session`（`session/new` → 读取配置 → `session/close`）、`read_model_parameters`（必要时 `session/set_config_option` 后回读） | 目录与参数的临时原生会话在返回后关闭；发现失败与关闭失败分别保留，关闭失败作为次生错误附加。 |
| 首发确认 | `acp_host/draft_transport.rs::claim_prepared_draft` / `acquire_turn_server`；`acp_session_config.rs::verify_prompt`（`acp_transport.rs:152` 在写出 Prompt 前调用） | 草稿绑定在首发时交给正式会话；写出 Prompt 前复核本轮确认值，不符即阻止并保留输入。 |

### 业务结算与原生证据的交接点

| 操作 | 原生证据生产者 | 业务决定 owner | 真实消费者 |
| --- | --- | --- | --- |
| 模型目录/参数 | Provider 适配器（官方 catalog、ACP config options、临时会话） | Host 按 Agent/认证/配置隔离目录并按作用域管理资源 | Composer、Settings |
| 首发配置 | Provider 适配器回读 `currentValue` / `config_option_update` | Host `verify_prompt` 在 Prompt 前决定是否派发 | Composer 错误与保留输入 |
| 同轮投递 | 适配器（原生接纳、屏障、消息/Part 位置） | Host 认领、目标 Turn、已发布前缀与持久结算 | Core 队列/锚点、聊天时间线 |
| 历史读取 | Provider 原生分页或完整回放 | Host 按绑定、连接能力与读取范围发布 | 历史页、续聊、治理材料 |
| 资源关闭 | 适配器报告原生关闭操作与已知后果 | Host 唯一连接 owner 结算关闭范围 | 草稿/正式会话、App 退出 |

## 接口审查发现

以下发现按“具体公共条款 / 已有专用假设 / 所属适配器或 owner”记录，不在本 Change 内修复；它们决定后续产品能力是否另立差量。

1. **只读查询作用域尚无实现证据。** 条款：`connection-preparation` 的「模型发现按调用作用域交接原生资源」要求适配器分别提供可读配置、可修改范围及依据，页面按只读范围呈现。现状：`acp_catalog`/`acp_session_config` 只读配置并写回确认值；前端以 `modelSelectionEnabled={!legacySession}` 隐藏旧会话选择，没有“适配器确认只读”这一事实。归属：`connection-preparation` + 各 Provider 适配器。结论：该 Scenario 保留为待验证差量，不宣称已支持。
2. **同一草稿 M→N 的迟到参数隔离缺少独立用例。** 条款：同一草稿改选模型后，M 的迟到结果只能更新 M 仍适用的目录事实。现状：Composer 以 `composerIdentity` 与 `draftRevisionRef` 管理草稿，`agentInputReachability` 覆盖草稿准备/释放；Settings 的迟到读有 `useAgentIntents` 用例。Composer 内 M 参数迟到返回没有专门断言。归属：页面草稿状态 + Host 草稿作用域。结论：`部分`，后续若页面改为异步参数合并，应先补该场景。
3. **旧扁平配置的拒绝没有独立用例。** 条款：「Agent 选择变更按实际 Runtime contract 失效」要求明确拒绝旧 `customExecutables` / `apiKeyAdapters`，不静默迁移或双轨。现状：配置读取路径已使用结构化 Selection，仓库未发现双轨读取；但没有专门断言旧字段被拒绝。归属：`agents` 配置读取 owner。结论：保留为待验证差量。
4. **按需模型参数目前只由 Cursor 实现。** `model_discovery.rs` 对非 Cursor 返回明确错误，符合各 Provider Spec 的“只有已声明能力才提供”原则；不会把目录可见误当成参数可写。归属：各 Provider 适配器。结论：非缺陷，后续 Provider 接入时按各自 Spec 增加能力，不复制 Cursor 分支。
5. **同名 Provider 的模型选择缺少专门用例。** 条款：`provider-opencode` 的「OpenCode 模型选择展示服务提供方」要求保留 provider 与完整模型 ID，不以显示名猜 Provider。现状：目录映射由 `agents/catalog/model_catalog` 保留完整 ID；同名 provider 的独立选择没有独立测试。归属：`provider-opencode` + 目录映射。结论：`部分`。
6. **精确 Turn 历史读取是条件能力。** `session-history` 只对已验证支持原生分页的 Provider 要求传递指定 Turn 范围；无该能力时明确报告不可用，不静默退回全量回放。现状：Claude 当前为完整回放，Codex 有分页/精确 Turn 探针；其他 Provider 不应被推断为支持。归属：各 Provider 适配器 + `session-history`。结论：符合公共条款，未发现私有假设泄漏到公共层。
7. **关闭失败保留主错误。** `acp_catalog::with_catalog_session` 在发现失败且关闭也失败时，以 `refresh_agent_models` 为主错误并附加 `agentTransportFailed`；不把关闭失败改写成成功。与结构化错误传播规则一致。

## Antigravity 替换检查

方法：对公共 delta（`connection-preparation`、`intent-selection`、`provider-protocol`、`provider-runtime`、`provider-sessions`、`session-history`、`session-interactions`、`turn-admission`）逐行检索厂商名、私有方法、Hook、原生模式、私有字段和隐含强制时序；厂商名只允许出现在 REMOVED Requirement 及其 Migration 说明中。

| 检查项 | 结果 |
| --- | --- |
| 厂商名称出现在公共生效条款 | 0 处；`Claude`/`Codex`/`Cursor`/`OpenCode` 只出现在 REMOVED 标题与迁移说明。 |
| 私有方法 / Hook / 原生模式 | 公共条款未强制 `_session/steering`、`UserPromptSubmit`、`boundaryId`、`idleBehavior`、`session/delete` 等私有机制；这些只在 `provider-claude`/`provider-codex`/`provider-cursor`/`provider-opencode`。 |
| 私有字段 | 公共 `provider-protocol` 只要求把已验证的 MCP 调用身份附加到 ACP tool call 的 `_meta`；`_meta` 是 ACP 标准扩展位置，未绑定某家字段名。 |
| 隐含强制时序 | 公共条款只要求“首条 Human 消息接纳时才创建正式 Sdable Session 与 Turn”、派发前确认配置/工具范围；允许发现阶段打开原生会话。Antigravity 的“回复结束线索 + 待处理追加”可按适配器证据映射到 `turn-admission` 的 Steering 资格与 Host 结算，不被要求提供 Sdable 的 commit RPC。 |
| 范围读取 | `session-history` 只对已验证支持原生分页的 Provider 要求精确 Turn；Antigravity 若只支持整段回放，可明确报告不可用，不被强制实现分页。 |
| 权限模式 | `intent-selection` 要求每个 Provider 声明可用的原生表示；缺原生自动 reviewer 时在派发前拒绝 `approveForMe`。Antigravity 可声明自己的表示，公共层不按品牌推断。 |

结论：公共条款未发现必须由既有四家之一实现的私有假设。唯一需要后续留意的是 `provider-protocol` 的 MCP 归属只提供 `_meta` 一种公共附着位置；若 Antigravity 的调用归属不以 ACP tool call 形式暴露，应按新证据修订该公共条款，而不是在适配器里另造第二归属通道。该事项记录为未来决策，不在本 Change 修改冻结 delta。

新旧归属对照（摘录）：

| 旧归属（Current） | 新归属 |
| --- | --- |
| `connection-preparation`「预会话能力发现不建立 Conversation Session」 | 公共「模型发现按调用作用域交接原生资源」+ `provider-claude`/`provider-cursor` 的本家发现与清理 |
| `connection-preparation`「外部环境变化被准确探测并提供最小修复」 | 公共「显式探测按实际来源更新入口」+ `provider-codex` App 声明入口 |
| `connection-preparation`「Agent 接口大版本仅在显式接入或刷新时确认」 | 公共「按所属接入的版本记录选择原生接口」+ `provider-opencode` |
| `provider-protocol`「OpenCode 按已确认的大版本读取模型与能力」「OpenCode 模型选择展示服务提供方」 | `provider-opencode` 对应 Requirement |
| `turn-admission`「Steering 可用性按实际连接的协商契约确定」 | 公共「同轮投递资格绑定当前连接与目标 Turn」+ `provider-codex` |
| `turn-admission`「已接纳消息按当前 Turn 能力引导或排队」 | 公共「同轮输入按原认领结算与恢复」+ `provider-claude` |
| `session-history`「原生历史按请求范围读取」 | 公共「原生历史按绑定与请求范围返回」+ `provider-codex` |
| `session-history`「Agent-owned input replay is bound to accepted Core facts」 | 公共「回放的用户输入绑定 Core 已接纳提交」+ `provider-cursor` |

## 与四个 active Change 的承诺核对

四个 Change 均通过各自 strict 校验，但都使用当前 `openspec/specs/` 中不存在的 capability 名（`agent-conversation`、`agent-connection`、`agent-input-presentation` 等），且任务尚未全部完成或未推广 Current。因此它们只能作为未推广差量引用，不能当作本次实施基线。

| Change | 与本 Change 重叠 | 未推广差量（单列） |
| --- | --- | --- |
| `deliver-steering-at-native-boundaries` | 其 MODIFIED「Steering 可用性…」「已接纳消息按当前 Turn 能力引导或排队」由本 Change 的 turn-admission 新公共条款与 provider-codex/claude 承接；coverage 表中的安全边界、未知/未消费、真实 Codex/Claude 探针被复用。 | ADDED「同轮输入在原生安全边界消费并保留回放身份」、ADDED「已验证执行用时与原 Core Turn 同步持久化」不在本 delta；其任务已勾选但未推广 Current。 |
| `freeze-agent-initialized-capabilities` | 其 MODIFIED「Steering 可用性…」与新公共 turn-admission 条款同义；初始化能力事实与本次 provider-protocol 能力矩阵相邻。 | MODIFIED「连接层以 ACP 为唯一协议并按协商结果启用能力」、ADDED「Agent 在单次应用运行中固定首次成功初始化的能力」不在本 delta；未推广。 |
| `restore-shared-turn-feedback` | 其 MODIFIED「Agent input preserves user and Harness source boundaries」与本 delta 的同名 MODIFIED 条款是同一语义；本 delta 的 provider 输入编码条款承接其原生映射的公共结果。 | 原生映射分离指令/上下文/正文、同会话下一轮指令、Hook 交付、原生输入跨重开等 Scenario 仍在其 B 组任务中未完成；其 ADDED「Agent 原生时间按当前传输与身份投影」不在本 delta。 |
| `unify-agent-history-read-contract` | 其 ADDED「历史读取模式按当前能力协商并隔离授权」「公共历史分页契约从共同语义提炼」与本 delta 的 session-history 两条 ADDED 部分重叠；本 delta 采用更简的公共绑定/范围表述，不复制其 v2 协议细节。 | 其 C.2–D.4（Claude 真实分页、OpenCode/Cursor 完整回放、前端代次/交错读取）未完成；「历史读取模式按当前能力协商并隔离授权」未进入本 delta。 |

本次没有把上述任一差量写入 Current，也没有删除或改写它们的文件。后续若其中一项收口推广，必须重新核对它是否与本 delta 产生同一能力的双重权威。

## 四个 Scenario 的证据生产者 / 业务决定者 / 真实消费者

1. **前一段回复结束但尚无本条追加的位置依据**（`turn-admission`）。
   - 生产者：Provider 适配器从原生流/屏障取得前一段回复结束与可用位置；`agent_runtime/steering/output_barrier.rs` 维护输出屏障。
   - 决定者：Host 在 `commands/session/session_message_steering.rs` 结算原认领，并在 `agent_runtime/steering.rs::commit_boundary` 后放行原生等待；未取得属于该认领的位置前不发布聊天锚点。
   - 消费者：Core `message_steering::settle_steering_message` 持久化唯一结算；聊天历史读同一位置。验证：`steering/boundary_tests.rs::pending_steering_retains_history_ownership_after_the_turn_guard_is_released`、`steering/delivery_tests.rs`。
   - 结论：证据生产与业务结算分属适配器与 Host，未发现页面或传输层替代决定者。

2. **能读取当前模型但会话只允许查看**（`connection-preparation`）。
   - 设计中的生产者：Provider 适配器返回当前模型/档位并声明该作用域只读。
   - 决定者：Host 应把只读范围投影给页面；页面只展示、不提交变更。
   - 真实消费者：Composer/Settings 的只读控件。
   - 现状：Host 已有配置读取与 `verify_prompt`，但无“只读作用域”事实；页面只以 `modelSelectionEnabled` 隐藏旧会话选择。结论：证据链尚未闭合，保留为待验证差量（见接口审查发现 1）。

3. **模型可选但正式会话仍使用原值**（`turn-admission`）。
   - 生产者：Provider 适配器在正式会话回读 `currentValue` / `config_option_update`。
   - 决定者：Host `acp_session_config.rs::verify_prompt` 在 `acp_transport.rs:152` 写出 Prompt 前核对；不符即返回 `agentSessionConfigFailed`。
   - 消费者：Composer 保留原输入与可重试选择；原会话身份不变。验证：`cursor_tests.rs::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`、`acp_session_config/tests.rs`。
   - 结论：生产、决定、消费三层均有实际代码与邻近测试，未发现页面自行改写配置。

4. **资源交接后旧草稿页面卸载**（`provider-runtime`）。
   - 生产者：Host 草稿 transport 在 `prepare_draft_transport`/`prepare_draft_model` 记录占用。
   - 决定者：Host `claim_prepared_draft` 在首发送达时把占用交给正式会话；`discard_draft_transports` 只处理仍属于原草稿的占用。
   - 消费者：正式会话继续使用同一原生绑定；旧页面清理不会关闭已交接连接。验证：`cursor_tests.rs::cursor_draft_model_session_is_handed_to_the_first_turn`、`acp_turn_session/tests.rs` 的草稿释放用例、`agent_connection/mod.rs` 的 `discard_draft_transports` 调用点。
   - 结论：所有权在 Host 内闭合，页面卸载不是第二资源所有者。

## 未验证范围

- 未重新执行 `coverage.md` 中列出的 Core/Host/前端/真实 Agent 测试；这些是既有验证入口与相关 Change 已记录的结果，不能由本次文档检查推断为全部通过。
- 未运行完整 `pnpm test:full`、前端构建、原生 App、连接器安装/发布或真实 Antigravity 接入。
- 未验证只读查询作用域、同一草稿迟到参数隔离、旧扁平配置拒绝、OpenCode 同名 Provider 选择；它们保留为待验证差量。
- 未推广 Current、未归档任何 Change、未推断 Definition 确认、Human Accept、合并或发布。
