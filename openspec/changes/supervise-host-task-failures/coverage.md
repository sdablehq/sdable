# Scenario Coverage

> 2026-10-26 部分推广：本轮执行防御删减已按用户授权进入 Current，范围与证据见收口记录。对应两项 Requirement 不再作为 active delta；本文此前的 Proposed／未推广描述属于当时记录，其余历史提案仍保持 Proposed。

> 2026-10-18 MCP 衔接已按 [Current 工具结果](../../specs/agent-tool-access/spec.md)、[Current 错误报告](../../specs/error-reporting/spec.md)、[Current Ready](../../specs/ready-acceptance/spec.md)及 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)收敛。实际执行、保留失败及 Provider/原生未验证范围见本次实施记录；下文旧验证仍只覆盖原阶段，不代表本 Change 其余差量已推广或全部 Catalog 通过。

状态：Proposed；2026-10-08 已完成 A/B 共同接口与原 owner 接线，执行邻近、Tauri MockRuntime、TCP、隔离 Rust 进程及真实 debug 打包 App 验证。19 个 Scenario 尚未整体闭环；真实 Agent 整体结果、工程门禁和原生活动业务／Provider 组合仍有缺口。计划编号仅用于此文档定位，不进入产品模型。

2026-10-26 修订以当前 delta 为准：撤回监督失效后的独立准入锁／恢复协议、回执 Drop 补写及处理链再次 panic 的自动恢复承诺。下列 2026-10-08 结果保留为历史证据，不宣称本次实现已通过。

## Proposed Scenario Matrix

每行使用 delta 中的完整 capability / Requirement / Scenario 定位。一个参数化边界测试可以覆盖同一不变量的多个触发点；实施时保留最小必要集合，不按入口数量机械复制测试。

