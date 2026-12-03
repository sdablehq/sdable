# 修复新 Session 首发接纳回执的错误观察

## Why

普通首发已改为持久入队后返回 `{ session, eventCount }`。全局错误观察器仍将 `start_and_send_agent_message` 统一强转为完整 `AgentTurnResult`，读取不存在的 `turn.actionExecutionId`，使已成功接纳的请求进入前端失败恢复路径。

## What Changes

- 让首发结果观察按实际回执区分入队接纳与完整 Turn 结果。
- 保留专用发送、中断后编辑的同源失败观察。
- 用真实 Host 回执形态通过生产 invoke 和 Draft 提交消费者验证 Session 绑定、忙碌态收束及不重发。

## Capabilities

### Modified Capabilities

- `agent-conversation`：明确首条消息的接纳回执不依赖 Turn。

## Impact

范围限于前端结果观察器及邻近回归测试。不修改 Host 队列、持久化格式、派发、恢复或 Human 授权。Current 的「Chat Draft 与 Agent Session 相互独立／首条 Human 消息被接纳」继续适用。相关 active Change `fix-session-draft-binding`、`stabilize-session-failure-recovery` 保留各自的 Draft 归属与历史恢复边界。

本次为外部工程修复，不代表 Sdable 自托管、Current 推广、Human Accept、合并或发布。
