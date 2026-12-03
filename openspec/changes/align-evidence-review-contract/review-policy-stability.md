# 已完成复核跨规则升级保留

日期：2026-10-14。基线：`a24fccdb729f1292dd2aca312a99d27c199d81f9`。阶段：两批实现、独立 CR 与主 Agent 工程验收已完成，原多记录选源 P2 已关闭。保留两项既有夹具失败，以及原生 App 和真实旧格式迁移后的 Accept 验证缺口。

## 问题归集与原因

| 同一根因的表现 | 触发与证据 | 责任边界 |
| --- | --- | --- |
| 已完成代码及 R 结论变为历史/未验证 | 原 Ready Change 的评审保存 `evidence:abd1e700...`，后续 App 增加作者 summary 要求后规则变为 `evidence:b078e285...`；工作区仍为评审时洁净的 `4988f001...`。原生详情返回 `Review used an earlier evidence policy` | Core `EvidenceStore` 已完成结果适用性；Host 仅投影 |
| 已 Ready 的 Candidate 无法进入验收检查 | `AcceptPresentedBasis::for_current` 使用相同 `review_is_applicable`，规则差异导致 `changeAuthorityRejected`，没有改变持久 Stage | Core Candidate 与 Accept 的既有消费链 |
| 会话轻量导航直接判历史 | `evidence_review_projection` 仅凭当前规则摘要差异投影 historical，未读取完整材料 | Host 轻量投影保持 unknown，完整判定归 Core |
| CR 发现：放宽后多份历史结果改选来源 | 旧规则过滤曾允许同一输入先后留下 A/B；`completed_review_for_input` 对 SessionId 的 BTreeMap 逆序取首，SessionId 实为 SHA-256。去掉 policy 过滤后可从 B 改选 A，但当前 Candidate/Accept 仍精确绑定 B | Core 汇聚 Candidate、Evidence、ReadyRequest 的统一只读选源；本次引入的同源回归，第二批修正 |

最早错误边界是把记录评审来源的规则身份同时用作所有已完成结果的当前有效性门禁。规则升级只说明新轮次采用不同规则，不能据此推断旧规则有缺陷。本次统一修正该消费语义，不扩大到目标 Git、Session 历史恢复、材料变化策略或其他失败。

## 唯一 Spec 归属与最小实现边界

- Current `trusted-evidence-candidate-gate` 的「Requirement 使用当前选中材料综合复核」原文包含规则变化拒绝旧结果；本次通过现有 `align-evidence-review-contract` 的完整 MODIFIED Requirement 提出差量，不直接推广 Current。
- 同一 Change 维护「Agent 语义复核绑定精确输入和规则」、「Ready 请求提交与结果查询分离」及「详情持续展示代码复核摘要」的相应完整条款；Ready/Accept 的「Ready 来源于精确密封的 Candidate」由 `allow-accept-after-basis-change` 单一持有，本轮同步其相关场景，不新建重叠 delta。
- 复用现有 `ReviewInput` 语义比较、`EvidenceReview.result`/failure、Candidate review basis、ReadyRequest 与 AcceptPresentedBasis。完成结果的适用性不依赖当前 policy；没有完整结果、执行失败或输入不匹配仍不可成为适用完整结果。
- 原 `policyDigest` 保留为不可变溯源，Candidate 仍校验它与绑定的原 Review 一致；禁止把旧 digest 改成当前 digest，或改写原 verdict、summary、限制、历史回执及持久 Stage 来消除失败。SQL/JSON 格式与字段语义保持不变，本轮不注册数据迁移。
- 新建复核使用当前规则；未完成轮次提交新结果仍走现有身份、当前规则、完整报送与输入接纳。本轮不新增旧规则执行器、规则兼容表、撤销系统或自动重审机制。已完成结果的消费与新结果的接纳不可通过调用端补丁混为一谈。
- Host 完整投影消费 Core，轻量投影没有足够材料时保持 unknown；删除已完成结果的平行旧 policy 门禁。UI 复用现有 current/historical/unknown 投影，不新增状态。
- 第二批在最近的 Core 事实汇聚边界统一选源：当前 Candidate 的精确 `CandidateReviewBasis` 优先；未有当前 Candidate 时使用已有 Ready 请求实际受理来源。提取并复用 Candidate/Review 纯身份匹配，Accept 的 Action/Human 执行资格留在原 owner。多份记录缺少唯一来源返回既有结构化错误，不增加 Schema、顺序字段、policy 优先级或 UI 选源分支；单份历史结果继续可用，真实输入变化后的新轮次不被旧 Candidate 抢占。
- 本次属于既有实体规则修正，无新增运行时控制面、跨模块协议或恢复机制。现有不可变评审来源、精确 Candidate 和事务/恢复是足够的最小执行模型，无需引入外部框架。