| 计划 | Capability | Requirement | Scenario | 计划验收 | 证据层 | 当前结果 |
| --- | --- | --- | --- | --- | --- | --- |
| ER-01 | `error-reporting` | Host 请求边界结算可展开异常 | 同步和异步请求发生 panic | 在同一实际请求边界分别注入同步 panic、await 前后 panic 和被等待工作线程 panic；核对 native 回复、等待结束与 MCP isError，不重放。 | Host 边界；原生 App；真实 Agent | 部分验证：E2 同步、poll、worker 与 E3 MCP 异常已有通过证据；E9 真实 WebView IPC 请求返回结构化失败 40104，但该请求不是 App 内请求 panic 注入。真实 Codex run5 曾通过，最新 run7 第二会话前置调用未发生，整体失败，见 E10。 |
| ER-02 | `error-reporting` | Host 请求边界结算可展开异常 | 成功与既有失败穿过异常边界 | 运行正常值与已有 ScopedError，核对值、code、errorId、cause、handling_failed 和实际副作用次数均保持。 | 邻近单元；Host 边界 | 边界验证通过：E1/E2/E3 保留正常结果与原 code/errorId；普通 Err 后结算失败和普通 SerializeErr 两项 P2 已修正并在独立纠正运行通过。E9 的真实请求失败具有原身份；真实 Codex run5 曾通过，最新 run7 第二会话前置调用未发生，整体失败，见 E10。 |
| ER-03 | `error-reporting` | Host 请求边界结算可展开异常 | 响应投影发生 panic | 用受控序列化生产者在结果投影处 panic，核对最小失败回复；分别覆盖业务已成功提交及已有主错误，不撤销或重做业务。 | Host 边界；原生 App | 部分验证：E2 的实际 Tauri MockRuntime 响应消费者覆盖 panic、普通 SerializeErr、已提交 Turn 与回调消费后 panic；原失败和纠正运行均保留。真实打包 App 内业务提交后投影故障仍未注入。 |
| ER-04 | `error-reporting` | 异常结算服从领域所有权 | 回执建立前发生异常 | 在启动预检与只读入口注入异常，核对回复可达、业务记录未伪造、原状态不变；同一入口修复条件后的明确重试正常。 | Host 边界；原生 App | 部分验证：E5 Candidate gate 覆盖未获本次 admission 或缺失 record 时不结算他人 Action、不伪造记录；E9 缺失项目请求失败后独立查询正常且业务清单为空。真实 App 启动预检异常及修复条件后的同入口重试未完整覆盖。 |
| ER-05 | `error-reporting` | 异常结算服从领域所有权 | 活动执行发生异常 | 在真实 Action 或 Turn 所属执行中注入异常，读取原回执、步骤和资源 owner；核对同一错误身份且待清理资源未被假定停止。 | 领域邻近；Host 边界；原生 App | 部分验证：E5 的真实 SQLite Action、Turn、Ready、ImplementChange、Candidate gate 结算及 E7 资源保留通过；E9 只验证 App 组件后台失败，没有创建原生活动业务或真实 Provider。 |
| ER-06 | `error-reporting` | 异常结算服从领域所有权 | 已提交结果或已移交结算责任后发生异常 | 分别在业务提交后及移交 Turn 结算后注入异常，核对原结果、当前 owner、revision 和 Effect 次数，诊断不重复结算。 | 领域邻近；跨边界 | 跨 owner 组合验证通过：E5 实际 Action→Turn handoff、已提交结果与 Candidate gate 投影失败保持原 owner、原身份和终态；E7 Provider 已成功调用后结算失败重试不重放。后者是注入调用边界 fixture，原生 App／真实 Provider 对应组合未验收。 |
| ER-07 | `error-reporting` | 异常结算服从领域所有权 | 异常处理再次失败 | 在同一已知异常的清理、回执写入和结果处理阶段注入 Err／panic，核对主次身份、未保存状态及 Drop 不替换原因；恢复只处理剩余工作。 | 领域邻近；Host 边界 | 部分验证：E1/E5/E7 覆盖普通 Err、处理 panic、真实 SQLite 写锁失败、Drop、剩余保存和 native release 重试；主错误保留并附 handling_failed。E2 普通 SerializeErr 纠正运行通过；原生业务保存与资源清理组合未验证。 |
| ER-08 | `error-reporting` | Host 异常诊断具有本地可读出口 | 打包应用不可见 stderr 时发生异常 | 在隔离 App 数据与可写日志目录中令 stderr 不可见，注入受控异常，通过真实错误详情和本地读取取回构建、位置与关联；检查脱敏和有界读取。 | 原生 App；诊断读取 | 部分验证：E4 位置、脱敏、有界读取与写入路径测试已有证据；E9 真实 debug App 后台 panic 90801 经本地诊断读取和 StartupDiagnostic 回读相同 errorId。未点击错误详情 UI；不把 runner 采集 stdout/stderr 当作该 UI 或不可见 stderr 全部条件的证据。 |
| ER-09 | `error-reporting` | Host 异常诊断具有本地可读出口 | 本地诊断写入失败 | 令诊断出口受控不可写，在请求及后台路径注入异常；核对可用通道保留主错误和未落盘说明，报告路径不递归 panic 或等待业务锁。 | Host 边界；原生 App | 部分验证：E4 不可写诊断保留原错误及未落盘说明；真实 App 的请求／后台异常与诊断不可写组合尚未注入。 |
| ME-01 | `managed-execution` | Host 已接纳任务持续拥有结果接收者 | 任务受理与即时异常 | 用可控屏障覆盖任务即时成功、即时 panic 及接纳失败；核对执行前已有结果接收者，拒绝时业务体没有运行。 | 执行适配邻近 | 接收器与进程 fixture 边界验证通过：E1 即时结果、panic 和接纳拒绝，E7 接收器拒绝后原资源／lease 保留。进程、reader 与延期回收已接线；真实 App 各拒绝分支未逐项注入。 |
| ME-02 | `managed-execution` | Host 已接纳任务持续拥有结果接收者 | 已返回开始回执后任务失败 | 实际发送开始回执后释放屏障触发普通失败／panic，再用新查询读取原回执；同时运行独立成功任务证明其仍正常收束。 | Host 边界；原生 App；真实 Agent | 部分验证：E1/E5 原开始回执后的后台失败结算与重新读取通过；E9 真实 App 组件后台 panic 可由新请求读取且独立查询继续。E9 无活动业务开始回执；真实 Codex run5 曾通过，最新 run7 第二会话前置调用未发生，整体失败，见 E10。 |
| ME-03 | `managed-execution` | Host 已接纳任务持续拥有结果接收者 | 调用方离开或丢弃等待 | 分别丢弃 Rust 等待、离开页面、断开真实 MCP 请求连接；对按原约定继续的任务核对执行与收束，重新连接回读，副作用不重放。 | 执行适配邻近；原生 App；真实 Agent | 部分验证：E1 丢弃观察、E3 TCP 断连、E5 Action→Turn handoff 和 E7 持有资源均有执行证据。真实 Codex run5 已证明调用方离开后原 owner 结算且无重放；最新 run7 在调用发生前已返回文本，未再次执行该组合。真实页面离开及重连仍未验证。 |
| ME-04 | `managed-execution` | Host 已接纳任务持续拥有结果接收者 | 取消与完成竞争 | 受控交错取消、完成与失败，核对真实分类和领域并发规则；阻塞工作或子进程未结束时仍保留实际 owner，不因等待终止宣称停止。 | 领域邻近；进程边界 | 领域／进程 fixture 验证通过：E1 取消与结算、E6 独立关闭、E7 实际进程／reader 与 native lease 剩余重试、E5 消费式 Provider worker guard 均保持真实完成边界。真实 App 内活动 Provider 取消竞争未执行。 |
| AX-01 | `application-exit` | 应用退出等待任务结果与领域收束 | 退出与任务受理并发 | 用可控屏障交错原退出准入与任务启动，核对接纳任务已纳入 owner 关闭范围、拒绝任务未运行、必要清理子步骤可完成。 | Host 退出边界 | 部分验证：E1 原退出准入竞争与维护恢复、E2 实际 MockRuntime 顶层拒绝/必要 continuation/更新协调不自等待、E6 独立 owner 关闭及 E7 资源拒绝保留通过；E9 两次正常退出实际进程均 exit 0。真实 App 内活动业务与退出受理竞争未执行。 |
| AX-02 | `application-exit` | 应用退出等待任务结果与领域收束 | 退出期间任务或结算失败 | 正常关闭时注入任务 panic 与必要保存失败，核对原退出投影、独立 owner 继续、正常完成门禁与明确重试不重跑业务。 | Host 退出边界；原生 App | 部分验证：E5 必要保存失败仍为退出事实，E6 独立关闭结果不因观察丢弃丢失，E7 Stop／Exit 等待 native release 与剩余重试有 fixture 证据。E9 正常退出无活动业务／Provider，不证明原生组合失败。 |
| AX-03 | `application-exit` | 异常任务恢复使用已有领域与资源事实 | 进程无法展开时终止 | 在隔离子进程／App 中创建已有持久执行后受控 abort 或终止；第二次启动核查已提交记录与资源，保留待恢复且无自动 Agent Turn。 | 隔离进程；原生 App 重启 | 独立进程验证通过：E8 父进程实际观察 SIGABRT，原 live guard 未 Drop；分别以 Dispatched 活动 Turn 与已提交 Turn 为来源，两次新进程沿原持久记录回读，无自动业务重放。没有执行原生 App abort 或真实 Provider 重启。 |
| AX-04 | `application-exit` | 异常任务恢复使用已有领域与资源事实 | 重启后诊断缺失或领域记录已完成 | 以无 panic 日志和已提交结果两种来源重启并重复核查，核对已完成事实、未收束资源、原身份和副作用次数不被改写。 | Host 恢复；原生 App | 部分验证：E8 无诊断日志、已提交结果及两次新进程回读保持身份和副作用次数；E9 同 AppData 正常重启保留诊断 count=1、业务清单为空且不变。真实 App 无诊断／活动资源恢复组合未执行。 |

