> 2026-10-15 部分推广记录：“显式运行采纳选择与资源替换保持一致”完整 Requirement（5 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

## Why

Human 需要在 Running 阶段调整下一次运行的 Service 选择。现有界面将选择编辑绑定到 editDraft，运行启动又优先复用 Attempt 已冻结的选择；仅开放勾选不能让再次运行采纳新选择。

## What Changes

- 可编辑 Draft 与健康 Running 允许保存下一次运行的 Service 选择，Ready、Done、Cancelled 及既有拒绝状态保持只读。
- Approve & Run 与 Human 明确再次运行在准入时读取一次已保存选择；组件检查、资格校验、启动计划与实际启动消费同一份输入。此后的编辑留给下一次运行。
- 再次运行可从有服务切换到无服务、从无服务切换到有服务或替换服务。替换前由既有 owner 收束旧运行资源，失败保持真实状态和可重试边界。
- 单独 Preview 启停、重读与 App 恢复沿用本轮快照中的选择。仅编辑下一次选择不改写当前 Preview、历史 Capture、Evidence、Requirement 或复核事实。
- 运行配置直接展示下一次服务选择，移除下次生效、本轮选择摘要及依赖自动启动的描述文字；不增加持久化待生效状态。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- workspace-runtime：明确 Change 可编辑选择与一次运行快照的采纳边界。
- managed-execution：启动检查和实际执行消费同一份准入快照。
- preview-runtime：独立 Preview 启停不采纳下一次选择。
- change-workspace-presentation：Running 可编辑下一次选择，配置区精简为服务选项及必要的读取、保存错误。

## Impact

复用 ChangeRuntimeSelection、AttemptRuntimeBasis、runtime_revision、Change Runtime capability、ActionExecution 和现有清理 owner。允许同一 Attempt 在显式再次运行时建立新运行基础，不要求新建 Attempt、工作区、生命周期或存储格式。存储字段与历史 payload 含义不变。

此 Change 同步协调 retain-runtime-configuration-visibility 与 clarify-preview-runtime-configuration 的后续边界，并为 align-evidence-review-contract 标明显式新运行与动态状态恢复的区别。Current 不在本任务中提前推广。

开发仍为外部 manual-governed。用户已授权方案、Spec、独立 Agent 施工与审查、相称验证及受控合并 init；Git 合并不代替产品内 Definition 确认、Ready、Human Accept 或发布。
