# 会话工具的失败回执与应用通知

## Why

Agent 提交缺少 `Why` 的 proposal，需要知道如何修正文档。安装包缺少 OpenSpec CLI 时，同一个工具也要向 Agent 解释失败，Human 则需要看到应用故障。Plan 当前将两者统一包装成常规拒绝。反向偏差出现在创建 Change 和创建 Principle 的输入解码路径，Agent 填错字段可能触发应用错误通知。

## What Changes

- 在全部会话功能上使用同一决策顺序：先确认协议请求能否路由，再判断该工具是否履行了操作，最后区分纯业务拒绝和需要报告的故障。
- Agent 继续收到标准工具结果、具体原因及适用的业务数据。Host 从错误来源生成应用报告，桌面沿原错误身份显示 toast。
- 共享纯拒绝的判别和投影，在错误产生处修正 Plan、Change、Principles。Preview 的浏览器与原生工具在共同转发边界处理。

## Impact

通用路由与回执差量见[工具规格](specs/agent-tool-access/spec.md)。Plan 行为直接修改[原方案提交差量](../submit-project-plans-directly/specs/change-definition/spec.md)中「Agent 收到方案工具的所有 OpenSpec 错误」。报告与恢复复用 [error-reporting Current](../../specs/error-reporting/spec.md)。[设计](design.md)给出决策树、所有功能的适用边界和既有实现依据。[施工清单](tasks.md)与[验收矩阵](coverage.md)用于后续实施。本提案处于待实施状态。