## 逐 Scenario 验证计划

下表记录本次触及的 Scenario 及对应验证边界，实际命令与结果见后文。其他既有 Scenario 原文及历史证据保留；有范围重叠的旧 coverage 只作为原阶段记录。

| Change | Capability | Requirement | Scenario | 最小验证路径 | 状态 |
| --- | --- | --- | --- | --- | --- |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 相关材料变化拒绝旧结论 | Core 对 Requirement、选中绑定、Human 意见、Attempt 与材料变化的拒绝；原结果保留 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 已完成复核跨规则升级继续适用 | 旧规则正式结果序列化回读、同输入复用、不改原规则/summary/限制 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 规则升级不重审相同输入的正式否定 | 完整代码/R 否定保留；缺失/失败不获得完整结果资格；Host Ready 复用 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 重复请求与系统失败 | 同输入复用及现有失败恢复边界 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Agent 语义复核绑定精确输入和规则 | 新轮次与未完成轮次保留接纳边界 | 当前规则新轮次、旧未完成轮次拒绝新报送与结构化错误 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | ready-acceptance | Ready 请求提交与结果查询分离 | 复核输入在执行期间变化 | 提交接纳与已完成结果消费分别验证 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | change-workspace-presentation | 详情持续展示代码复核摘要 | 规则升级后读取已完成结论 | Host 摘要、R 与详情同源；会话轻量导航 unknown；现有 UI 消费回归 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | change-workspace-presentation | 详情持续展示代码复核摘要 | 历史结论与适用性未知 | 输入变化保持 historical；读取失败保持 unknown | Core/Host focused 通过；真实旧规则升级及原生未验 |
| align-evidence-review-contract | storage-compatibility | Evidence 短摘要与 admission 退役经过显式版本转换 | 快照与回执身份经过版本转换 | 既有历史来源、原规则身份与缺失 summary 在读取/重启后保持；不改转换代码 | 生产 SQL 回读通过；历史转换未重跑 |
| allow-accept-after-basis-change | ready-acceptance | Ready 来源于精确密封的 Candidate | 旧代码通过不能授权新材料 | Core Candidate/Review 原身份及新材料拒绝 | Core/Host focused 通过；真实旧规则升级及原生未验 |
| allow-accept-after-basis-change | ready-acceptance | Ready 来源于精确密封的 Candidate | 规则升级保留原 Ready 与验收依据 | 生产持久重启回读、Core/Host Accept 检查保留原 basis，其他真实阻断不放宽 | Core/Host focused 通过；真实旧规则升级及原生未验 |

第二批新增 Scenario：

| Change | Capability | Requirement | Scenario | 最小验证路径 | 状态 |
| --- | --- | --- | --- | --- | --- |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 同一输入的多份历史复核保持精确来源 | 反向 SessionId 的 A/B，Candidate 绑定 B；SQL 重开、代码/R/Ready/Accept 同源且无写入 | 第二批 Core/Host focused 通过；原生未运行 |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 未密封材料复用最近有来源的完整复核 | 无 Candidate 按既有请求来源选最近否定；Rework 新输入不被旧 Candidate 抢占 | 第二批 Core/Host focused 通过；原生未运行 |
| align-evidence-review-contract | trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 多份历史复核来源无法唯一确定 | 单份缺源仍复用；多份缺源/并列/破损绑定结构化拒绝且不自动重审 | 第二批 Core/Host focused 通过；原生未运行 |
| align-evidence-review-contract | change-workspace-presentation | 详情持续展示代码复核摘要 | 多份历史结果的摘要与验收同源 | 完整摘要/详情与 R 共用 Core 选源；错误保持可见 | 第二批 Core/Host focused 通过；原生未运行 |
| allow-accept-after-basis-change | ready-acceptance | Ready 来源于精确密封的 Candidate | 多份历史复核不切换 Ready 验收依据 | 实际 Host preflight、Core 展示与精确 Review basis 一致 | 第二批 Core/Host focused 通过；原生未运行 |