## Executed Evidence Groups

各组具体执行结果、命令、失败和冻结材料见 [verification.md](verification.md)。这些分组仅用于记录证据，不是新增产品身份或调度机制。

- E1：邻近 [TaskSupervisor 测试](../../../apps/desktop/host/src/control_plane/task_supervisor/tests.rs)，覆盖即时结果、丢弃观察、取消、根故障、退出准入、诊断 sink panic、维护恢复，以及普通领域 Err 后结算构造／poll／返回失败仍保留主错误的 TaskOutcome 组合。
- E2：[真实 Tauri MockRuntime 分发测试](../../../apps/desktop/host/src/response/native/tests.rs)，使用命令宏、Invoke 与实际回复消费者。包含普通 SerializeErr、已提交 Turn 后投影和消费回调 panic；另有 [准入与更新协调测试](../../../apps/desktop/host/src/response/native/admission_tests.rs)，通过实际 MockRuntime 和原 finish_work 验证拒绝新工作、必要 continuation 与更新命令不等待自身。MockRuntime 不是打包 App，也没有执行真实更新安装。
- E3：[MCP 请求](../../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/request/tests.rs)、[TCP 断连](../../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/threads/tests.rs)、[ACP reader](../../../apps/desktop/host/src/agent_runtime/acp_transport/readers/tests.rs)、[worker owner](../../../apps/desktop/host/src/agent_runtime/acp_process/workers/tests.rs)，包含裸 handler 首次分类 30503、既有 command envelope 原身份透传；是协议与线程 fixture，不是实际 Provider。
- E4：[诊断存储与隔离 hook](../../../apps/desktop/host/src/runtime_log/host_diagnostics/tests.rs)、[Human 诊断投影](../../../apps/desktop/host/src/runtime_log/host_diagnostics/view/tests.rs)，原始 hook 观察不生成第二 errorId；不可写诊断不取代主错误。实际 runtime_failure → 诊断读取与 [Core transport 测试](../../../crates/sdable-core/src/error/transport/tests.rs) 共同证明降级投影保留来源 module/scenario、历史未知数据与处理失败，且不重新访问 Display。独立 CR 回归还覆盖纯字母/短/quoted/escaped 凭据、首次落盘后后续写失败时保留最新 handling；[App 诊断 owner](../../../apps/desktop/host/src/control_plane/task_supervisor/app/tests.rs) 保护事件投影 Err/panic，保留原身份且不递归投递。
- E5：[Ready](../../../apps/desktop/host/src/commands/ready_request/tests.rs)、[ImplementChange](../../../apps/desktop/host/src/commands/implement_change_execution/tests.rs)、[queue](../../../apps/desktop/host/src/commands/session_message_queue/tests.rs)、[subagent](../../../apps/desktop/host/src/commands/subagents/tests.rs)、[Session 原记录及恢复](../../../apps/desktop/host/src/agent_runtime/session_controller/project_stores/tests.rs)、[Action→Turn handoff](../../../apps/desktop/host/src/control_plane/action_dispatch_tests.rs)、[Candidate gate](../../../apps/desktop/host/src/commands/candidate_and_agent_turn/verification/tests.rs)。新 init 的 [AppUpdate discovery](../../../apps/desktop/host/src/commands/app_update/discovery/tests.rs) 另覆盖普通 Err、await 前后 panic、已提交状态、失败投影、去重与明确重试。真实 SQLite 与原 receipt 不等同原生 App 业务执行；未新增 available candidate 的独立 late-panic 专测。[Turn 与独立队列](../../../apps/desktop/host/src/commands/agent_turn_submission/tests.rs) 通过真实准入拒绝和 SQLite 写锁证明成功 Turn 不被后续队列失败覆盖，原 Pending 保留且不派发新 Turn。
- E6：[退出批次](../../../apps/desktop/host/src/commands/app_exit/shutdown/tests.rs)、[Provider 进度回读](../../../apps/desktop/host/src/commands/startup_test_run/tests.rs)、[drain](../../../apps/desktop/host/src/runtime_log/drain/tests.rs)、[Tilt reader](../../../apps/desktop/host/src/workspace_tilt/shutdown/tests.rs)、[启动准备](../../../apps/desktop/host/src/startup_preparation/tests.rs)、[Connector maintenance](../../../apps/desktop/host/src/commands/agent_connector_updates/tests.rs)，以原 owner 的结束和保存事实为界。独立 CR 的 [更新返回恢复](../../../apps/desktop/host/src/commands/app_update/tests.rs)、[准备结算](../../../apps/desktop/host/src/startup_preparation/application/tests.rs) 和 [部分维护恢复](../../../apps/desktop/host/src/startup_preparation/maintenance.rs) 验证先释放 fence、恢复不重复，以及 Ready 投影失败不阻断必要后续启动。
- E7：[受管进程边界](../../../quality/cases/rust/desktop/control_plane/process/tests.rs)、[进程 ownership](../../../apps/desktop/host/src/control_plane/process/ownership/tests.rs)、[输出 owner](../../../apps/desktop/host/src/control_plane/process/output/tests.rs)、[native release](../../../apps/desktop/host/src/control_plane/preview/native_release/tests.rs)。[npm Registry 租约](../../../apps/desktop/host/src/agent_connectors/npm/tests.rs) 使用真实 Node 子进程，证明调用方取消后协议及 staging 保留至实际 reap。原 receiver 拒绝时保留资源、失败／panic 后显式剩余重试、已成功调用不重放；native release 的调用边界注入不替代真实 native Provider。
- E8：[非展开终止与持久恢复](../../../apps/desktop/host/src/agent_runtime/session_controller/project_stores/termination_tests.rs)：父进程观察真实 SIGABRT，无 guard Drop／日志；两类持久来源各经两次全新 Rust 进程回读，副作用 marker 保持一次。不是原生 App abort 或实际 Agent／Provider 恢复。
- E9：[隔离打包 App 验证](../../../quality/checks/verify-host-task-failures-native.ts)：CR 最终运行 `B-native-cr-final.log` 实际退出 0。[原生结果](../../../.test-results/B-native-cr-final-passed/host-task-failures-native.json) 与 [构建身份](../../../.test-results/B-native-cr-final-passed/retained-build-identity.json) 已保留；可执行 SHA256 `68d65bb9ae8ca1343ddf031f630b1719cb4ff2da0e09a7abf23b30fa6b916d1d` 与诊断 buildIdentity 一致。实际 WebView 失败 40104、后台 panic 90801、本地诊断与 StartupDiagnostic 同 errorId，独立查询正常；PID 34181 与重启 PID 38858 均 exit 0，同 AppData 不重放。运行后保留清单与执行前独立 CR 的 194 项候选 SHA 全部相符；全源 3796 项清单本身仍为运行后采集。不是实际 Updater、App 内 Agent/Provider、活动业务、UI 点击或 abort 验收；先前所有通过与失败结果另行保留。
- E10：[真实 Codex live 路径](../../../quality/cases/rust/desktop/agent_runtime/host_failure_live_tests.rs)：run5 实际 1/1 通过，已接受 leave 后真实 MCP 断连、原 owner 结算原 30501/errorId、调用一次且 process owners=0。run6、run7 整体失败：前三次 success/Err/panic、code/errorId/isError、ACP 3 个工具/2 个失败与无重放仍通过；第二 Turn 正常返回文本但 leaveCount=0。run7 的实际 initialize/tools/list 成功且含目标工具，故工具发现不是本次失败原因；Provider 为何没有调用仍未确认。这是 Host 接纳前的验收前置失败，没有证据属于 B 缺陷；停止进一步 Provider 调查或修复。该真实 ACP/MCP 路径独立于打包 App。

