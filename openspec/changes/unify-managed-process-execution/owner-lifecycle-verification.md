# Owner lifecycle implementation verification — 2026-10-25

本轮依据 `owner-lifecycle-plan.md` 和 application-exit delta E47–E49 实施。用户授权统一各 owner 关闭接口、验证后提交，并允许不执行端到端验证。此记录是工程证据；不推广 Current，不代表真实 Sdable Definition、Ready、Human Accept、安装或发布。独立 CR 与主 Agent 已在以下声明的证明范围内完成工程验收；提交待 staged diff 审查后以本次 commit 收束。

## 实施边界

- `control_plane/shutdown` 承载共同报告、立即受监督的停止请求与固定单调截止时间观察；pending 与原结构化 failures 可以同时存在。丢弃或从未 poll 观察不会取消已接纳工作。commands 仅装配、转换领域结果及发布同一报告，不成为第二资源 owner。
- process 观察捕获原 Registration，普通重复观察不续期；ACP 应用级观察捕获原连接实例，覆盖无 Session、退役实例，复用原协议、回收、reader 与 `ResourceClosing`。普通 Session/Change 关闭调用方通过同一实现保留原范围和授权。
- Project stop fence 与 Preview lifecycle lease 在请求接受时建立，再交给现有监督器；必要持久化及协议顺序保留。Native release 保留原 lease/provider，以及成功效果不重放的恢复行为。
- discovery/connector 观察使用组装时捕获的已有 generation；返回后新 generation 不加入旧观察。准备仍由原 owner 在存储安全边界响应，原 request 身份保护 watcher 和恢复。
- 最终 Native 补充观察、owner 阶段/步骤和成功/pending/失败投影统一使用 `ExitStatus::owns_owner_round`，在原 ExitCoordinator 锁内核对 request + progress_round。更新保留原批准和 `terminate_finite=false`；预业务及明确强制入口接入 process 新接口。根监督观察不等待自身 Shutdown，不再由等待动作重新停止维护。
- 原操作 timeout 继续是原错误；观察窗口到期返回 pending。监督/Native 观察自身的真实失败在原生产者类型化，消费者不解析字符串。

## 实际执行

所有 Cargo 命令使用测试构建配置：

```sh
node tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml --lib FILTER
```

下表是定向测试，不是完整 Core/Host Catalog 或前端构建。原始日志保存在本地忽略目录 `.runtime/owner-lifecycle-2026-10-25/`；命令的测试发现、编译和实际执行结果分开记录。

| FILTER / 检查 | 实际结果 | 证据边界 |
| --- | --- | --- |
| `control_plane::shutdown` | 2 passed | 受监督结果交付握手、混合报告及原 errorId；观察到期/丢弃后原工作继续；generation 在首次 poll 前改变的旧观察不吸纳新工作。 |
| `control_plane::exit` | 22 passed | 原子准入、返回与重试、旧 request/round 的成功/pending/失败不能改变新状态或取得退出许可。 |
| `commands::app_exit` | 11 passed | 同一报告的进度、诊断与门禁；独立 owner；旧轮阶段/步骤不覆盖新轮。 |
| `control_plane::process -- --test-threads=1` | 34 passed | 真实本地 Child、reader、原操作 timeout、观察丢弃、显式 force、原 Registration 与固定观察期限。首次默认并行运行 33 passed / 1 failed，见下文。 |
| `agent_runtime::acp_process` | 44 passed / 1 known baseline failed | 实例、协议、busy、并行关闭、reader、原连接回读，以及旧观察不关闭返回后新连接。唯一失败是既有 F_GETFL 断言。 |
| `control_plane::preview::native_release` | 5 passed | 原 lease、Provider 成功不重放、保存失败恢复、混合 pending/失败；新增旧 batch 返回后不请求新 Native lease。 |
| `commands::agent_model_discovery::tests::closing_tests` | 4 passed / 1 explicitly ignored | 本地真实进程/ACP fixture 的关闭中断、Pending 恢复、真实失败与 handling_failed 保留。ignored 的真实 Provider 用例随后单独执行。 |
| `startup_preparation` | 12 passed | 原准备安全边界、原 snapshot、失败及任务结果接收。 |
| `commands::app_update::tests` | 10 passed | 原更新批准、签名/隔离安装 fixture、返回及错误身份；不代表真实安装/发布。 |
| `agent_runtime::connection_shutdown` | 9 passed | Session 原范围、正常关闭、明确 force、连接重开与唯一 writer。 |
| `commands::project_execution_stop` | 1 passed | 原 durable Change → Turn → 资源的计划；这一个用例不单独证明真实 Project 全链运行。 |
| `agent_runtime::acp_catalog` | 1 passed / 1 known baseline failed | 已有 deadline/cleanup handlingErrors 断言失败，见下文。 |
| `commands::agent_availability` | 13 passed | 原 generation/configuration/node 事实隔离。 |
| `commands::agent_connector_updates` | 5 passed | 原维护停止、返回、periodic loop 和 projection。 |
| Host `cargo check --tests` | final exit 0，12.72 秒 | 测试发现/类型检查，不作为执行通过。 |
| OpenSpec strict | passed | `OPENSPEC_TELEMETRY=0 node apps/desktop/.runtime/openspec/package/bin/openspec.js validate unify-managed-process-execution --strict --no-interactive`。 |
| Current coverage | exit 0 | `node quality/run-test-plan.ts coverage` 生成 Current 矩阵；不代表本 Proposed 已推广或所有 Current 测试通过。 |
| source-size | 已有失败保留 | 唯一超限为未修改 `quality/catalog/definitions.json: 32260 > 32000`；本轮行为文件未达到 900 物理行。 |
| rustfmt / diff | passed | 只格式化本轮修改文件，未做仓库级格式化。 |

