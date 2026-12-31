## Context

依据 [节点 12](../../../docs/plans/agent-contexts/execution.md)、[取舍](../../../docs/plans/agent-foundation-assessment.md) 与现行 turn-admission、turn-settlement，以及活跃变更 reconcile-agent-dispatch-evidence、align-provider-driver-routing、persist-local-session-history。以 Orca [9cd2691](https://github.com/stablyai/orca/tree/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire) 源码为准。下列文件以该目录为基，省略 structured-agent-session- 前缀。原始基准与实测见 [验收](verification.md)。

## Decisions

- D1 按 providers/dispatch-outcome.ts:14–29 和 src/main/acp/turns/acp-dispatch-rejection.ts 的 admitAcpDispatch 区分传输、接收、明确拒绝和未知，保留确定未发。驱动已有派发回调、原生执行标识和带原始类型的错误。Controller 以原会话和 Turn 保存原生身份、错误和独立终态。ACP 的派发回调发生在写出后，Cursor 在 accepted 与 runId 均有效后调用，不能跨驱动把回调一律解释为接收。拒绝按匹配请求的有效错误判定，指令钩子报告不确定或回复畸形时保持未知。保留既有回执和诊断，不增设队列字段或日志。
- D2 按 delivery/delivery-loop.ts 的 run、prepare、handOver 和 termination/host-lifetime.ts 的 stopStructuredAgentSessionAgentUnderSerialize，等待与停止分开，写前复查本次绑定和取消。沿用 06 建立的 Admission、ACP 和 Cursor 写路径。Stop 不代替释放。
- D3 按 host/testing/unsent-codex.test.ts 的 proven unsent，超时不等于拒绝。Cursor 迟到证据沿原连接、请求编号和 reference 在已有窗口内核对。既有 Turn 终态不重开，重启不补发。
- D4 按 providers/dispatch-input.ts 的 assertLiveInputTurn、withLiveBatchTurn 和 markPickedSteer 区分指定原轮与普通跟进。原轮失效不另发。只有普通 Composer 已明确未消费的 noRunningTurn 按 turn-admission 的「原 Turn 在引导前结束」回到 FIFO。已注入只发布一次，未知仍由用户决定。
- D5 保留 Core 唯一队列和 Controller 结算权。只借鉴行为，未引入上游源码、日志或调度循环。追加已有独立投递结果和位置，不把追加标作普通 Prompt。

## Risks / Trade-offs

诊断是有界的辅助证据，轮转后不可仅凭队列的 dispatched 推断接收或未发。旧记录不回填。错误、迟到或无接收证据不能推断成功。接收不能替代执行结果或项目验收。

## Migration Plan

沿用已有队列存储和单一路由。升级及回退均先结清或暂停原绑定，核对原会话与未决输入，不回放。
