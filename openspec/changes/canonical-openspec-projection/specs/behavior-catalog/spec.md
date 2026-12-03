## MODIFIED Requirements

### Requirement: Current Specs 投影保留权威文件层级

系统 SHALL 在检查已注册 Project 的 Current Specs 时，以 Sdable 管理的 OpenSpec runtime 读取项目 `openspec/specs` 下的权威 Spec，并通过官方 JSON 投影每个 Spec、Requirement 及 Scenario 的标题、正文和源顺序。文件 inventory MAY 保留路径、标题、物理摘要和 raw source，但 SHALL NOT 从 Markdown 重新解释 Requirement 或 Scenario 语义，也 SHALL NOT 将这些投影持久化为第二内容权威。语义读取 SHALL 使用已配置的 Node 直接调用受管 CLI。缺少配置或受管资源、进程启动失败、CLI 返回失败时，Current Spec 语义投影 SHALL 返回对应诊断；不得回退到 PATH、用户全局 OpenSpec 或本地 Markdown parser。

#### Scenario: 检查包含多个 Requirement 和 Scenario 的 Spec

- **WHEN** Human 进入 Specs 且项目 Spec 文件包含 Requirement 正文与多个 Scenario
- **THEN** 投影 SHALL 保留每个 Requirement 的标题、正文和源顺序
- **AND** SHALL 保留每个 Scenario 的标题、正文和源顺序
- **AND** SHALL 使用项目绑定的 managed OpenSpec JSON projection

#### Scenario: Spec 文件内容在两次检查之间变化

- **WHEN** 权威 Spec 文件在两次语义检查之间发生变化
- **THEN** 后一次投影 SHALL 从当前文件内容对应的官方 JSON 重新建立
- **AND** SHALL NOT 从 Change-owned Requirement 或数据库缓存恢复旧正文

#### Scenario: Current Spec 语义 runtime 不可用

- **WHEN** Current Spec inventory 非空但 managed OpenSpec 或所需 Node 不可用
- **THEN** Current Spec 语义投影 SHALL 返回缺失配置、资源或本次实际执行的失败；CLI 非零退出时保留退出状态与命令诊断
- **AND** SHALL NOT 以空 Spec、原始 Markdown 猜测或 global OpenSpec 替代