### 冻结源码的最终定向回归

使用同一测试构建入口和既有 libtest 多过滤机制，对上述全部受影响组串行执行：

```sh
node tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml --lib -- control_plane::shutdown control_plane::exit commands::app_exit control_plane::process agent_runtime::acp_process control_plane::preview::native_release commands::agent_model_discovery::tests::closing_tests startup_preparation commands::app_update::tests agent_runtime::connection_shutdown commands::project_execution_stop agent_runtime::acp_catalog commands::agent_availability commands::agent_connector_updates --test-threads=1
```

实际结果：**173 passed / 2 failed / 1 ignored**，27.32 秒，1509 个不在本轮选择中的测试未执行。失败仅为下文两项已记录 ACP 基线；没有跳过失败、修改断言或改写协议能力。原始日志为 `owner-lifecycle-final-directed.log`。此选择不是完整 Host Catalog，也不包含完整 Core、前端或原生端到端验证。

附加静态核对：application-exit **49** 个 E Scenario 与 managed-process-execution **17** 个 P Scenario 的标题逐项映射一致、无缺失或重复；所有本轮 Rust 文件小于 900 物理行。共同关闭模块无 commands/Tauri/Provider 依赖；旧 process/ACP 应用关闭名只保留 `#[cfg(test)]` 的既有测试便利入口，它们调用新生产 owner，不形成运行时双轨；discovery 旧 wait 名已删除，Native 的非 App 便利接口调用同一生产 request/observation。

### 真实 OpenCode 只读关闭

使用本机明确安装的 OpenCode 与 Node，设置 `SDABLE_LIVE_AGENT=opencode`、`SDABLE_LIVE_EXECUTABLE`、`SDABLE_LIVE_NODE`，运行：

```sh
node tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml --lib commands::agent_model_discovery::tests::closing_tests::live_provider_model_discovery_exit_settles_pending -- --ignored --exact --test-threads=1 --nocapture
```

初次执行 **1 passed**，0.20 秒；冻结源码复跑 **1 passed**，0.13 秒（`owner-lifecycle-live-close-final.log`）。实际只读模型查询的原 process owner 被关闭并回收，生产目录消费者保持 Pending、无诊断、无剩余受管进程。没有发送 Prompt、没有真实 Agent Turn，不替代原生 App 返回/退出的端到端证据。

## 保留的失败与最小排查

1. ACP：F_GETFL 期望 1、实际 65537；与 [前次记录](../settle-agent-discovery-on-exit/verification.md) 相同，未修改相关断言、协议 pipe 实现或 flag 处理。
2. ACP catalog：handlingErrors 期望 1、实际 0；与前次记录相同，没有补造 Session close 能力或修改断言。
3. process 默认并行组 `registered_gate_parent_eof_launches_nothing`：全局 `active_process_count` 起始基线 1、结束 0；该测试未修改。最小复核为同组 `--test-threads=1`，34/34 passed。保留首次失败，不宣称默认并行组通过；没有扩展修复共享全局计数测试。一次误用短名 `--exact` 的检查执行 0 个测试，不作为通过证据。
4. source-size 的 Catalog 既有超限如上。前次 Clippy 的 `process/effect.rs:62 block_in_place` 失败未在本轮重新根因调查，也未放宽 lint；本轮不声明 Clippy 通过。

实施中的新增契约测试曾因只 poll 一次、尚未完成监督结算而失败，已改为等待实际结果交付的握手后通过；另有本轮 Rust 类型/调用参数接线错误在编译时发现后修正。它们不计为保留基线失败，不以修改产品断言或跳过测试制造通过。

