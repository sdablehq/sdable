# Scenario coverage

本表对应本 Change 唯一的 Requirement 与其 2 个 Scenario。执行结果与限制记录于 [verification.md](verification.md)；绑定本身不声明执行成功。

| Capability | Requirement | Scenario | 验证 owner | 证明内容 |
| --- | --- | --- | --- | --- |
| agent-collaboration/provider-opencode | OpenCode 按目标 Turn 的消息切换认定同轮消费 | 接纳后原 Turn 的助手输出切换消息 | `providers/opencode_steering/tests.rs::opencode_confirms_consumption_at_the_first_new_assistant_message`；`providers/opencode_steering/tests.rs::opencode_does_not_miss_a_switch_that_arrives_before_the_receipt`；`providers/opencode_steering/tests.rs::real_opencode_settles_at_the_first_new_assistant_message`；`steering/delivery_tests.rs`；`session_controller/history/steering_tests.rs` | 同一 A 的多个分块与工具结束不结算；首个 B（含 reasoning）触发一次消费；回包与输出交错时不遗漏 B；Host 在原 Turn 的助手事件上记录唯一锚点，B 保持在切点之后；真实 OpenCode v2.5.1 的同一 Turn 内 messageId 切换、`STEER_ACCEPTED` 与原生 A→输入→B 顺序被核对 |
| agent-collaboration/provider-opencode | OpenCode 按目标 Turn 的消息切换认定同轮消费 | 原 Turn 结束前只有接纳或同一段输出 | `providers/opencode_steering/tests.rs::opencode_keeps_the_input_unknown_when_the_turn_ends_without_a_switch`；`providers/opencode_steering/tests.rs::opencode_does_not_borrow_output_after_a_disconnect`；`providers/opencode_steering/tests.rs::opencode_reports_a_cancelled_turn_as_unknown`；`steering/negotiation/tests.rs`；`connection_capabilities/tests.rs` | 同一 messageId 结束或断连、取消时不借用其他输出确认；保留原认领并按既有 Uncertain 规则处理，不发布成功消息；未声明或未验证的连接不启用 Steering |

## Requirement 级核对

| 合同点 | 验证 owner | 证明内容 |
| --- | --- | --- |
| `injected` 只解释为接纳 | `providers/opencode_steering/tests.rs::opencode_reads_only_its_own_receipts`；`opencode_steering/tests.rs::opencode_confirms_consumption_at_the_first_new_assistant_message` | 未知回执报错；接纳后仍等待同一原 Turn 的 A→B 才报告消费 |
| 推定归适配器，Host 沿用既有结算与位置 | `opencode_steering/tests.rs`；`steering/delivery_tests.rs`；`session_controller/history/steering_tests.rs` | 适配器持有观测与屏障；Host 只使用既有 `SteeringSettlement`、助手事件与边界投影 |
| 显式 Steer 接入声明 | `agents/catalog/integration/tests.rs`；`steering/negotiation/tests.rs` | OpenCode 由 `Unverified` 改为 `NativeBoundary`，并只接受本家声明 |
