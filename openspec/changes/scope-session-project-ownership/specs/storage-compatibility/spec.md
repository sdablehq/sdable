## ADDED Requirements

### Requirement: Session 行由 Project SQLite 的 owner 归属

统一 Project SQLite 中的 Session 行 SHALL 归属于数据库 owner。Session 索引 SHALL 使用库内实际筛选字段。业务 Session、消息、命令与对外投影 SHALL 继续提供原项目身份。

#### Scenario: 相邻版本移除 Session 冗余项目列

- **WHEN** 存储执行器从已登记的相邻来源转换，且所有 Session 行属于数据库 owner
- **THEN** SHALL 在同一事务移除冗余项目列、重建索引并更新数据库版本
- **AND** SHALL 保留 Session 业务数据、Turn 与锚点引用及项目身份
- **AND** 失败时 SHALL 保留原版本与原始数据，重启后从最近提交的版本继续

#### Scenario: 读取项目会话使用已验证的归属

- **WHEN** 已通过项目库生命周期验证的连接读取会话或其导航摘要
- **THEN** SHALL 使用数据库 owner 作为 Session 项目身份
- **AND** SHALL 按会话范围查询，无需重查逐行项目归属