真实 Agent 路径应观察新轮次正式提交、已有结果的查询/复用及准确来源；原生 App 应单独观察旧规则 Ready 的结论展示与验收检查。只能在隔离验证数据上执行，不修改用户现有 Change 的记录，不自动执行 Human Accept。若所需 Connector/原生环境不可用，保存准确前提、失败及未运行层；边界测试不替代这些证据。

## 执行顺序与验收

1. 主 Agent 完成 Spec、coverage、严格校验和 Spec commit。
2. `gpt-6.1-sol` 在同一隔离 worktree 实现 Core/Host 及最小相关验证，拥有本次实现文件；禁止扩大修复到无关既有失败。
3. 全新上下文 reviewer 只读审查最终 diff、Spec、生产调用链与证据；发现同源问题先归集，再统一修正。
4. 主 Agent 独立验收关键生产边界与实际验证记录，审查 staged diff 并确保本次独立 commit。

本流程是外部 manual-governed 工程工作，不创建 SDable Definition 确认、Human Accept、Current 或发布事实。用户现有 App 与真实项目数据不因这次施工自动更新。

## 实际验证记录

Spec 阶段已执行：

- OpenSpec CLI（主 checkout 已准备的安装）分别执行 `validate align-evidence-review-contract --type change --strict --json --no-interactive` 和 `validate allow-accept-after-basis-change --type change --strict --json --no-interactive`：均 exit 0、valid=true、issues=[]；历史读取条款同步后主 Change 已再次通过。
- 对 5 个修改的 delta 文件按完整 Requirement/Scenario 地址与基线比对：原 176 个 Scenario 全部保留，新增 5 个；本表 11 个唯一地址均存在，覆盖所有新增场景。
- `node quality/run-test-plan.ts coverage`：exit 0，读取 1676 个 Current Scenario，其中 47 个无 Definition。Current 与 Catalog 均未修改，因此该计数是本次保留的既有范围，不是 Proposed 新场景的测试通过证明。输出：`.test-results/review-policy-stability/spec-coverage.log`。
- 隔离 worktree 最初缺少 `ajv` 与 `@sdable/node-operations` 依赖引用；只链接主 checkout 已有各 workspace 的 node_modules 后，同一 coverage 命令通过，没有安装、修改依赖或产品修复。
- 新增文档链接、修改范围和 `git diff --check` 通过；本阶段只有 active Proposed 文档改动，Current、产品实现及真实数据均未改动。

### 实现上下文的实际验证

Core `review_is_applicable` 仅按完整 result、无 failure 与精确语义输入判断完成结果。原 policy 保持来源；`review_input_is_current` 与新结果接纳仍要求当前规则。Host 完整投影复用 Core，轻量导航保持 unknown。Candidate 与原 Review 的 policy/result/semantic digest 一致检查保留。没有新 Schema、迁移、兼容表、撤销系统或自动重审。

下列命令实际执行，Cargo 使用本 worktree `target/`，原始日志均在 `.test-results/review-policy-stability/`。未运行完整 Core/Host 套件或前端构建。

| 实际命令 | 结果 | 原始日志 |
| --- | --- | --- |
| `CARGO_TARGET_DIR="$PWD/target" cargo test --manifest-path crates/sdable-core/Cargo.toml evidence::review -- --nocapture` | exit 0；19 passed、0 failed、0 ignored | `core-review-final.log` |
| 同上 Core 入口，filter 为 `candidate::tests` | exit 0；8 passed、0 failed、0 ignored | `core-candidate.log` |
| `CARGO_TARGET_DIR="$PWD/target" node tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features evidence_review -- --nocapture` | exit 0；28 passed、0 failed、2 ignored | `host-review-final.log` |
| 同上 Host 入口，filter 为 `commands::acceptance_preflight::tests` | exit 0；15 passed、0 failed、0 ignored | `host-preflight.log` |
| 在 `apps/desktop` 使用已有浏览器缓存执行 `node ../../quality/node_modules/@playwright/test/cli.js test --config ../../quality/playwright.config.ts evidence-review-result.spec.ts` | exit 0；6 passed | `ui-review-result-final.log` |
| 本 worktree 已准备 OpenSpec CLI 分别严格校验两个 Change | 两项 exit 0、valid=true、issues=[] | `openspec-align.log`、`openspec-accept.log` |
| `node quality/run-test-plan.ts coverage` | exit 0；Current/Catalog 未改，仍为 1676 个 Current Scenario、47 个无 Definition | `implementation-coverage.log` |

