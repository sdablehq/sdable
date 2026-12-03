# 保持 Session 草稿展示与创建绑定一致

## Why

Human 将 New Session 拖到 Change 后，空白会话显示该 Change 的上下文，但反馈首次建立的 Session 没有绑定该 Change。必须让展示与首次提交由同一份 Draft 归属驱动，不能让导航选中项或另一个入口重新解释绑定。

## What Changes

- 沿用 ChatDraft 的 SessionSpace、Subject、contextChangeIds 与 trigger，作为空白会话展示和首次提交的同一来源。
- 拖放到 Change 后复用 Change 内新讨论入口；普通点击仍建立总体 Draft。
- 验证真实指针拖放、空白展示、首次提交、失败重试及后续普通点击之间的范围一致性。

## Capabilities

### Modified Capabilities

- `agent-conversation`：澄清「Chat Draft 与 Agent Session 相互独立」中的拖放入口与所见即所得绑定。

## Impact

范围限于前端 Draft 入口与提交、对应浏览器回归。保留 Host/Core 的身份验证及持久化责任，不修改存储结构、既有 Session 归属或 Change 生命周期。相关 active Change `unify-discussion-session-selection` 修改 Rail 展示，继续保持独立边界。

本次使用外部开发工具，测试不能代替原生 SDable、真实 Agent 或 Human Accept。
