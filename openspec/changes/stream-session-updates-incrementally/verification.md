# 验证记录

日期：2026-10-02。施工由外部 Codex 与并行子 Agent 完成，通过共享工作区和 Git 收束；没有执行 SDable Change/Attempt/Accept，也不声明已经自托管。本 Change 保留为 Proposed，未推广 Current。

## 已执行证据

| 检查 | 结果与边界 |
| --- | --- |
| OpenSpec `validate stream-session-updates-incrementally --strict --json` | 1/1 通过 |
| Current Scenario coverage matrix | 总计 1548 条；受影响三项 capability 共 190 条，零未绑定；Proposed 的六条映射见 `coverage.md` |
| `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features agent_runtime::session_controller:: -- --nocapture` | 36 通过、3 ignored；真实 SQLite 提交、失败不通知、重试、取消/worker 丢失、adopt，以及内容增量和历史恢复 |
| `commands::agent_turn_execution::message_update_tests::` | 1/1 通过，临时 stream alias 保留持久 Session 身份 |
| 消息合并、缓存与全局错误消费 Node 测试 | 22/22 通过；100 条消息只为变化消息新增转换，80 个 Part 保留其余投影身份 |
| 组件与治理断言适配后的 Node 测试 | 42/42 通过；涵盖 `sdable-tool-presentation`、`acp-plan-activity`、`chat-governance` |
| 浏览器联合运行 | 初次 58 通过、1 skipped、3 失败；其中新增子会话用例的摘要/诊断重复定位已修正，独立重跑 2/2 通过。剩余两项既有断言不一致见下文 |
| 全局错误边界浏览器回归 | 10/10 通过；包含未打开 Session 时的工具失败与重复 receipt 去重 |
| 历史/读取竞态/子会话最终回归 | 22/22 通过，18.6 秒；包含较新 live 代次拦截旧首屏页，以及真实 Codex 事件回放 |
| 完整 Core/Host | 使用现有 Catalog `core`：Core 668 通过、2 skipped；Host 681 通过、2 失败、46 skipped。两个套件均完整执行；Definition 因 Host 失败而失败，其后续五个步骤未执行，未计为通过 |
| 最终前端与会话 Catalog | `frontend-build` 三个步骤通过，包含 TypeScript/构建、正式产物测试隔离和 chunk 检查；`chat-governance` 49/49 通过；`chat-activity` 48 通过、1 项范围外失败 |
| 源码与提交门禁 | 本次所有 Rust 文件 scoped rustfmt 检查通过；`git diff --check` 通过；本次行为文件最大 774 物理行；旧正文事件/类型/生产者在 `src`、`src-tauri`、`quality` 零残留 |

联合浏览器运行包含 `agent-history`、`agent-history-refresh`、`agent-turn-status`、`subagent-detail`、`chat-turn-presentation`、`internal-activity-history`、`tool-details`。新增缺口用例先复现失败后重复读取的问题，修正后证明失败时保留正文和诊断、停止自动读取、显式重试恢复。新增 Plan 用例先复现子项披露丢失，修正后证明运行到完成、父组关闭与重新打开均保留选择，关闭时详情不挂载。

最终代次竞态用例还确认：首个页面未被接收时，若已经观察到更新代次，旧页面不能覆盖正文。命令返回页与异步读取共用同一个代次拒绝规则并请求有界恢复；这一用例先失败，再随最终 22 项回归通过。合并上述最后重跑，七个浏览器文件的最终用例结果为 60 通过、1 skipped、2 项既有失败；这里没有把不同轮次伪装为一次全绿运行。

## 真实 Agent 路径

实际执行 `agent_runtime::incremental_stream_live_tests::real_codex_stream_projects_incremental_content_and_committed_turns -- --ignored --exact --nocapture`，使用本机已安装 Codex CLI、Codex ACP connector 1.12.0 和隔离临时数据库。输入只要求合成正文、一次只读 `sdable_stream_probe` 调用及最终 Markdown；未读取或修改用户项目文件。

结果：1/1 通过，21.40 秒；57 个更新、52 次文字追加、4 个 Part，Core terminal revision 为 4。Rust 端逐次重建消息并与同锁读回的 Host 缓存及版本比对。证据位于忽略目录 `.test-results/stream-session-updates/live.json` 和 `live.log`。

随后以 `SDABLE_STREAM_PROOF=1` 执行 `agent-history.spec.ts` 的真实事件回放用例。测试进程只读取固定工作区证据文件，通过浏览器自动化向实际 `useAgentHistory` 传入消息及 terminal 事件；页面请求仍走实际 hook 的快照合并路径。读取期间的 57 个更新和重复更新只形成一个消息，terminal 后读回精确最终页面，最终所有消息字段与 Host 页面相等。没有通过 HTTP 暴露文件读取接口。

文字 Part 在流式期间是 `running`，最终完成状态由终态读回获得；不能把末次文字增量单独与终态页面比较并要求状态相同。这一边界也写入设计，UI 不从文字停止自行推断完成。

这证明真实 Provider → ACP → Host 缓存/提交 → 实际浏览器消费者的路径。浏览器回放不等于新构建已安装到原生 Tauri App；本次未替换或重启用户运行中的 App，也未完成原生帧耗时实测。

## 保留的不一致与验证限制