新增/调整的邻近测试证据：

- `evidence/review/policy_tests.rs` 证明旧规则代码通过、代码否定、R 否定均选回原 Session，原理由与缺失 summary 保留；Requirements、选中绑定、Evidence、Attempt、材料、Human 意见变化仍拒绝；缺失/failed result 不适用；旧未完成轮次新报送返回 `evidenceReviewStale` 且不改记录，新轮次记录当前规则。
- `evidence/review/persistence_tests.rs` 通过实际 SQL `AuthorityRepository` 保存并反复重开读取三种正式结果，原 policy 与 summary=None 保持，读取不改 EvidenceStore；既有保存失败原子回滚与重试继续通过。历史格式转换代码未改，其全量逐段测试本轮未重跑。
- `candidate/tests.rs` 证明旧规则结果可密封并消费实际 `AcceptPresentedBasis`，R 否定限制保留；伪造 Candidate 当前 policy 与原 Review 不一致仍拒绝；旧来源的新 Ready 请求保持 source identity，Human blocker 仍阻断。
- `acceptance_preflight/tests/review_policy.rs` 证明持久 Ready/Candidate 数据库两次关闭/重开后，实际 Host preflight eligible，`presented_basis_for_plan` 返回原 policy basis；Change、Evidence、Candidate、Action 快照未改；目标 dirty 仍拒绝。同责任族既有成功、失败、恢复和目标变化测试全部通过。
- Host settlement/summary/R 测试证明三种旧结论继续复用，真实材料变化 historical、读取失败 unknown；轻量导航新旧 policy 都 unknown。现有浏览器 fixture 6 项证明同源详情、摘要缺失、R 否定独立呈现与读取失败恢复，它不执行原生 IPC 或真实 Provider。

执行失败及纠正原样保留：首次 Host 编译因隔离目录缺打包 OpenSpec 资源停止（`host-review.log`）；只读复制主 checkout 既有 OpenSpec/notices 到隔离目录并从本 worktree 源码重建 MCP sidecars（`runtime-prepare.log`），未安装依赖或修改主资源。第二次编译发现新增测试误用 `AuthorityStore.change`（`host-review-retry.log`），改用既有 `changes()` 后最终编译/运行通过。首次 UI 命令工作目录不正确而解析失败（`ui-review-result.log`）；第二次 filter 无匹配（`ui-review-result-retry.log`）；最终采用正确 frontend cwd 与文件名 filter 通过，没有修改断言或跳过测试。

定向 rustfmt、`git diff --check` 与本次文件行数检查通过；修改/新增行为文件均小于 900 物理行，最大为既有 preflight test owner 843 行。编译既有 unused/dead-code warnings 保留，未扩张修复。

Host focused 的 2 ignored 分别为真实 ACP/MCP 和原生 live 测试；实现上下文没有执行它们。主 Agent 后续执行的真实 ACP/MCP、独立 CR 与最终验收记录见后文；本节不以 focused/fixture pass 推断真实 Agent、原生 App、Human Accept、Current 或发布。

### 主 Agent 独立执行（实现 `6ddaf0b9f561df31a6c7a17bb19397a8cdd2cdb1`）

施工上下文完成 Cargo 后，主 Agent 使用同一最终源码生成的 `target/debug/deps/sdable_desktop_lib-e07180aa9939c87d`，单独执行以下入口。测试只操作隔离 fixture；真实项目与已安装 App 没有写入。

| 实际入口与参数 | 结果 | 原始日志 |
| --- | --- | --- |
| `agent_runtime::evidence_review_submission_live::codex_reviewer_submits_bound_result_through_real_mcp --exact --ignored --nocapture --test-threads=1`，配置既有 `SDABLE_CODEX_ACP_CONNECTOR` 与 `SDABLE_CODEX_EXECUTABLE` | exit 0；1 passed、0 failed、0 ignored；33.40 秒 | `real-agent.log` |
| `commands::acceptance_preflight::tests::review_policy::old_policy_ready_uses_original_basis_for_actual_preflight_without_writes --exact --nocapture --test-threads=1` | exit 0；1 passed、0 failed、0 ignored；4.88 秒 | `root-accept-preflight.log` |