## 未执行与治理边界

用户允许本轮不做端到端验证；未执行原生 Cmd+Q/菜单/Dock、Projects 即时退出、真实活动 Agent Turn/工具/Prompt、真实 Preview 页面，以及真实 App 重启/保存中断的完整矩阵。Native release 是 owner fixture，更新是本地签名/隔离安装 fixture；真实 OpenCode 仅为只读发现子进程。没有替换运行中的 App，没有真实安装更新或发布。

本轮没有运行完整 Core/Host Catalog 或前端构建；无 Core/前端行为代码改动。已知基线失败仍保留，最终工程验收按下文分层记录和上述证明范围作出；工程 commit 不等于 Human Accept 或 Current 推广。

## 独立 CR 有限修复批次（R1 / R2）

首轮冻结回归 **173 passed / 2 known baseline failed / 1 ignored** 保留，不被以下修复结果替换。

| 归组 | 确定现象与触发 | 根因与责任边界 | 统一修法与验证 |
| --- | --- | --- | --- |
| R1：通知范围偏离观察范围 | request_stop 捕获原 Registration 后，合法 `spawn_owned_for_cleanup` 在信号前登记的新 Child 被全局扫描通知，却未进入原观察；不以 Stopping 时被拒绝的 Return 作为复现依据 | process owner 的 `signal_registered` 再扫 OWNED，而未消费已接受的精确快照；正常/force/重试共享此路径 | 通知、模式标记、资格与 Arc 身份检查在原 OWNED 回收保护下，仅作用于原快照；真实 Child + barrier 在快照/信号之间登记 cleanup，验证新 Child 不受旧通知、旧目标真实通知/回收及后续清理。 |
| R2：Native 失败丢失资源归属 | 同 Attempt 的 A Native release 失败、B 成功时，Attempt 适配把 A 错误复制到全部 native_scope | Native 报告生产者丢弃 project/instance；适配以全范围笛卡尔复制弥补 | 生产者从原 lease 生成 CloseResource/CloseFailure，开始/运行/保存与诊断失败复用同一工厂；消费者按原 ServiceRuntimeRef 归并，整体基础设施失败保持整体 scope，并保留 pending 与其他成功事实。A/B 混合报告经过生产 owner → 实际 Attempt 消费者验证。 |

本批不修改既有 ACP、Catalog 或其他问题；源码在完成相称验证后重新冻结，交原独立 reviewer 复查，尚不提交。

### R1 / R2 实施与消费者收束

- R1：生产 `request_stop` 顺序调用同一 `capture_stop` / `notify_stop`；通知只消费捕获的 Registration，在原 OWNED 锁内核对 `Arc::ptr_eq`、回收状态、模式与信号资格。普通重复观察仅回读原集合；显式下一请求可以选择后来登记的 cleanup。没有新 registry、epoch 或 Return 状态假设。
- R2：`NativeRelease::close_failure` 统一保留原 project / Attempt / Service；开始提交拒绝、原 lease 保存的运行/结算失败、诊断读取失败共用该生产工厂。即时失败同时保留在 lease 时按同一 errorId 合并为最新原诊断，保留 handling_failed，不把同一 occurrence 复制为多个 Service 错误。
- 实际 Attempt 消费者调用 `AttemptStopOutcome::merge_native_report`，按报告中的原 ServiceRuntimeRef 归并；整体检查失败使用瞬时内部 `unscoped_failures`。新字段不进入持久 Schema 或 IPC。`require_settled`、Project stop 的 `service_id=None` 投影、退出共同报告的 `resource=None` 投影，以及 Preview reconcile / 原停止聚合均接收该字段；不会丢弃真实整体错误或猜一个健康 Service。
- 已有有归属失败仍先成为原主错误，新增整体失败随后完整保留；这是原 `CloseReport::outcome` / `AppExitResult::failure` 的主错误语义。退出回归通过实际 ExitFailures → AppExitResult::failure 检查主 errorId 和整体诊断，不断言私有集合排列。
- `owner-lifecycle-plan.md` 的方案状态、实施顺序及方案检查文案明确为当时历史，并链接当前实施证据与用户的 E2E 豁免，没有将工程实施写成 Human Accept。

### R1 / R2 实际验证

```sh
node tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml --lib -- control_plane::process control_plane::preview::native_release control_plane::preview::stopping commands::app_exit commands::project_execution_stop --test-threads=1
```

最终结果 **58 passed / 0 failed / 0 ignored**，16.63 秒；覆盖 process 35、Native release 6、Preview stopping 4、退出 12、Project stop 1。此批不重复执行无关 ACP/Catalog 全组，也不把首轮 173/2/1 的基线失败改写为通过。

