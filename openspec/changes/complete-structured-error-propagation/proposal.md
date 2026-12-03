# Complete structured error propagation

## Why
The shared error catalog and transport exist, but internal String boundaries, asynchronous diagnostic snapshots and UI message extraction discard source information before that transport runs. Fixing only the storage preparation response cannot prevent the same failure in startup, recovery and runtime interaction.

## What Changes
Use the existing ScopedError, ErrorScope, CommandError/AppResponse and AppResponseError contracts throughout reachable failure propagation. Retain original identity, typed causes and handling errors across module, background, runtime process and presentation boundaries. Keep terminal log summaries and external process output as projections, never as replacements for available structured failures. Add executable boundary regressions and strengthen the engineering rule.

## Impact
Affected Current: error-reporting, particularly stable identity, diagnostic transport, startup diagnostics, handling failures and shared presentation. The former unify-stepwise-storage-upgrades storage behavior is now carried by Current after the 2026-09-30 scoped closeout; fix-update-error-identities retains its own Proposed scope. This change does not reset user data, rewrite migration ledgers, change recovery authority or imply Human Accept. Historical source-bound migration compatibility must be reviewed explicitly before any conversion implementation changes.

## 2026-10-18 MCP 结果契约衔接

本次 MCP 衔接已推广到 [Current 工具结果](../../specs/agent-tool-access/spec.md)与 [Current 错误报告](../../specs/error-reporting/spec.md)：常规拒绝默认不上报、异常沿既有旁路报告，业务终态与调用结果分别表达。Ready 与 Evidence 分别遵循 [Current Ready](../../specs/ready-acceptance/spec.md)和 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)。本 Change 的其他差量仍保持原状态，非 MCP 协议不变；旧验证记录不自动证明本轮行为。实际证据、保留失败与未验证范围见本次实施记录。
