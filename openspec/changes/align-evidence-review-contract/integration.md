# 与后续 init 的整合

状态：整合实现与本轮验证记录完成，Proposed。整合基线为 init `5b56de3d3` 与本分支 `ef9a30409`。本记录不推广 Current，也不改变已记录的真实 Provider 和原生验收限制；完整 Catalog 的既有失败见下文。

## 已确认语义与统一问题清单

用户已确认：没有正式结果时的未提交、运行或传输失败，以及已保存结论失效，均采用本 Change 的 failed 与原诊断语义。有效语义拒绝继续使用 completed / continue 和具体补证意见；请求失败不自行结束可继续的 ImplementChange。

| 边界 | 现象与原因 | 统一处理与 owner | 验证 |
| --- | --- | --- | --- |
| Host 结果交付 | 同一失败在两分支分别成为补证缺口与系统失败；存在两个同名工具工厂；事务外取得的 basis 可能在取得 Authority 所有权前失效 | 保留一个绑定提交入口，组合 init 的实际调用者、Ready 请求及停止准入与本 Change 的精确 Turn、原诊断、完整回执及持久结果优先规则；提交和消费均在同一 Authority 读取边界确认当前材料 | 正式工具生产者、事务保存、结算与 Ready 消费；成功、无结果、失效、纠正及重试 |
| Core 接纳 | init 新增 Ready 来源与原子 Session / Review 接纳，本 Change 扩展结果与上下文 | 保留一请求一 reviewer 和不可变来源，精确语义输入复用既有 owner；Preview 变化不改变审核资格 | 来源幂等、来源冲突、停止、结果幂等及输入失效 |
| Project 版本 | 两分支各自占用 3→4，目标 payload 不同 | 保留 init 的既有 3→4 身份，新增 4→5；按来源校验实际记录、历史及导入，不推断缺失事实 | 逐段 SQL 转换、失败回滚、重新打开、二次执行与导入回读 |
| UI 导航 | reviewer 已进入只读 SubagentDetail，普通聊天 footer 不覆盖此入口 | 复用共享 Review 读取与 Modal，接到来源关联后的只读详情；保留 worker 草稿、附件、滚动及返回现场 | 折叠 reviewer、历史 reviewer、worker 与 Requirement 入口及晚到读取 |
| 结果状态投影 | 导航另行判断 failure / verdict 优先级、遗漏未绑定 Requirement，并把无结果且无活跃 Turn 解释为复核中 | Core 共享轻量结论规则；Host 共用活跃 Turn 与结果状态推导；导航不加载 Evidence 或会话正文，UI 仅翻译状态 | SQL 轻量读取、正式摘要与导航一致性；活跃、中断、持久结论、未覆盖需求及失败 |
| Preview 输入 | init 新增同一 BrowserContext / Page 的 Web Preview owner | 保留其运行与控制权边界；共享复核上下文只读取既有能力与运行事实 | 上下文投影、运行未知区分及已有 Web Preview 回归 |
| 原生验收准备 | 本 Change 的驱动仍调用 init 已移除的 Node / Provider 自登记入口；离线 fixture 还使用旧 begin_review 参数，且脚本按根会话查找已折叠 reviewer | 复用 Host 已登记 Node 的核验、资源票据准备和 owner 停止；fixture 通过当前 Action / Ready owner 保存来源，再使用实际子项入口；只适配本 Change 准备代码 | 类型检查、fixture 独立编译和既有资源协议验证；不启动原生 App，不将准备完成记为三入口验收通过 |

## 有限批次和文件所有权

主 Agent 负责本记录、delta、coverage、Host 提交与 Ready 编排、共享类型接线、Catalog、统一验证和提交。Core 子任务负责 EvidenceReview、Project layout 与导入及邻近测试；UI 子任务负责共享结果入口和相关浏览器测试；上下文子任务负责共享规则、Preview 输入及其邻近测试。共享文件先协调，不跨 owner 直接补丁。

1. 先统一 delta 与共享接口。
2. 在独立文件边界内完成 Core、Host、UI、上下文整合。
3. 执行定向契约、OpenSpec / coverage、Catalog Core / Host 和前端构建，以及相关浏览器与可用的真实 Agent 路径。已有失败保留，范围外问题仅记录。
4. 审查合并结果和 staged diff，形成整合 commit；再次核对 init 身份和干净状态后以 fast-forward 合入。

既有三项 Change 继续保有各自范围；最终 Current 推广必须合并完整存续 Scenario。本次工程整合不等于原生审核闭环、Ready、Human Accept 或发布。

## 本轮已执行的验证

本节仅记录本轮整合源码的实际运行，历史分支结果继续留在 [verification.md](verification.md)。日志位于忽略目录 `.test-results/review-result-integration/`；完整 Catalog 的冻结 material 与 Run ID 在下节单列。