### 本次执行材料与未通过项

- 独立 CR 5 个 B P2 已修复，后续有界复查无新增 finding；最终 owner 定向 nextest `f3636e62-fb9c-4cf8-9776-28300f5339a5` 44/44，通过原错误与恢复边界。此前两项诊断和一项队列红测、测试编译失败分别保留。
- 新 init 定向 nextest `06174173`：36 运行、35 通过、1 个 Connector fixture 失败；适配新 sidecar fixture 后 `6001bb79` 4/4，含补选 3 个 Startup Test，不能合称一次 36/36。
- native 准入实际回归先 3 项中 2 失败，再执行 native 9/9；降级来源投影回归先失败，再执行 transport/诊断 11/11。MCP 等完整 Host 失败归组修正后关联 27/27。
- 正式 Catalog `2026-10-08T12-39-29-972Z-9e448cd4`：source-size 6、typecheck 10、native-parity 14、host-task-boundaries 11、frontend-build 3 通过。Core Rust 746 passed、2 skipped，旧 22 项失败未重现；Host 972 run、967 passed、5 failed、64 skipped，随后 Core definition 停止。
- 五项 Host 失败中四项属于 B 的来源分类或测试责任适配，已修正并定向通过；用户已明确暂不修复剩余路径 fixture，且不将它及 Agent 验收前置失败作为本轮合入阻塞；实际失败保留。冻结发生在最后修正之前，完整 Host 与后续步骤不能记作最终通过。
- 真实 Codex run5 通过、run6/run7 前置条件未达成失败；新 init 原生第三次通过，前两次失败保留。最新结果及证据边界统一记录于 [verification.md](verification.md)，不混合不同执行材料计数。
- 本阶段代码以工程提交收束，Current 推广或 Human Accept 未发生；实际门禁和验收前置失败如实保留。

