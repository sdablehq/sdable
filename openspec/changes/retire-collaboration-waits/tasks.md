## 冻结 F1

施工者负责 14–16。起点 b65e8c16b98259f6481489435f37a20cab18ebc2 含已有工作树输入，本机证据根为 .test-results/parity-collaboration，start 下有 head、status、dirty.patch、others、untracked.tar。已在施工前比对无历史范围审查者 scope 的独立全集（scope.md），九项一致。下文 Host 路径相对 apps/desktop/host/src，未标前缀的 Rust 模块在 agent_runtime。各项判据以本版 [任务书](../../../docs/plans/agent-contexts/collaboration.md) 和指明的本地规范为准，五项均必验。

| 编号 | 原始依据与触发 | 应观察结果和起点裁决 |
| --- | --- | --- |
| 14a | isolate-agent-callback-ownership / session-interactions。readers.rs（acp_transport）80–159、acp_permission/policy.rs | 保留。协商后的反向请求走一个入口，同内容并发、相同编号不同连接、数字与字符串以及方向隔离。撤回一条，另一条只能答一次，独立消息可继续。 |
| 14b | 同条款。acp_permission 的 complete/cancel_key、acp_elicitation 的 finish/cancel/complete_url | 保留授权政策、表单校验、撤回、过期及关闭。G14 对端完成 URL 时必须只答一次、清理原弹窗且继续读帧。 |
| 14c | auto-continue-session-answers / session-interactions、capabilities/interaction_native.rs、durable_interaction_tests/request_recovery.rs | 保留。持久答案按来源锚点保存与接续，原生答复过期不可补发。 |
| 15a | turn-surface、tool-results。mcp_registry::DeliverySurface、acp_mcp_bridge/request.rs | 保留。查询原会话目录，执行复核原工具和准入，回放禁止执行，错误归原逻辑调用。 |
| 15b | tool-requests 的并发及取消条款。acp_mcp_bridge::serve_bridge_client、crates/agent-transport/src/bridge.rs | 长调用不能阻塞查询。请求或连接取消仅撤销所属等待，其他调用可用。G15 结束、替换或移除工具面还须撤销旧等待，独立业务和健康连接回复不受牵连。 |
| 15c | tool-requests 的失败范围。deliver_response、concurrency_tests.rs:283、replay_tests.rs | 保留。隔离拒绝零写，批准一次，丢回复按原身份查已提交事实，重连、重开及回放不追加。 |
| 16a | delegated-sessions 及 auto-continue-session-answers、persist-local-session-history，governed-sessions、reviewer-continuation。delegation.rs、commands/session/subagents 和 subagent_communication | 保留。按父子绑定管理寻址、消息、受管接续和停止。原生关系只定位活动，子结束不结算父，重放不发起委托。 |
| 16b | add-agent-notifications。acp_host.rs:537–545,646–726、notifications/delivery.rs | 保留。旧请求取消、超时后返回不能占用新查询或消费新事实，历史回放不产生通知。 |
| 16c | 同上。commands/session/agent_turn_execution/mod.rs:528,783、ideas.rs:344–418、workspace.rs:261–328 | 保留。同时存在两类变化时，工具结束只允许合格 Workspace 提前交付，Observer 下一自然轮提供，成功才确认，绝不伪造用户输入。 |

上游行为对照采用 Orca 9cd269192b8e1b326e2f6ddffd0958e509ffcf59 的 src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts:306–318（原回调）及 src/main/acp/timeline/acp-subagent-update.ts:114–155（父子活动与回放），T3 b050b3b7341fc0296070a4f6866969c7feca1fb1 的 packages/provider-acp/src/server/mcpOverAcpBridge.ts:253–315（连接内编号、停止和释放）。业务交付和取消粒度依本地承诺。05 未切 SDK，新客户端切换验证不适用。align-provider-driver-routing P06-20 和 retain-agent-delivery-evidence 的驱动与输入交接不变。

## 按任务放行

- [x] T14 → G14。只改 acp_elicitation.rs。起点读帧器 126–138 调 complete_url → finish:116–149。写完后仍持有 admission 调用生产回调。commands/session/agent_turn_execution/handlers.rs:39–47 → capabilities/interaction_native.rs:19–35 → capabilities/interaction.rs:118–165,52–60 清理尚在等待的弹窗，调用原 responder 再进 finish 卡在同一把锁。读帧无法继续。F1 无前置，施工者于 2026-12-30 08:14 UTC 依据该可达链放行。
- [x] T15 → G15。限 mcp_registry.rs、acp_mcp_bridge.rs 及其 request.rs。commands/session/agent_turn_execution/mod.rs:613 发布，finish.rs:55 常规结束只清准入。mcp_registry.rs:91–138,末尾 clear 未通知已派发者，acp_mcp_bridge.rs:138–154 只绑定连接请求。连接复用时 commands/session/subagent_communication/mod.rs:166–189 的唤醒和 commands/change/evidence/ready_synchronization/mod.rs:45–90 的 Git 等待收不到原轮撤销。F1 无前置，施工者于 2026-12-30 08:14 UTC 依据该可达链放行。

## 验收

- [x] 复用 Host 交互、桥并发和重放、通知、工作区与委托回归、ACP Sidecar 和仓库检查。生产重入和原轮撤销结合源码裁决，不新增验证。
- [x] 固定同一候选并由范围、正确性两人独审，必要时集中修复及局部复验。
- [x] 一条真实 Settings 主线，独立标识、端口、项目。检查组件、认证和模型，选择可用的本机 Agent 和请求批准，经 Chat 发唯一合成输入，在隔离工作区按不同标记拒绝及批准写入，核对实际次数和会话，重开核查无追加。丢回包用已有受控桥回归，真实路径不强断未知写入。其他域的多驱动切换、凭据修复、投递及历史专项不作本域实测。

实际结果和执行顺序见[验收记录](evaluation.md)。