- Host `service_schema_catalog_round_trips_through_production_mcp_transport` 在 `quality/cases/rust/desktop/agent_runtime/context_mcp_tests.rs:175` 对 `templates` 调用 `as_array().unwrap()` 失败。该夹具直接发布 Service schema 工具并经 MCP bridge 调用，不进入本次 Session 提交或历史增量生产者；相关夹具与 Service 目录路径未修改。根本原因尚未确认，本次只记录现象和范围，不延伸修复。
- Host `malformed_application_json_keeps_parse_cause_through_maintenance_refusal` 在 `src-tauri/src/storage_maintenance/tests.rs:59` 的诊断来源数量断言失败。与 [既有存储收口记录](../consolidate-storage-and-unify-upgrades/closeout-verification.md) 及 [原始基线重编译记录](../remove-source-fingerprint-gates/verification.md) 的同项失败一致；本轮保留原断言与失败，不重复调查。
- `tool-details.spec.ts` 的 `structured details preserve raw values and failure diagnostics` 与 `reasoning stays neutral while tool lifecycle remains visible` 仍要求 `.assistant-activity__failure`。HEAD 的 `AssistantActivity` 已不生成该标记；本次只改变详情挂载，保留原失败断言，没有改写中性展示行为。
- `enum-mapping.test.ts` 的 `production tool names reject strings while enum registration compiles` 失败。独立复现得到 `E0433: cannot find module or crate sdable_core`：夹具直接运行 rustc，却未链接 `tool_name.rs` 已有的 `sdable_core::error::ErrorInput`。相关夹具与生产文件本轮未修改，未扩展修复。
- 首次 `chat-activity` Catalog 在冻结期间遇到并行源码变化，0 项执行；首次 `core` Catalog 因缺少固定版本 cargo-nextest 而 0 项执行。随后按仓库 `quality/tools/setup.ts` 固定版本及 SHA256 配置安装测试工具，再统一冻结运行；前两次不计作测试通过。
- 最终前端检查的第一次追加运行因 Service operation 等待超时而未获准执行，0 项执行；完整 Core/Host 运行结束后，按同一 Catalog 顺序重跑并取得上述最终结果，没有更改服务运行机制。
- 与本次行为直接相关的旧组件测试已适配：折叠时不包含详情，展开后仍验证精确结果；删除了将计时运算固定在 Thread 文件内的单条源码断言，实际计时由浏览器用例验证。没有把无关既有失败跳过或改为通过。

主要本地证据：`.test-results/stream-session-updates/`；完整 Core/Host 的 Catalog 运行目录 `.test-results/runs/2026-10-02T11-37-04-739Z-66c693f4/`；最终前端及会话检查为 `.test-results/runs/2026-10-02T11-59-43-150Z-6224af2d/`。完整运行后仅有本次 Rust 文件的排版及测试模块声明排序调整，未改变执行逻辑；最终前端行为以后一轮冻结源码为准。证据不进入正式产物或 Git 提交。

## 2026-10-28 拆锁、批量显示与推广复核

后续内部优化保持本 Change 的 Requirement/Scenario 不变：历史缓存按 Session 隔离互斥，前端按绘制批次发布，保留顺序、终态及读取边界。实施、精确命令结果、真实 Codex 与浏览器回放证据见 [Session 拆锁与批量显示验证](../../../quality/reports/session-stream-batching-review.md)。

推广尚未完成：五项历史恢复浏览器失败已在优化前后的同一基线上复现，其中含缺口恢复失败后的额外读取；Catalog 也已超过自身登记行数上限。既有验证记录保持原样，这些新观察不能被先前勾选的施工任务或局部通过覆盖。Human 尚需决定额外修复范围；未解决前本 Change 继续保留 Proposed。

## 2026-11-25 Host 原生事实重复读取

- **现场与旧实现复现。** 主进程 CPU 单次采样为 98.5%，同期 5 秒栈样本命中流式工作线程、Session 读取及 SQLite。以可读的临时数据库接收原生推理摘要后，将数据库路径暂时置为不可读。旧实现随后发布正文，在 `update_stream` 遇到 `Project Session owner read failed`。该回归旧实现 0/1 通过。
- **修复后。** 使用 Codex 的实际绑定处理器，在同样不可读的存储条件下连续追加 100 次正文并再次追加同一摘要；Host 正文完整，恢复数据库后只存在一条已提交的活动分类。晚到身份、工具归属与分类同批拒绝／恢复、跨进程历史恢复及耗时撤回均沿原存储边界验证。
- **Host 运行。** `node tooling/build/src/application-build-context.ts --env test run cargo test --offline -j 3 -p sdable-desktop --lib -- native_observation:: codex_native_facts:: acp_updates:: session_controller::history::stream:: --test-threads=2`，85 通过、0 失败、1 ignored。前一次为 84 通过、1 失败、1 ignored：新增耗时撤回测试持有原写入者时打开第二个 Controller，得到 TurnWriterMismatch。修正用例后分别验证运行中回读和释放后冷读。
- **真实 Agent。** 使用正式 connector 2.6.0、本机 Codex CLI、临时项目与合成只读工具，显式运行 `agent_runtime::incremental_stream_live_tests::real_codex_stream_projects_incremental_content_and_committed_turns --ignored --exact --nocapture`，1/1 通过，19.74 秒。观察到 69 次更新、61 次文字追加和 3 个 Part；逐次与 Host 缓存一致，Core 最终 revision 为 7。仅测试夹具随后调整了冷读顺序，产品代码与本次真实 Agent 验证一致。
- **Spec 与边界。** 本 Change 严格校验 1/1 通过，OpenSpec JSON 可读取新增的 session-history Requirement。Current coverage 矩阵的 session-history 共 41 条，12 条有 Test Definition 绑定；本轮新增 Proposed Scenario 的实际执行映射在本目录 coverage.md。修改的 Rust 文件通过 scoped rustfmt 检查。未重新打包或重启用户正在运行的桌面应用，未测量修复后该窗口的 CPU、温度或风扇转速。
