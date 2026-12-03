# C blocker 真实来源生产者验证

记录时间：2026-10-05 05:29:49 UTC。本文件为内部施工与交接记录，补充 [上一批正式结果接线记录](c-result-integration-verification.md)，对应 coverage.md（内部记录未随公开源码发布） 的 C1、U3。上一批关于 B 模块缺失、Host 测试未执行的记录保留原时间与事实；本批在完整交付基线上完成下列定向验证，不推广 Current。

## 基线与提交边界

明确消费 B 交付 `0e9b7f55ac50cdb62dcce8cb9f856e46dd494eef`，采用 A 完整集成基线 `6be4daf2cd98a665bf8760cacf91e4fd8fa9623b`。该基线已含公共模型、layout 7 / Runtime 11、环境 factory 与先前 C 提交。

先前独占的 7 文件补丁已备份；切换完整基线前后比较补丁字节一致。最终行为修改仍限于这 7 文件：`agent_turn_tools.rs`、`command_support.rs`、`definition_revision.rs`、`implement_change_execution.rs`、其邻近 `tests.rs`、`ready_request.rs` 和 `control_plane/change/commits.rs`。另外，必要结算回归的 `turn_action_receipts/tests.rs` 两份当前 Action JSON 显式补入 `resultSourceTurnId: null`；没有改变其结算断言或给非 ImplementChange receipt 制造来源。该测试文件在接手时已核对 A 工作树无修改，且相对交付基线无差异。

本批提交包含上述 8 文件及本记录。A 工作树、共享 Catalog、共享 coverage 表、原生 fixture/checker 和 Current 未改动。完整 Catalog 与真实 Provider / 原生验证仍由 A 执行。

## 同一来源链的实现

Host 在工具组装时从当前 Turn guard 捕获真实 Turn；MCP 调用只提供 blocker 事项，不提供结果来源。blocker、Definition proposal 和 Ready submit 共用既有绑定认证规则：调用者 Session、canonical 当前 Turn、Running 状态、暂停及归档条件。Definition proposal 在写入前执行该检查；认证拒绝保留 `changeAuthorityRejected` 的 code 与 error identity，上层包装不重新赋身份。

blocker 持久函数复用既有 Change/Work SQLite 事务，在同一边界核对当前 revision / Attempt、选择或创建 ImplementChange receipt，并保存 needsInput、有序事项和 `resultSourceTurnId`。复用 Core 的 `current_implementation`、原 receipt builder 和既有 pending durable commit 保护。跨 Session 复用保留 receipt 创建者；同 Turn、同事项重试保留身份和 revision，冲突事项或旧基础被拒绝。Human 处理后，新 Turn 可以建立承接旧 receipt 的新目标。

结果 Session 继续由 canonical Turn 派生。未复用 `Turn.action_execution_id`，未从创建者、正文或时间推测来源；原 action progress 事件仍在提交后发出。业务 needsInput 与 Conversation 终态独立。Definition proposal 与 blocker 的两个既有领域写入没有被宣称为一个新事务；本批原子性保证针对 blocker 的 receipt、事项、状态和真实来源。

## 实际执行结果

所有下表命令均实际执行，最终 exit 0。Host 测试使用 `cargo test -p sdable-desktop --lib <filter>`；Core 使用 `cargo test -p sdable-core action::ready_request::tests`。这些是定向检查，不是完整套件或 Catalog 通过声明。

| 检查 / filter | 最终结果 | 证明边界 |
| --- | --- | --- |
| `cargo check -p sdable-desktop` | PASS | 完整基线 Host 编译 |
| `implement_change_execution::tests` | 3 passed | 有界事项校验；真实生产 persist 函数；跨 Session 复用、同源重试、冲突与旧基础拒绝、Human 解决后新 Turn；SQL 失败无 receipt、恢复后只提交一次 |
| `bound_turn_tests` | 1 passed | live SessionController 与 authenticated invocation；当前 Running Turn 成功，缺认证、外部 Session、旧 Turn、缺失 Session、已完成 Turn 拒绝，错误身份保留 |
| `control_plane::change::commit_tests` | 5 passed | 原事务调用方、SQL 回滚/重试、外部文件回执、权限与锁边界回归 |
| `control_plane::change::definition::tests` | 5 passed | 既有 Definition 懒建、幂等、终态拒绝、失败恢复、原确认材料与修订身份 |
| `commands::ready_request::tests` | 2 passed | root / delegated Ready 操作权限与历史查询；不证明真实 Ready submit 全链路 |
| `commands::turn_action_receipts::tests` | 2 passed | 原终态 receipt 原子结算与重放；journal 通知失败后已提交事实回读 |
| Core `action::ready_request::tests` | 6 passed | requester Turn / Session 来源、复用与重试、持久结果、重启及失败诊断 |
| 相关前端契约 4 文件 | 31 passed，0 skipped | 当前真实来源结果面、detail、复核位置与 rail 消费规则 |
| OpenSpec strict | 3 个 Change 均 valid | align-evidence-review-contract、group-evidence-review-sessions、clarify-preview-runtime-configuration |
| C delta coverage 地址检查 | 46 条，缺失 0 | activity 9、conversation 9、workspace 19、managed execution 9；只证明映射完整 |
| 8 个 Rust 文件的 rustfmt / staged diff | PASS | 仅格式化本批修改文件 |
| source-size | PASS | 3 个原有声明式例外未改；本批行为文件最大 731 物理行 |

