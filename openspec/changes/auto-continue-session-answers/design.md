## Context

会话交互统一定义接续条件。Modal 保持跨轮可答，Blocker 仍阻塞 Change 推进。

## Decisions

- 移除客户端接续开关。Host 首次保存有效回答时同时登记接续意图，按请求去重，历史回答不补发。
- 普通回答用 `response: null` 重试已有接续。Definition 修订仍须校验草稿已采纳。