| 检查 | 实际结果 |
| --- | --- |
| `openspec validate --all --strict --json` | 79/79 有效：38 项 Current、41 项 active Change；没有失败 |
| Proposed coverage 与 Current 存续核对 | 6 个 capability、45 个 Scenario 与 45 行逐场景映射对应；无丢失 Current Scenario，无失效本地链接 |
| Current coverage | Catalog coverage 生成成功；只证明映射可生成，不代表 Proposed 或全部实现通过 |
| Core Review | 13 passed、0 failed，含持久结果优先、未覆盖需求、精确输入及事务失败恢复 |
| Core storage compatibility | 80 passed、0 failed，含既有 3→4、新增 4→5、后置历史失败回滚和注册整链 |
| Core Project import | 13 passed、0 failed，含非空历史、业务回读、来源原件保留 |
| Core reviewer admission | 3 passed、0 failed，含实际 requester、停止恢复、事务失败及重试 |
| Core 轻量导航 SQL | 1 passed、0 failed；同一用例覆盖 6 类状态并重开与正式结果比较，保留 null / 空结果 / 布尔结论 |
| Host 复核边界 | 28 passed、0 failed，含正式提交、实际 SQL 失败、原诊断、持久结论优先、失效、Preview 与只读投影 |
| Host 升级及登记 | 升级 13 passed、登记 5 passed；覆盖 1→5 完整链、失败恢复、未登记 5→6 拒绝和停止互斥 |
| 导航与入口浏览器 | 16/16 passed；Rail Node contract 7/7 passed；具体属于 React + 受控 IPC fixture |
| TypeScript | 4 projects / 689 sources passed，包含更新后的原生验收准备代码 |
| 离线原生 fixture | 通过既有构建入口独立编译成功；没有启动 App、写入 fixture 或派发 Provider |
| 工具类型与原生命令一致性 | 生成类型一致；173 commands / 177 typed calls 通过 |
| 源文件规模 | 通过；未改变 1000 行限制及既有 3 个声明式例外 |

Host 首次编译因本 worktree 尚未生成 `.runtime/resource-adapters/sdable-preview-host` 而在测试执行前停止（exit 101）。该资源来自 init，按现有 `node scripts/build-app-runtime.ts` 准备成功后重新执行上表测试。原始日志保留为 `host-review-missing-runtime.log`，不将这次失败记成用例执行。构建仍有既有第三方声明 `missingTexts: 1`、`runtimeGaps: []`，本次未分发打包。

轻量 SQL 导航测试首次编译暴露新增测试中 `SessionId::from(&str)` 接线错误；改用该类型既有 `From<String>` 后实际运行通过，保留 `core-navigation-compile.log` 与 `core-navigation.log`，未放宽断言。

## 完整 Catalog

经既有 `node quality/run-test-plan.ts <definition> --workers 2 --no-report` 串行执行。所有运行均冻结整合源码和依赖；没有跳过失败用例、修改断言或放宽门禁。`--no-report` 只关闭报告页面生成，Run 明细及原始日志仍保存在 `.test-results/runs/<Run ID>/`。

| Definition | Run ID | 实际结果 |
| --- | --- | --- |
| `core` | `2026-10-03T06-34-09-953Z-f9599699` | Core 690 passed / 2 skipped；Host 752 passed / 1 failed / 48 skipped；整组 failed，Host 之后的协议等步骤未执行 |
| `frontend-build` | `2026-10-03T06-48-46-382Z-ac449d4c` | passed，包含运行时准备、4 个 TypeScript project 与生产前端构建 |
| `change-history-browser` | `2026-10-03T06-52-29-923Z-c7e1dbe1` | 81 passed / 7 failed，包含 Node contract 与浏览器；本次相关四文件的 16 项全部通过 |

Core Run 的冻结 material digest 为 `7121639e59ef4c5c0923a106224f3260a20df2b371430901ca1b3a00e1727620`。其中本次结果、接纳、状态投影、升级与 Preview 上下文用例通过。唯一失败是未修改的 `storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal`，仍在 `src-tauri/src/storage_maintenance/tests.rs:59` 要求 `sources.len() >= 2`；这是 [历史 B3](verification.md#b3完整-host-套件的相关适配与既有失败) 已记录问题，仅补充本轮复现，不扩大修复。历史的 `service_schema_catalog_round_trips_through_production_mcp_transport` 本轮已通过。

浏览器的七项失败仍全部属于 `readable-evidence-review.spec.ts`，用例集合与 [历史 B2](verification.md#b2既有浏览器-fixture-失败保留原断言) 一致。六个 trace 再次记录 `Cannot read properties of undefined (reading 'execution')`，位置依次为 Running-target 第 61 行、executing 第 63 行、attentionIdle 第 64 行、attentionStopped / attentionExecuting 第 63 行和 ready 第 62 行；Board-retry 仍记录四个 dialog、ResizeObserver 和 `is not iterable`。只核对与已知问题的一致性，未展开新调查或修改断言。原始证据保存在该 Run 的 `playwright-artifacts/`。

前端与浏览器冻结 material digest 分别为 `240fa210042b22056684a4d1a5c540e6e71c73bd12a5eaaebeba6285c8f75a34`、`d958fea1952fd6e99dde5a698a73c2cd11565abba3afacde39016093a3501c49`。三次运行之间及最终提交前只更新本 Change 的整合记录、coverage 说明和任务状态；实现与测试源码保持同一版本。该核对仅用于说明验证材料身份，不是数据兼容或正常打开门禁。

工程收束仅针对已通过相关验证的授权实现；完整 Catalog 失败保留，不代表该问题已豁免或发布门禁已通过。

## 一次真实 Provider 验证

首次外部调用被自动审批拒绝，命令未执行；用户随后明确授权使用空临时目录和合成数据运行一次。该次实际执行 `codex_reviewer_submits_bound_result_through_real_mcp`，0 passed / 1 failed：`ACP session config option model does not advertise value "gpt-6-sol"`。失败发生在测试固定模型的协商阶段，未到达正式复核提交；本轮没有真实结果通道成功证据，也没有再调用 Provider 或修改其配置。

实际命令使用 `cargo test -p sdable-desktop --lib --no-default-features agent_runtime::evidence_review_submission_live::codex_reviewer_submits_bound_result_through_real_mcp -- --ignored --exact --nocapture`，运行时环境变量指向本 worktree 已安装的 Codex ACP 与 Codex 可执行文件。原始结果保留于 `live-review.log`。这与 [历史验证 B1](verification.md#b1材料只读隔离尚未成立) 的材料只读隔离限制是不同事实，两者均不由单元、fixture 或历史通过记录替代。
