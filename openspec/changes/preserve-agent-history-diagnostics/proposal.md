## Why

旧项目可能只有历史缺口标记，没有本地正文。当前读取路径会把这种窗口当作还需自动请求原连接。命令行错误中的带前缀凭据名也可能漏过现有脱敏。

## What Changes

将只有缺口的窗口识别为已读取的部分历史。保留显式补齐入口，核对多页、重复图片和中断恢复。让 Agent 诊断与本地日志一致处理带前缀的凭据赋值。

## Proven

沿用[本地历史](../persist-local-session-history/design.md)的游标、原图引用和事件去重，以及[运维评估](../../../docs/plans/agent-foundation-assessment.md#数据与运维)中的分层状态与统一诊断入口。

## Impact

涉及 agent-collaboration/session-history 与 connection-preparation。保持现有历史格式、原绑定、投递和授权规则。