真实 Provider 使用已安装 `@sdable/codex-acp@1.12.0-sdable.1`，Codex executable 为既有 standalone `0.155.0-aarch64-apple-darwin` 安装；MCP bridge 来自本次 worktree 源码。该既有测试固定 Provider model=`gpt-6-sol`、effort=`low`；用户指定的施工上下文使用 `gpt-6.1-sol`，两者分别记录。

实际观察为 `authenticated_mcp_calls=1`、`persisted_review=true`、`codebase_approved=true`、`requirement_verdicts=1`。Agent 自行阅读临时项目并通过真实 ACP/MCP 提交完整结果，回执包含实际 Ready request 身份；生产 SQL owner 重开后，Host 消费同一结果，随后模拟的传输中断不覆盖已提交结果。该路径没有证明原生 App/Ready，也没有执行真实 App 升级；跨旧规则的肯定、否定、SQL 重开与 Candidate/Accept 适用性由前述 Core/Host 回归另证，不能把两个层次混称一个原生闭环。

原生层前提检查：测试配置中的 Registry 为 `http://127.0.0.1:4873/`。主 Agent 执行 `curl --connect-timeout 2 --max-time 3 --silent --show-error --fail http://127.0.0.1:4873/-/ping`，exit 7，连接立即拒绝。隔离 worktree 也尚无已构建的 `previews/tauri/.runtime/stage/preview-tauri/cua-driver`。完整 `evidence-review-live-native` 依赖经验证的 Connector 安装与 Host-owned Cua 路径，本轮未运行；没有扩大到交付环境修复，也未改用真实项目伪造原生通过。

### 首轮独立 CR 与第二批边界

独立 reviewer 在全新上下文只读审查 `a24fccdb7..6ddaf0b9f`、11 个触及 Scenario 与实际日志，报告 1 项 P2：`review.rs:372` 放宽适用集合后，历史 A/B 可同时匹配，按 hash SessionId 逆序选择会让代码/R 改选 A，而精确 Candidate/Accept 保留 B。没有报告其他本次引入的问题。主 Agent 不接受该版本为最终工程结果，先补 delta 与五个 Scenario，再由原 `gpt-6.1-sol` 统一修正并复审。

同时保留一项既有验证限制：旧 policy 测试以当前格式记录设置历史 digest，没有执行真实旧格式迁移后 Candidate 的 Accept；历史转换保留原 semanticInputDigest，而当前接受检查重算 digest 的既有格式边界不在本轮新增修复范围。不把当前格式 fixture 或真实新轮次提交当作旧格式转换的证明。

第二批 Spec 校验已执行：两个 Change 的 `validate --type change --strict --json --no-interactive` 均 exit 0、valid=true、issues=[]；三个本次修改 delta 的原 151 个 Scenario 全部保留，新增 5 个后共 156 个；总验证表 16 个完整地址唯一且可解析。`git diff --check` 通过。本次提交在第二批实现之前，仅修改 Proposed、coverage、任务与实际证据记录。


### 第二批实现与实际验证（统一历史选源）

在 Spec commit `78443135c134b7fa31f22854509c9fedbdf74d98` 之后实施。唯一集合选源迁移到 Core `WorkSet::completed_review_for_input`，Evidence owner 继续负责单记录完整结果/精确语义适用性。已有精确 Candidate 通过 `CandidateRecord::applicable_review` 验证原 Review/policy/result/digest；这段纯匹配同时供 Accept 使用，Action 状态与 Human blocker 仍在 Accept 消费方检查。只有陈旧语义的 Candidate 不遮蔽新输入；多个真正适用 Candidate 或破损当前来源保留既有结构化错误。没有当前来源时按既有 ReadyRequest 的实际受理时间选唯一最近完整轮次，保留正式否定；单份缺历史请求来源可复用，多份缺源/并列/失配不猜测、不自动重审。