## Existing Contract Regression

以下既有行为只需随实际触及路径复核，不在 B 中复制 Requirement 或伪造新 Scenario：

- `error-reporting / Module and scenario own stable error identity / Typed error crosses another module`：已有分类继续透传。
- `error-reporting / Error transport preserves diagnostics / Native and Agent consume the same failure`：原生与 Agent 消费同一错误。
- `error-reporting / Failure propagation is independent of failure handling / Handling fails while propagating a failure`、`Successful work cannot hide receipt failure`：主次错误和必要保存语义保留。
- `managed-execution / Host Effect 保持围栏约束并留存回执 / 先前的 Effect 所有者失去围栏`：技术任务结果不能越过原有结算围栏。
- `managed-execution / 中断的执行需要明确恢复 / 应用在执行期间重启`：中断不自动启动 Agent。
- `application-exit / 退出完成以清理与必要持久化成功为条件 / 退出收束记录保存失败`：必要保存未完成不能声明正常退出。

active 错误发生身份和受管进程差量按实际集成基础一并复核，不把它们的历史测试结果移作本 Change 已通过的证据。

## Engineering Checks

这些检查绑定现有工程策略，实施时接入 Catalog；不为了保留断言新增产品 Scenario。

| 检查 | 正例与反例 | 证明边界 | 当前结果 |
| --- | --- | --- | --- |
| owner 类型与私有接口 | 合法 owner 可调用；缺少所需上下文、访问私有底层接口被 rustc 拒绝 | 证明受控接口的类型边界，不证明所有 Future 最终被等待 | 最终实际编译正反例通过，见下方材料范围 |
| 适用的消费式终结 | 首次消费合法；同一句柄重复消费被拒绝 | 持久化重入与并发继续靠原 owner 的 revision／事务 | 最终实际 Provider capability 一次合法/二次 E0382 检查通过 |
| must_use 约束 | 意外忽略自有 Result／Future 被拒绝；明确记录 let _ 与 drop 的实际限制 | 不把 Rust affine ownership 冒称强制完成保证 | 最终实际编译检查通过，显式忽略限制保留 |
| 受限任务原语 | 业务区直接调用受限 spawn 族被 Clippy 拒绝；合法适配与窄测试例外通过；覆盖实际使用的别名／包装形式 | 检查真实编译解析结果，不使用源码文本黑名单或 blanket allow | 最终正反例与生产 Clippy 通过，没有放宽例外 |
| 命令声明与注册覆盖 | 新增未进入异常边界的命令不能通过现有契约检查；合法命令通过 | 不只断言宏名称存在；实际请求执行仍由产品场景验证 | 最终 native-parity 14 项通过；实际请求证据见 E2/E9 |
| Catalog 实际门禁 | 从正式入口运行所需 Clippy、编译与边界检查，保留失败退出结果 | cargo build 通过不能代替 Clippy；不能跳过门禁制造通过 | 尚未完整闭环；见下方工程证据状态及 verification.md |
| 发布 panic 策略 | 核对实际构建配置与支持范围，在匹配构建上注入 unwind；abort 使用隔离重启核查 | 编译、fixture、原生与真实 Provider 分层记录 | 尚未完整闭环；见下方工程证据状态及 verification.md |

