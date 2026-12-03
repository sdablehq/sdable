# Scenario coverage

| Spec / Requirement / Scenario | 可执行证据与范围 |
| --- | --- |
| Proposed agent-conversation / Session 独立拥有普通消息队列 / 首条消息接纳回执不依赖 Turn | `apps/desktop/src/features/projects/useProjectEntrySessionActions.vitest.test.ts`：无 Turn 首发回执通过生产 invoke/观察器到总体及 Change Session 绑定；忙碌态结束；再次消费同一 Draft 不重发 |
| Current agent-conversation / Chat Draft 与 Agent Session 相互独立 / 首条 Human 消息被接纳 | 同一测试检查真实 Session 成为当前选择，原 Draft 提交保存接纳结果 |
| Proposed 同一 Scenario 的完整 Turn 失败分支 | `apps/desktop/src/lib/applicationErrorResults.vitest.test.ts`：首发专用发送、既有 Session 专用发送及中断编辑均保留 Action 身份；无 Action 的真实失败使用 Turn 身份；中断不推断为故障 |
| Current 的失败、拒绝与恢复语义 | 同一 Session actions 文件既有失败、未接纳、未知结果与原身份恢复回归；`lifecycleResult.vitest.test.ts` 保留未接纳结果 |

该 delta 保留原 Requirement 的全部已有 Scenario；队列派发、重试、停止与重启行为未修改，不新增或改写 Current Catalog 基线。测试由原生 Vitest 发现；实际执行结果记录于 verification.md。受控 IPC 和前端生产消费者不代表原生 App、真实 Host/Provider/Agent、Human Accept 或发布证据。