生产调用方已统一：Core R 读投影经 WorkSet 选源；Host 分页前代码摘要与 Ready 复用使用同一入口；Accept 复用相同 Candidate 纯匹配。读投影中的 Candidate 同样核对选中 Review，不能继续按材料指纹取得另一份历史 Candidate。旧 Evidence 集合选源及未使用的集合 reason 入口已删除；既有单记录测试仅保留明确 `cfg(test)` 的唯一结果 fixture helper，出现多份匹配会断言失败，不承载产品选源。未增加持久字段、迁移、顺序字段、policy 优先、UI 规则或 Source 缓存。

最终实际命令和结果（原始日志仍在 `.test-results/review-policy-stability/`）：

| 实际入口 | 结果 | 日志 |
| --- | --- | --- |
| 隔离 `CARGO_TARGET_DIR` 下 Core Cargo test，filter=`review_selection` | exit 0；5 passed、0 failed | `core-final-review_selection.log` |
| 同上，filter=`change_read_projection` | exit 0；3 passed、0 failed | `core-final-change_read_projection.log` |
| 同上，filter=`candidate::tests` | exit 0；8 passed、0 failed | `core-final-candidate-tests.log` |
| 同上，filter=`evidence::review` | exit 0；19 passed、0 failed | `core-final-evidence-review.log` |
| 同上，filter=`acceptance::tests` | exit 101；10 passed、1 failed | `core-second-acceptance-tests.log` |
| 同上，filter=`projection::tests` | exit 101；28 passed、1 failed | `core-final-projection-tests.log` |
| test application-build-context 入口执行 Host Cargo test，filter=`evidence_review` | exit 0；29 passed、0 failed、2 ignored；含最后补强的错误 envelope 断言 | `host-final-envelope.log` |
| 同上，filter=`commands::acceptance_preflight::tests` | exit 0；15 passed、0 failed，36.99 秒 | `host-final-preflight.log` |
| 两项 active Change 的严格 OpenSpec validate | 均 exit 0、valid=true、issues=[] | `second-openspec-align.log`、`second-openspec-accept.log` |
| `node quality/run-test-plan.ts coverage` | exit 0；Current/Catalog 未修改 | `second-coverage.log` |

上表按实际 filter 记录，可能包含重叠测试，不能累加为独立覆盖总数。第二批未重跑无变化的前端浏览器 fixture、完整 Core/Host 或前端构建。

关键新增证据：

- Core 同输入 A/B 使用不同 policy、不同 code/R/summary/限制，交换 SessionId 字典序后均保持 Candidate 绑定的 B；R 和 Accept basis 同源且记录不改。Action 新增 Human blocker 后阅读仍选 B，而 Accept 继续拒绝。
- 无 Candidate 按 Ready 请求实际受理时间选择最近否定，改变受理顺序也按该事实选源；缺失来源、时间并列、请求/执行失配、破损 Review 引用/policy、多个适用 Candidate 均拒绝。单份缺来源仍可读取；另有不适用历史 Candidate 时，唯一真正适用的 Candidate 及其读投影不被阻断。
- 同材料 Human 意见、Requirement、选中 Evidence 改变，以及 Rework 清除记录 basis 后的新材料，都允许新完整轮次，不回退旧 Candidate。
- Host 摘要分页与 `completed_before_ready` 消费绑定 B 的原 Review，保留 R 否定；歧义在 reviewer admission 之前返回错误。测试核对 WorkSet 生产的 `evidenceReviewSession` code、诊断和原 typed envelope，由 ErrorInput 原样持有；后续投影 scope 保留同一 errorId/code。
- 实际 SQL preflight fixture 添加字典序更大的另一份正式历史否定 A，并保留其独立 Ready 请求因果来源。数据库两次关闭/重开后 WorkSet 与实际 Accept preflight 均继续消费 B，业务快照不改，目标 dirty 仍阻断。
- 真实 ACP/MCP 共享 fixture 的 SQL 重开消费断言已接入生产 WorkSet 选源，并核对 selected Session 等于真实提交 Session。最终 test binary 的主 Agent 复跑结果见末节；本节不替代真实路径证据。

两项非阻塞既有失败归为同一组，未修复或跳过：`acceptance::tests::click_basis_binds_exact_presentation_scope_and_recovery_plan` 在 `acceptance/tests.rs:141`、`projection::tests::projection_nests_accept_progress_under_its_change_runtime` 在 `projection/tests.rs:244` 均在反序列化 fixture 时失败：`missing field summary`，尚未进入本次修改的消费逻辑。两个完整测试文件及 CodebaseVerdict/ReviewResult 的 summary 解码定义与任务基线 `a24fccdb7` 字节核对相同，证据为 `baseline-acceptance-fixture.log`；不将两组 suite 报成通过。

