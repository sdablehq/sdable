## Why

移除自定义入口后，用途设置仍可能把旧缓存解释为待检测，甚至继续显示已就绪。需要区分尚未检测和已不在目录，并验证重新打开配置后选择与启动依据一致。

## What Changes

用当前登记表核对显式选择，保留失效引用以便修复。覆盖两个自定义入口的更名、移除和重读，以及默认选择与 Discuss 覆盖的独立解析。复查组件校验、认证失效与编辑冲突。

## Proven

沿用[接入评估](../../../docs/plans/agent-foundation-assessment.md#接入与管理)确认的 Rust 目录、受管配置、系统钥匙串和现有设置控件。复用原有[启动输入](../preserve-custom-agent-launch-inputs/tasks.md)和[设置验证](../unify-agent-settings-and-launch-status/verification.md)。

## Impact

影响 agent-collaboration/intent-selection 和 connection-preparation 的验收。保留默认候选顺序、关联身份、凭据归属和现有存储格式。
