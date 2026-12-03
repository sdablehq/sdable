# 原因与修复边界

| 问题组 | 触发条件与证据 | 所属边界与修复 |
| --- | --- | --- |
| 首发回执被当作 Turn | Host `candidate_and_agent_turn.rs::first_message_receipt` 仅返回 session/eventCount；`applicationErrorResults.ts` 在成功传输后读取 turn.actionExecutionId；`desktop.ts::invoke` 将观察器异常抛回 Draft 提交 | 首发结果适配器按回执是否具有 Turn 分支；完整 Turn 复用既有观察逻辑 |
| 原回归未覆盖真实回执 | ProjectEntry Session actions 的首发夹具主要返回完整 AgentTurnResult | 增加无 Turn 的真实回执形态，经过生产 invoke、错误观察和 Draft 绑定；覆盖总体与 Change Session |

复用既有结果类型、错误观察器与 ProjectEntry harness。队列接纳的权威仍属于 Core/Host，Renderer 不补造 Turn、不重新派发、不改变失败恢复，也不引入新的控制面或运行时协议。完整 Turn 的失败诊断继续走原 Action/Turn owner。

一个修复批次：先登记 delta 与回归，确认原实现失败；随后只修改错误观察器，运行相邻测试、类型/构建基础检查和 OpenSpec/Scenario coverage。文件所有权限于本 Change、applicationErrorResults 及其测试、useProjectEntrySessionActions 的邻近测试。