施工中的首次编译/fixture 接线失败原样保留：`core-selection.log` 为提取后变量接线与 SessionId 格式化错误，修正为保留原 basis clone 及使用 as_str；`core-selection-retry.log` 为新 fixture 缺 Implement step；`core-selection-final.log` 为新 fixture 未结束上一 ImplementChange objective。修正为遵循已有 Action step 与正常结束前轮目标后，最终选源 5 项通过（含后来补齐的 Evidence 变化与破损源分支），没有调整产品断言或放宽生产校验。

最终定向 rustfmt、`git diff --check` 与文件行数检查通过；新增生产选源文件 144 行，邻近测试 530 行，所有本批修改行为文件小于 900 物理行。主 Agent 独立重新核对五个 delta：基线 176 个 Scenario 全保留、最终 186 个（新增 10），16 个计划地址唯一且精确可解析，errors=[]。Current、Catalog、历史格式转换与用户真实数据均未修改。

### 最终独立复审与主 Agent 工程验收

最终实现为 `65cbf2acc3896942379294922b3fb576862c91af`。主 Agent 在施工上下文释放 Cargo 后，使用该最终源码生成的同一 Host test binary 独立执行；验证只使用隔离 fixture，没有写入用户真实 Change 或更新已安装 App。

| 实际入口与参数 | 结果 | 原始日志 |
| --- | --- | --- |
| `agent_runtime::evidence_review_submission_live::codex_reviewer_submits_bound_result_through_real_mcp --exact --ignored --nocapture --test-threads=1`，沿用前述既有 Connector/executable | exit 0；1 passed、0 failed、0 ignored；33.50 秒 | `real-agent-final.log` |
| `commands::acceptance_preflight::tests::review_policy::old_policy_ready_uses_original_basis_for_actual_preflight_without_writes --exact --nocapture --test-threads=1` | exit 0；1 passed、0 failed、0 ignored；4.61 秒 | `root-accept-preflight-final.log` |

最终真实 Provider 回执仍为 `authenticated_mcp_calls=1`、`persisted_review=true`、`codebase_approved=true`、`requirement_verdicts=1`。这一版共享断言在生产 SQL 重开后实际调用新 `WorkSet::completed_review_for_input`，要求选回真实提交的 Session，再由 Host 消费原正式结果；它证明当前真实 Agent 提交到持久结果消费的路径，不证明真实旧格式升级或原生 Ready。多份旧规则记录、相反结论及 Candidate 原来源由 Core/Host 多记录和 SQL 重开回归分别证明。

主 Agent 另行执行两个 active Change 的严格 OpenSpec validate：均 exit 0、valid=true、issues=[]；按任务基线独立核对五个 delta，原 176 个 Scenario 全保留，新增 10 个后共 186 个，16 个验证地址唯一且可解析。最终 diff whitespace 检查通过；25 个修改/新增 Rust 行为文件均低于 900 物理行，最大为既有 preflight 测试 owner 的 843 行。Current、Catalog、Schema/历史迁移均未改；主目录仍是干净的 `init`/`a24fccdb7`。

独立 reviewer 在与施工分离的上下文中只读复审最终 `a24fccdb7..65cbf2acc`，确认原多记录选源 P2 已关闭，未发现新增阻断性问题。复审核对了统一生产入口、Candidate/Accept 纯匹配、变化输入与 Human blocker 边界、歧义在 reviewer admission 之前拒绝、16 个 Scenario 及原始日志；没有写文件或再次触发 Provider。两项扩大回归的既有缺 summary 失败也经核对，保留为失败。

主 Agent 接受本次有界工程结果：已完成正式结果按精确输入消费，规则升级本身不使它过期或触发重审；原肯定、否定和来源保留；多记录选源统一，真正的材料变化和 Accept 的独立阻断仍有效。原生前提在最终验收时再次只读复查，Registry 仍 exit 7、`cua-driver` 仍缺失，因此该层未运行。两项既有缺 summary 夹具失败、47 个 Current Scenario 无 Definition、未执行的真实旧格式迁移及原生 App 范围均保留，不把此结论写成全套绿色、原生通过、Human Accept、Current 推广、合并或发布。
