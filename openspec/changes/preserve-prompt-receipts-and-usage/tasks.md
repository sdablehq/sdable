# 交互与执行 F1

起点 b65e8c16b98259f6481489435f37a20cab18ebc2 加本工作树原输入，证据根为 .test-results/parity-execution/。head、status、start.patch（742b83c96057）、untracked.tar（dcb3125f9b23）、base/ 固定起点。下文行号均指起点。无历史 scope 先独立清点，复核后补明编辑删除、产物分发、失败对账及内部重试。逐项采用 execution.md 全五行、断线回归和 README 从设置到真实会话中本域承诺。11、13 以本地现行条款及活跃变更为准，12 采用 Orca 9cd269192b8e1b326e2f6ddffd0958e509ffcf59 的行为，路径相对 src/main/native-chat/agent-session-wire，以下省略 structured-agent-session- 前缀。未移植上游源码。

## 冻结清单

- 11a 引用、图片与正文同一接纳指纹和模型快照，位置顺序保真，缺能力发送前可修复拒绝。沿用 turn-admission、persist-local-session-history，structured_input::validate、message_queue::enqueue_with_blocks、agent_input.rs:22–146、connection_capabilities::admit_image_input、acp_turn_session.rs:149。
- 11b 仅已选授权材料、指南与交互接续，按轮携带指令，不串轮，保留压缩活动。沿用 context-materials、guide-discovery、turn-material-delivery、auto-continue-session-answers，agent_input::prompt_blocks、turn_material::prepare/settle、acp_host.rs:437–445,927。
- 12a 首条原子、重复核对、冲突拒绝、编辑删除、FIFO、暂停恢复、未知不重放。按 turn-admission 与 persist-local-session-history，沿用 message_queue.rs:200–858、turn::turn_for_submission。
- 12b 等打开、恢复和写锁后重核绑定与取消，写前停止零次，迟到就绪和重启不补发，写后取消有界并保留部分输出。delivery/delivery-loop.ts:247–281，termination/host-lifetime.ts 的 stopStructuredAgentSessionAgentUnderSerialize。沿用 dispatch::write、supervisor/admission、acp_transport、cursor_sdk、sdk_contract、timeout_tests，未发证据见 G12。
- 12c G12 对照 providers/dispatch-outcome.ts:14–29、src/main/acp/turns/acp-dispatch-rejection.ts:12–57、host/testing/unsent-codex.test.ts:58，结合 retain-agent-delivery-evidence、reconcile-agent-dispatch-evidence、reconcile-agent-delivery-after-reconnect。原输入分清确定未发、传输待确认、接收、明确拒绝及未知。断线保留已接收，无证据不报成功。超时不当拒绝，迟到按原连接、请求、reference 核对，不自动改终态或重发，沿用 cursor_sdk/receipts.rs:17–112。
- 12d 活跃追加按原轮一次且位置稳定，失效、换代或断线未知保留输入，不确认注入或另起轮。providers/dispatch-input.ts:86–120、steering.rs、boundary_tests、delivery_tests。普通 Composer 确证未消费时依 turn-admission:389–397 按原身份退回 FIFO，区别于指定原轮的追加。
- 13a 消息、工具进度、产物、订阅分发与用量归原轮，旧会话和回放隔离，不重复计量，缺失未知。按 session-history 与 execution.md，沿用 acp_transport/readers.rs:42–81、acp_updates.rs:194–427、cursor_sdk/turn.rs:175–221,378–421、input_replay::project_replayed_inputs、history/stream.rs:326。ACP 数值见 G13。
- 13b 仅匹配父轮显式终态可完成，内部重试不新开，断流与子结束不结父，终态落盘失败可对账。按 turn-settlement、persist-local-session-history，沿用 acp_host.rs:728–844、session_controller/settlement.rs:39–320。向 17 分交可见历史和独立回执。

## 差距与放行

- T12 → G12。message_queue.rs:779 在接纳即写 dispatched。Cursor send 的 notSent 在 cursor_sdk.rs:329–340 变为普通错误，ACP 匹配拒绝也在 acp_host.rs:827–843 变为普通错误。commands/session/agent_turn_settlement/mod.rs:41–63 只区分未知和失败，写前停止在 settlement.rs:366–395 只留中断。sqlite/write.rs:444、read.rs:287 与 session_message_queue/view.rs 无独立结论。重启无法核实未发和拒绝，历史 retain-agent-delivery-evidence/verification.md D1 同证。限写 Core session 队列与轮次、Host 驱动结果与结算及队列投影。
- T13 → G13。受管 Claude ACP 0.106.0 dist/v1/acp-agent.js:3327,4163 实发 usage_update，配套 sdk/dist/v1/schema/types.gen.d.ts UsageUpdate、Cost 定义会话快照。acp_updates.rs:419 只返 ControlOnly，acp_host.rs:900–911 不转交，消费者无从核实。限写 Host ACP 实时更新及 Controller 原轮观察。保留无正文控制分类，费用不归为单轮消耗。
- 无产品前置依赖，两项同批。仅运行现有相关回归、构建、独立双审及一次真实 Settings 主线。按当次可用性区分 Codex、Claude、OpenCode、Cursor，确认默认与实际路径、唯一发送、运行中追加、停止前后及重启冷读、不重发、主动原绑定续聊。缺认证不代登录，不计通过。对照当前输入，真实路径不能证明线级次数，依既有受控用例。

- 2026-12-30T08:15:09 UTC 执行者 execution 已核起点、F1 与独立清点，G12、G13 源码链足以证明用户可观察差距，放行 T12、T13。其余复用，不新增测试。

## 实施与验收

- [x] 1.1 T12 保留原输入派发、停止及回执证据。
- [x] 1.2 T13 关联实时 ACP 用量快照，保持回放隔离。
- [x] 2.1 运行已有相关检查并固定候选。
- [x] 2.2 独立双审与必要的集中修复和局部复验。
- [x] 2.3 隔离 Settings 主线、停前停后和重启核对。

[验收记录及未验证项](verification.md)。勾选表示执行完毕，结果分项记录。
