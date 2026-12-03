# Scenario coverage

2026-10-04 后续冲突整合、联合验证及获授权的真实 Codex 复验见 [integration.md](integration.md)；整合前后的证据分别记录。整合后真实 ACP/Host 的新建、显式热恢复和冷恢复已通过，原生 UI 没有重录。

本 Change 仍 Proposed。实现、独立 Connector 构建、聚焦验证和真实 ACP 链路已完成。用户接受恢复后新 Turn 无 raw marker 时不显示提前提示。真实 Tauri 最终已通过无遮挡可见验收；首轮引导遮挡的失败尝试仍保留。Catalog Host 有既有失败，后续步骤未执行，不能声称整套通过。

## 真实运行证据

- [整合后真实 ACP 复验](evidence/live-context-integration.json)：针对合并提交 `d3a65b998` 的 3 个 Turn 均通过；新建和显式 `session/load` 后观察到提前提示、正式压缩及终态清理；same-ID cold resume 完成且 hintObserved=false。详见 [整合验证记录](integration.md)，不替代合成后的原生 UI 或完整权限交互验收。

- [ACP 新建及续问](evidence/live-context-preparation.json)：自动压缩收到 marker，提前 hint 与 formal Part 身份稳定。
- [显式 session/load](evidence/live-context-preparation.json)：通过；warm_resume_verified，replayedMessageCount=2，两个 automatic_compaction_verified；same-ID cold resume completed=true、hintObserved=false。缓存续问不等于恢复 Session。
- [原生可见性](evidence/native-context-preparation.json)：最终真实 Tauri/Codex Turn 正常完成；两次 raw marker 对应 Host hint，viewport 内提示可见，两个正式 Part 的原生 ID 与 raw 相同且 running→complete，终态无 hint。另有前一次 Session 重启后的只读截图，显示实际 Part 而不补 hint。首轮被引导遮挡及 selector 误判均保留，后续成功不改写原始回执。
- [早期 marker](evidence/early-marker-timing.json) 与 [raw subscription](evidence/raw-subscription.json) 是早期隔离探测，不替代实现链路，亦非时延保证。

## Scenario 对应

| Proposed Scenario / 边界 | 已执行证据 | 证据范围 |
| --- | --- | --- |
| Structured compaction starts and settles on the same Part | Rust/Host 聚焦、真实 ACP 以及原生 raw/Host IDs 一致 | 正式 Part 保留原生 ID 和观测状态 |
| Missing terminal event does not invent success | context-focused Rust/stdio 检查 | 没有由 prompt 成功补造缺失的 compaction 成功 |
| Compaction is a visible localized boundary | 中英文与 Claude 浏览器 2 cases；最终原生 live screenshot | Codex 运行、完成与临时提示已观察；未声称真实 Claude 本轮复测 |
| Interrupted compaction and diagnostics survive recovery | 受影响 Rust/stdio 与浏览器 fixture；原生重启只读历史 | 取消/断连的真实 Provider/native 全矩阵没有重跑 |
| Unknown and historical activity remains truthful | Provider/Connector/contract 的 unknown、重复、错身份和 reminder | chat-activity 总项仍有既有 E0433 失败 |
| Session payload expansion uses explicit versioned maintenance | 提示只在内存 snapshot/DTO，history 回读与新 cache 不重建 | 无持久 payload 或版本增量，不需迁移 |
| Codex 准备标记开始临时提示 | 新建和 session/load 后的真实 ACP/Host；新建原生可见 hint | 无正文 delta 由受控 stdio/fixture 覆盖；不把未保存的 raw 正文推断为空 |
| 正式压缩接管准备提示 | 同一 Host delta 清 hint 并保持正式 Part；原生 UI 两次交接 | 原始准备 ID 与 formal ID 独立；不承诺逐帧或零延迟展示 |
| 准备提示只属于当前活动 Turn | 身份、去重、普通工具、清理、page/delta 竞争与重挂检查；原生终态无 hint | 恢复原生 UI 未单独录制，真实恢复证据在 ACP/Host 层 |
| 冷恢复缺少 raw 信号时继续正常对话 | 同一 Provider Session 冷恢复后完成计算 1125750，hintObserved=false | 满足用户接受的无实时 hint、无历史补播边界 |
| 安装独立身份的上下文观察连接器 | 3 个 bundled 安装契约测试 + 原生从正式 IPC 安装、实际运行该构建 | 已有官方目录不自动切换，升级治理延期 |


## 验证结果

| 检查 | 结果 |
| --- | --- |
| Connector Node / upstream typecheck/build | 4 passed / passed |
| Rust context-focused | 20 passed，2 ignored |
| UI Agent-history / Turn-status / Node contract | 11 passed、1 skipped / 11 passed / 15 passed |
| Root typecheck | 4 projects，702 sources，passed |
| Current coverage / strict OpenSpec | 1,548 Scenarios；两个 active Changes passed |
| Catalog Core | 690 passed，2 skipped |
| Catalog Host | 766 passed，49 skipped，1 failed；后续 Catalog steps 未执行 |
| Catalog frontend-build | 最终 3 steps 通过：TypeScript、产物边界、chunks |
| Catalog chat-activity | 58 passed、1 failed；enum-mapping rustc fixture E0433，未链接 sdable_core |
| ACP explicit session/load | passed |
| Native visible UI | 最终 verified；真实 Turn completed，hint/formal 均在 viewport 且无遮挡；终态无 hint |

