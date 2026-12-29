## Why

相同问题在普通会话中只需发送，在 Change 阻塞卡中却要求用户选择是否调度来源会话。参考 [T3 Code 问题提交](https://github.com/pingdotgg/t3code/blob/b6f601d4da631109ac15e85c9389e716b4976619/apps/web/src/components/chat/ComposerPrimaryActions.tsx#L81-L102)，让提交答案直接表达回复意图。

## What Changes

- Questions、Form、URL 在 Modal 和 Blocker 各保留一个肯定动作。Host 按有效回答登记接续，沿原队列投递。失败仅重试接续。
- 保留 deferred 的 Change 阻塞、聚合和历史。普通 Modal 跨轮可答，不影响自动推进。

## Impact

会话交互定义接续规则，界面、队列、子会话和托管各自保留展示、调度和授权边界。沿用现有存储，不追发历史仅处理记录。WorkRound 决定、Definition 修订、原生权限和执行授权保持独立。