### Engineering Evidence Status

- A 与新 init 已进入 `8efc5771c`；原共同接口、进程/reader/native lease、TaskOutcome 及响应投影均已接线。
- [host-task-boundaries](../../../quality/cases/contracts/host-task-boundaries.test.ts) 的真实 Host 私有 owner、must_use、std/Tokio 别名、窄例外和消费式 Provider capability 正反例共 9 项，以及生产 Clippy 在最新正式运行通过。旧 before-hook 和六项生产拒绝保持历史失败记录；没有放宽例外。
- 同轮 native-parity 14、typecheck 10、source-size 6、frontend 3（含最终 chunk）通过。随后最终 Catalog `2026-10-08T13-34-19-033Z-4d054f49` 已将最后修正纳入冻结材料，source-size 6、typecheck 10、native-parity 14、host-task-boundaries 11 全部通过；未选择完整 core 或 frontend，不能替代完整 Host 门禁。
- CR 最终正式 Catalog `2026-10-08T14-40-03-034Z-f9210a99` 纳入全部生产修复：Core Rust 747 passed、2 skipped；Host 983 passed、1 个非 B fixture failed、64 skipped。其他五组 Definition 全部通过；整个 Catalog 保持 failed，Host 失败后的该 Definition 续步未执行。用户授权保留此失败及 Agent 前置失败后进行工程合入。
- E9 为新 init 的隔离 debug App。没有声明正式发布 panic profile 验收；SIGABRT 和两次持久回读仍属于 E8 的独立 Rust 进程。

