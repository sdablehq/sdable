## ADDED Requirements

### Requirement: 工作区准备可复用已验证的 Agent 资源

Change 工作区准备和显式校验 SHALL 在 Git owner 发布已验证目录及 Provider 所需根。正常 Agent 复用同一工作区事实。Git 写入排他、精确材料校验与破坏性操作继续服从各自的所有权。

#### Scenario: 执行入口复用准备后的工作区

- **WHEN** Change 已完成 Working 工作区校验且随后开始 Agent Turn
- **THEN** Turn SHALL 可直接消费已验证目录和原生权限根
- **AND** 用户主动检查工作区 SHALL 使用真实 Git 观察结果

#### Scenario: Attempt 准备命令仍在运行或失败

- **WHEN** 当前 Attempt 的工作目录已验证，但对应准备回执仍在运行、失败或属于另一工作区修订
- **THEN** 正常 Agent Turn SHALL 等待该 Attempt 的成功或跳过回执
- **AND** 已提交的准备回执由所属 owner 恢复，普通 Turn SHALL 复用它而无需重读 RuntimeStore
