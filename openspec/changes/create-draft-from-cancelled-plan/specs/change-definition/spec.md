## ADDED Requirements

### Requirement: 从 Cancelled 方案创建独立 Draft

Human SHALL 能从已完成清理的 Cancelled Change 创建一个新的 Draft。新草稿 SHALL 复制原方案的标题、Description、OpenSpec 文档及手工录入的可视结果要求正文。可视结果要求 SHALL 使用新草稿自己的 Requirement 身份。源记录、时间和历史 SHALL 保持原样。新草稿 SHALL 使用新 Change／Workspace 身份及实际创建时间，按正常 Draft 初始化。项目配置、目标材料、上下文引用、已准备好标记、旧确认、冻结 Definition、OpenSpec 派生 Requirements 及执行成果 SHALL NOT 被复制。Host SHALL 依普通新建规则解析注册 Project 当前 Git 来源的目标引用和观测提交，并与新 Draft 原子保存；已有成功回执的重放 SHALL 不重新解析 Git。复制的 OpenSpec 文档 SHALL 保留供阅读，待正常流程按新草稿的材料校验后才能取得适用性和派生 Requirements。此操作 SHALL NOT 启动执行或 Agent。

#### Scenario: 从 Cancelled 方案新建草稿

- **WHEN** Human 对当前 revision 的 Cancelled 方案发起新建
- **THEN** 系统 SHALL 创建新的可编辑 Draft，保留上文定义的方案内容，并保留原 Cancelled 记录
- **AND** 新草稿 SHALL 持有本次从 Project 解析的目标引用与观测提交，供 Git 摘要和启动预检读取
- **AND** 即使标题、Description 或文档相同，新的独立操作 SHALL 取得独立的 Change ID

#### Scenario: 新草稿的 Git 材料读取失败

- **WHEN** 新建请求尚无成功回执，且 Host 无法取得普通新建所需的 Git 目标引用和观测提交
- **THEN** 系统 SHALL 保留原 Git 错误，并不产生草稿、创建事件或成功回执
- **AND** Git 材料恢复后，Human SHALL 可重试原请求

#### Scenario: 来源失效时不创建

- **WHEN** 来源缺失、归属不符、已接纳永久移除、阶段不符或 revision 过期，且该命令尚未成功
- **THEN** 系统 SHALL 拒绝创建且不产生草稿或创建事件

## MODIFIED Requirements

### Requirement: 删除保留方案而移除清除记录


系统 SHALL 仅允许 Draft、Running、Ready 执行 Delete。Host SHALL 在持久清理步骤中先按 workspace-runtime 的 Delete／Remove 规则请求关闭并停用所属 Session，再清理所属执行资源、所有 Session 与对话、ActionExecution、Attempt、Candidate、Evidence 和 Gate 结果，成功后 Core SHALL 将 Change 置为 Cancelled。无绑定及其他 Change 的 Session SHALL 不受影响。系统 SHALL 保留界面 Description、Requirements、Common 的权威内容及方案所需依赖，SHALL NOT 承诺恢复原执行现场。Cancelled SHALL 允许从保留的方案新建独立 Draft，或通过 Remove 永久清除记录；Done SHALL 拒绝 Delete 与 Remove。独立 Cancel 命令及其生命周期入口 SHALL 被移除。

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