Rust 聚焦初次两项新增清理预期失败，修正后最终 20 passed/2 ignored。首轮 TS gate 缺 Connector tests，接线修复后 root typecheck 通过。一次 frontend Catalog admission timeout 为 0 tests；最终 frontend-build 另有 3-step 通过回执。这些过程事实不覆盖当前失败或 pending。

## 未完成与既有失败

- Host Catalog 的 `storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal` 在 `src-tauri/src/storage_maintenance/tests.rs:59` 的诊断来源数量断言失败；这些源文件没有本次 diff。Host 为 766 passed / 49 skipped / 1 failed，后续 Catalog steps 未运行。该既有问题仅记录，不列入本 Change 修复任务。
- Catalog chat-activity 的 enum-mapping fixture 编译 tool_name.rs 时 E0433，因为未链接 sdable_core；保留失败，不改断言、不跳过。
- 原生首轮的 First Setup Guide 遮挡及 selector 误判已保留。最终截图另显示 `Provider Session identity is unavailable for existing conversation history` 与“还没有可用的 Agent”；历史拒绝来自未被本次修改的 `src-tauri/src/commands/agent_provider_route.rs:139`。本次只确认其未阻止经真实 IPC 发起的 Turn 完成，不扩大根因调查、不声称普通 Composer 准入已验证或该警告已修复。
- 可选 ACP stdout 旁录没有生成；真实 stdio 用例验证了协商扩展进入 Provider/Host，但不能把它描述成独立逐帧 ACP 转发日志。原生截图只覆盖新建 Turn；恢复后的原生 UI 和真实 Claude/手动压缩/取消/断连全矩阵本轮未重录。
- 许可收集本次修正后，独立 Connector 的 17 个依赖包均带有许可正文，包含实际打包的 `powershell-utils@0.1.0` 和 `0.2.0`。App 总清单仍报告原有 `is-mobile@5.0.0` 缺少许可正文；主工作区原清单有相同记录，本次未修复，也未宣称通过严格发布许可门禁。
- 未执行 Human Accept、Current 推广、已安装 App 升级或发布。0.1.0 后升级治理属于独立 Change。


## 本次交付的具体入口

- `connectors/codex-acp/ContextObservation.ts`、`source.patch` 和 `scripts/build-codex-acp.ts`：固定上游源码、最小 metadata 传输、独立包身份及构建；邻近 4 项 Node 测试验证协商、实际 Turn 绑定、过期过滤和同一 ACP 请求内继续执行。
- `src-tauri/src/agent_runtime/providers/codex_context_observation.rs` 及邻近测试：唯一的 kind 解释与 Session/request/native Turn 校验；`quality/cases/rust/desktop/agent_runtime/context_compaction_tests.rs` 通过实际 stdio 接通 AcpHost，覆盖正式接管、native 结束、取消、拒绝、断连与未协商路径。
- `src-tauri/src/agent_runtime/session_controller/history/context_preparation_tests.rs`：无正文 delta、快照、普通工具、完成/离开、Session 所有权变化与不持久化边界。
- `quality/cases/preview/agent-history.spec.ts` 与 `agent-turn-status.spec.ts`：page/delta 的 revision/generation 竞争、当前 Turn 隔离、重挂、正文/Parts 不变及长活动消息滚动后提示在 viewport 中。
- `src-tauri/src/agent_connectors/bundled/tests.rs`：成功安装、缺失/错身份/损坏拒绝且不发布、有效重试、完整包资源，以及已有官方目录不被覆盖；3 项已在本次 Host Catalog 中通过，对应 agent-connection 新 Scenario「安装独立身份的上下文观察连接器」。其 6 个继承 Scenario 继续复用既有 agent_connectors/agent_connection 测试与 UI，不以本次提前提示声称扩大接入支持范围。
- `quality/cases/rust/desktop/agent_runtime/context_preparation_live_tests.rs`：显式 opt-in 的真实模型测试；进程本地配置压低整理阈值，没有修改用户全局配置。

Catalog 回执：Core/Host `2026-10-04T08-16-58-209Z-043f2908`；阶段性 frontend `2026-10-04T08-33-31-016Z-29dac769`；既有 chat-activity 失败 `2026-10-04T06-39-14-513Z-4499a89f`。构建脚本许可修正后的最终 frontend 回执为 `2026-10-04T08-45-30-570Z-ae2d729a`，3 steps 全部通过；包含上游构建和 4 个 Connector Node tests 的许可重建日志为 `.test-results/context-licenses-build.log`。
