## Why

用户在回复仍显示为流式时按 Enter，原生 Turn 可能已结束。当前发送把前端的能力缓存传给 Host 作为是否尝试 Steering 的开关，并把明确未消费的请求挂起。同一会话迟到的 bridge 回执还可能结算错误的请求。

## What Changes

- 发送只提交普通消息。Host 使用真实活动 Turn、连接能力和队列顺序选择去向。
- 仅在明确收到 `promptRequired/noRunningTurn` 时允许同一普通消息退回队首，等待 Host 正常结算后按同一身份派发。
- Bridge 按自己的在途请求匹配结果。Stop、交互接续、未知投递和旧暂停队列沿用现有恢复边界。

## Impact

依赖 `deliver-steering-at-native-boundaries` 的原生安全边界，本差量及该 Change 中重叠的 Requirement 保持相同含义。涉及 Composer 发送协议、Session 队列、Host/ACP 投递与 bridge 请求生命周期。
