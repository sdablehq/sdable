## ADDED Requirements

### Requirement: Capture 独立归属 Attempt
Capture SHALL 以自身身份独立登记并归属 Project、Change、Attempt，保存原件、摘要与可证明来源。Binding SHALL 仅提供新捕获来源，不承担已登记 Capture 的存续条件；历史来源可读但不授予当前控制、启动或升级权限。

#### Scenario: 从当前运行登记原件
- **WHEN** 有效控制权下创建 Capture
- **THEN** owner SHALL 核对精确代次、发布原件并登记同一来源，原件、摘要与 verificationBasis 保持一致，失败保留恢复材料

#### Scenario: 原服务或 Binding 不再存在
- **WHEN** 原服务从新图移除、失去 Preview 或 Binding 被替换
- **THEN** Capture SHALL 仍可按 Attempt/Capture 身份列举读取删除，不加载 Bundle 或依赖当前 Binding
- **AND** stop 或重新 start SHALL 保留历史原件

#### Scenario: 历史原件不增加当前控制目标
- **WHEN** 有旧服务截图而当前仅有一个 Preview
- **THEN** 控制目标 SHALL 只包含当前运行并可唯一连接，独立历史查询仍返回旧原件
- **AND** 当前 Preview 能力 SHALL 来自该代冻结 Service；旧保留容器不得让已无 Preview 能力的服务成为当前目标

#### Scenario: 运行观测不覆盖独立登记
- **WHEN** 运行观测持有旧快照期间，Capture 创建或删除已成功提交
- **THEN** 运行投影写入 SHALL 保留最新独立登记，重开后新原件仍可访问、已删除原件不得复活登记

#### Scenario: 历史来源无法完整证明
- **WHEN** 旧记录没有捕获时运行代次与精确 Bundle 事实
- **THEN** 来源字段 SHALL 保持未知，不从后来覆盖的 Binding 或当前安装补写，不重算原摘要或证据基点

#### Scenario: 文件与登记提交失败后恢复
- **WHEN** 创建或删除在文件与记录提交之间失败，或提交不确定后重开
- **THEN** owner SHALL 根据正式独立登记恢复，无当前 Binding 也可完成；未确认材料保留，其他 Capture/Attempt 不受影响

#### Scenario: 最终删除遵守既有归属
- **WHEN** 已授权最终移除 Attempt 私有材料
- **THEN** owner SHALL 收束其独立 Capture 登记与私有原件，保留独立 Evidence，不将普通 stop 扩大为删除