Host 共 18 项，Core 共 6 项。Core 的 `reused_objective_keeps_each_actual_requester_and_retry_keeps_original_source` 另单独重复执行 1 次通过，属于上述 6 项，不累加。其余被过滤的二进制输出 0 tests，不计作已执行行为测试。

## Scenario 与证据对应

| 已有 delta Scenario | 本批证据及限制 |
| --- | --- |
| 真实报告与结果原子保存 | 生产 persist 函数及 SQLite 故障注入、重开；认证通过独立的真实 SessionController 边界验证 |
| 复用 receipt 不改写结果归属 | 同一 receipt 的创建 Session A 与报告 Turn 所属 Session B 分离；重开 Action 后构造 Core attention，保持实际来源 |
| 终态后处理与业务待处理相互独立 | 报告 Turn completed 后 needsInput 仍在；既有 Definition / receipt 结算回归通过 |
| 历史未知与重启回读 | 本批验证新 Action 的 SQLite 回读；来源 Session 投影使用重序列化后的 canonical SessionStore fixture。历史 null 和 UI 消费沿用上一批独立证据，不冒充真实应用重启 |
| Ready 结果关联真实请求 Turn | Core Ready 持久来源与复用测试通过；Host 本批仅复用认证并回归操作权限，实际 Provider 形成 Ready 留待 A |
| 新建和复用执行的 blocker 回到实际 Turn | 持久生产者、Core attention 与前端契约分别通过；本批未把三段合成为真实 Agent 端到端执行声明 |

尚未执行 Wry DynamicTool 到真实 Provider 的整条调用、真实 App Session 数据重启、原生输入观察或 Human Accept。测试中的 Human 解决调用只是受控 fixture，不能代表 Human 实际决策。

## 保留的失败与修正

1. 新认证测试前两次 exit 101：先在初始数据库写入 Turn 导致启动恢复结算；调整顺序后仍遗漏 `Starting → Running`。fixture 已改为先注册 controller，再使用其锁创建 Turn 并调用原 `mark_turn_running`。生产认证未放宽，最终通过；这两次失败保留于执行记录。
2. 既有 receipt 回归最初 0/2，均在 Action JSON 缺 `resultSourceTurnId` 的反序列化处失败，尚未执行结算。统一归集后，仅在两处明确加入 null；原两项断言不变，最终 2/2。原失败日志保留为 `u3-turn-receipts-fail-before-fixture.log`。
3. 上一批 readable 浏览器 7 项失败及更早的契约 baseline 问题保留在原记录，本批未重跑或修复，不能以本表定向通过宣布全量检查通过。

## 原生 fixture / checker 只读核对

以下结论针对 `6be4daf2c`，来自源码与当前契约的静态核对，没有启动原生 App 或 Provider，没有修改这些脚本。

| 位置 | 当前不一致及影响 |
| --- | --- |
| [native producer](../../../quality/fixtures/evidence-review-native-producer.rs) 250–257 | `ReviewPreviewContext` JSON 缺 `projectServices` 和 `selection`；Core 两字段要求键显式存在。最早会在 `from_value(...).unwrap()` 造数阶段失败 |
| [native verify](../../../quality/checks/verify-evidence-review-native.ts) 181 | 仍期待 `needsEvidence`；当前 Host 对该负代码结论返回 `changesRequested`，会阻断 IPC readback 断言 |
| [native UI observations](../../../quality/checks/evidence-review-native-observations.ts) 58–73、171 | 使用总结状态匹配 rail 行首个 small；当前 small 是代码 tag，失败 reviewer 没有该 tag，因此旧选择条件无法打开失败轮次 |

现有 fixture 通过 Core 建立合成 worker Turn 并保存 Ready requester Session / Turn；已有检查仍覆盖同一持久结果的三入口 raw JSON 读取、Turn 数量与 Change revision 不变、草稿附件和重启回读。但 producer 回读只核对 requester Session 与 execution，尚未断言 requester Turn；fixture 只有代码未通过且 R 未通过、空定点反馈与单一 worker。

现有原生脚本没有覆盖代码通过但 R 未通过、逐 Binding 反馈、历史来源 null / 跨 Session 来源，也未明确验证固定 reviewer 入口、代码 tag 与 R 定位链接。原有三入口读取不能代替这些新增展示语义。未发现独立确认 Evidence 的 UI 旧入口；历史 Action 术语保留不是旧操作入口。

交给 A 的后续：处理上表三个脚本阻断，并在真实 Provider / 原生验收中分别核对完整 ReviewResult、真实请求者 Turn、当前结果适用性及只读交互。本记录不授权或宣称该后续已经完成。

## 日志与交接

Source 隔离工作树的 `.runtime/u3-*.log` 保存本批 Host / Core 命令输出。C 交付工作树的忽略目录 `.test-results/review-experience/delivery-c3/` 保存前端契约日志及复制的本批 Rust 日志，其中保留独立的 receipt 初始失败日志。补丁备份位于 Source 的 `.test-results/review-source-rebase/`。

本批 staged diff 经父层审查后精确提交。提交仅完成工程收束，不表示完整 Catalog、Provider、原生、Ready / Accept、发布或 Current 推广。