新增关键回归：

1. `control_plane::process::closing_tests::accepted_stop_does_not_notify_cleanup_registered_after_snapshot`：两个 barrier 把真实且合法的 `spawn_owned_for_cleanup`（Kind::Finite）登记放在捕获与通知之间；Normal / Force 都不通知新 cleanup，原目标真实通知并由 Child owner 回收，后续显式关闭可回收原 cleanup。
2. `control_plane::preview::native_release::tests::native_mixed_failures_reach_attempt_consumer_with_original_service_scope`：实际 Native owner 报告 → 实际 Attempt merge，分别覆盖提交拒绝、Provider 失败和必要 owner 结算失败；只归因 A，保留 A pending、B 成功、原主 errorId / handling_failed；真实整体检查失败保持 unscoped。必要结算失败使用原 activities owner 锁故障注入，不冒称真实磁盘保存或重启证据。
3. `commands::app_exit::shutdown::tests::preview_exit_projection_keeps_whole_owner_failure_unscoped_and_pending`：实际退出报告保留整体 None scope、A 的具体关联和 pending，经最终错误消费者保留原 A 主错误与整体诊断。

基础检查：

- 最终 `cargo check --manifest-path apps/desktop/host/Cargo.toml --tests`（同测试配置入口）退出 0，13.28 秒，分别覆盖生产/测试编译；编译发现不替代上述执行。
- OpenSpec strict、Current coverage 均退出 0；行为仍依据原 delta，不推广 Current。
- source-size 仍只有既有且未修改的 `quality/catalog/definitions.json: 32260 > 32000`；本批不修复或放宽该限制。
- 本轮新测试的三处 ServiceId / ErrorInput 类型接线错误在首次编译阶段修正；首次实际定向执行 57/57 通过，补充最终错误消费者契约后 58/58 通过。
- 本批保留此前真实 OpenCode 只读关闭证据及原生 App / 真实 Agent Turn E2E 未执行边界，不新增此类验收声明。

本批日志、重新冻结的精确清单与哈希保存在本地 `.runtime/owner-lifecycle-2026-10-25/cr-repair/`。相对首轮冻结新增纳入变更的既有文件为 `control_plane/preview/stopping.rs`、`commands/app_exit/shutdown/tests.rs` 和 `owner-lifecycle-plan.md`；没有新增源码文件。独立复审与主 Agent 工程验收结果见下节；当前仅暂存本次拥有的文件供 staged diff 审查，提交待审查后以本次 commit 收束。


## 独立复审与主 Agent 工程验收

以下是不同证据层，不互相替代：

| 层 | 实际动作与结果 | 边界 |
| --- | --- | --- |
| 独立源码 CR | 原独立 reviewer 复查冻结后的 R1/R2 修复，明确关闭两项 P2；未发现新增可行动 P0/P1/P2。 | 源码与契约审查，不冒称由 reviewer 执行了作者测试。 |
| 作者执行 | 本记录所列冻结源码最终受影响组 **58 passed / 0 failed / 0 ignored**；生产/测试 `cargo check --tests`、OpenSpec strict、Current coverage 及 owned rustfmt/diff 通过。 | 首轮 **173 passed / 2 known baseline failed / 1 ignored** 保留，source-size 既有 Catalog 失败不改写为通过；完整 Core/Host/前端与 E2E 未执行。 |
| 主 Agent 只读复核 | 阅读关键调用链、全部 unscoped 消费者和原始日志，确认两项既有 ACP 失败用例及 Catalog 文件本轮未修改，`git diff --check` 通过。 | 不将日志阅读等同于独立执行全部作者测试。 |
| 主 Agent 独立执行 | 三项新增关键回归使用完整名 `--exact --test-threads=1` 实际执行：**3 passed / 0 failed / 0 ignored**，0.20 秒。 | 原始证据 `.runtime/owner-lifecycle-2026-10-25/owner-lifecycle-primary-acceptance.log`；只证明这三项实际执行范围。 |
| 工程验收决定 | 主 Agent 按已声明范围确认工程验收通过，允许进入仅 owned 文件的 staged diff 审查。 | 用户允许不做端到端验证；不代表 Sdable Human Accept、Current 推广、合并、安装或发布。 |

提交收束：主 Agent 已审查仅本次 owned 文件的 staged diff，确认内容与冻结版本一致，由本次 commit 收束上述已验收改动；实际提交身份以 Git 历史与交付回执为准，工程 commit 不代表 Human Accept。本地精确 owned 清单、哈希和 staged 统计保存在 `.runtime/owner-lifecycle-2026-10-25/cr-repair/`。
