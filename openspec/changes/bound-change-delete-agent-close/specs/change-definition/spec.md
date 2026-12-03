## MODIFIED Requirements

### Requirement: 删除保留方案而移除清除记录

系统 SHALL 仅允许 Draft、Running、Ready 执行 Delete。Host SHALL 在持久清理步骤中先按 workspace-runtime 的 Delete／Remove 规则请求关闭并停用所属 Session，再清理所属执行资源、所有 Session 与对话、ActionExecution、Attempt、Candidate、Evidence 和 Gate 结果，成功后 Core SHALL 将 Change 置为 Cancelled。无绑定及其他 Change 的 Session SHALL 不受影响。系统 SHALL 保留界面 Description、Requirements、Common 的权威内容及方案所需依赖，SHALL NOT 承诺恢复原执行现场。Cancelled SHALL 仅允许 Remove 永久清除记录；Done SHALL 拒绝 Delete 与 Remove。独立 Cancel 命令及其生命周期入口 SHALL 被移除。

#### Scenario: 删除未完成的 Change

- **WHEN** Human 确认删除 Draft、Running 或 Ready Change
- **THEN** 清理成功后 SHALL 保留同一 Change 的完整可见方案并进入 Cancelled
- **AND** 所有执行记录和 Session SHALL 被清除，不保留原执行绑定

#### Scenario: 删除完成的 Change

- **WHEN** 请求删除或移除 Done Change
- **THEN** Core 与 Host SHALL 在任何清理前拒绝，UI SHALL 不提供按钮

#### Scenario: 移除保留的方案

- **WHEN** Human 在 Cancelled 确认 Remove
- **THEN** 系统 SHALL 永久移除 Change 记录及对它的上下文引用
- **AND** Cancelled SHALL 不提供 Delete，非 Cancelled SHALL 拒绝 Remove

#### Scenario: 清理失败后重试

- **WHEN** 停止执行、资源清理或持久化失败
- **THEN** UI SHALL 显示错误并允许重试，SHALL NOT 显示成功或乐观进入 Cancelled
- **AND** 已清理的资源 SHALL 不阻碍后续重试，原方案 SHALL 保留

#### Scenario: 确认操作使用用户语言

- **WHEN** 展示 Delete 或 Remove 确认
- **THEN** Delete SHALL 使用“将清除所有执行内容及会话，仅保留方案，便于日后重新发起。”及对应英文
- **AND** Remove SHALL 使用“将永久移除此方案及其记录，无法恢复。”及对应英文
- **AND** 确认文案 SHALL NOT 暴露 Attempt、Evidence 等内部概念

#### Scenario: 旧取消入口不可达

- **WHEN** 调用旧 Cancel Change 入口或通用阶段迁移尝试进入 Cancelled
- **THEN** 系统 SHALL 拒绝，不保留兼容转发或旧 Cancel 生命周期
- **AND** Agent Turn 的停止与取消 SHALL 保持独立且不受影响