## Evidence Ownership

- Rust 单元测试邻近被测 owner；独立测试文件使用 `#![cfg(test)]` 并由 `#[cfg(test)] mod tests` 接入。跨边界与端到端保留在 `quality/`。
- 完整 Core、Host 和前端构建走现有 Catalog。不要多处重复跑同一个昂贵全套，不修改无关失败断言。
- 原生 App 使用隔离数据，记录实际构建身份、操作、可见结果及必要回读。浏览器 fixture 或 Rust 进程复现不代替打包 App。
- 真实 Agent 使用原有工具身份与协议，分别记录结构化失败、断连、后续回读和不重放；模拟 MCP 调用不能冒称真实 Provider。
- 故障注入只作用于隔离材料，不修改或重新运行原用户故障业务 Change。
- 当前 Current coverage 报告只描述已成立 Scenario 的 Catalog 映射，不覆盖本 Proposed delta。实际文档检查结果见 [verification.md](verification.md)。

## 2026-10-26 删减修订

按本次授权撤回低频异常的递归恢复承诺：删除通用两阶段任务与类型擦除、监督故障准入锁、回执层重复 panic 捕获。普通 Result、实际阻塞工作完成、资源 owner 收束继续保留。旧监督故障／恢复及处理链再次 panic 的历史测试记录不作为本次承诺或通过证据。验证使用现有任务接收、普通失败、调用方离开与资源收束测试，不新增防止代码回来的扫描或门禁。当前修订的实际执行结果见 verification.md；原生 App 与真实 Agent 尚未验证。

| 修订 | Capability | Requirement | Scenario | 验收与证据 |
| --- | --- | --- | --- | --- |
| ME-R1 | managed-execution | 任务接收复用应用生命周期 | 普通结果处理失败 | task_supervisor::tests::ordinary_error_survives_settlement_failure_before_and_after_await，普通主次错误保留；本次执行见 verification。 |
| MP-R1 | managed-process-execution | Host 接口显式拥有同步与异步执行边界 | 异步阶段批量更新原回执 | ManagedExecution 普通成功、失败与必要保存测试；无 Drop 补写承诺。 |
| MP-R2 | managed-process-execution | Host 接口显式拥有同步与异步执行边界 | 有限同步材料操作保留完整结算 | 复用既有 blocking adapter 修正 Review、Draft、Candidate、Definition interaction 和 Agent context 的有限同步边界；Host 编译与领域测试，不等同真实 Agent／原生验证。 |
| MP-R3 | managed-process-execution | Host 接口显式拥有同步与异步执行边界 | 停止等待不等于停止资源 | task_supervisor 的 started blocking worker、process output 与 command_execution 的真实子进程超时／取消测试。 |
