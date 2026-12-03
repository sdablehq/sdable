## ADDED Requirements

### Requirement: Change 记录使用 Project SQLite 的 owner

单项目 SQLite 的 Change 表 SHALL 以数据库 owner 作为 Project 身份来源，不逐行保存相同项目身份。唯一约束和 Change 查询索引 SHALL 使用库内的实际身份、筛选和排序字段。业务记录、命令与对外投影 SHALL 继续使用原 Project 身份。

#### Scenario: 相邻版本移除 Change 冗余项目列

- **WHEN** 已登记的相邻来源中每条 Change 都属于数据库 owner
- **THEN** 存储执行器 SHALL 在同一事务移除重复身份、重建索引、保留业务记录和引用，并更新数据库版本
- **AND** 失败时 SHALL 保留来源版本与记录；重启重试 SHALL 依据已提交的正式版本决定是否转换

### Requirement: WorkRound 角色按 Session 身份索引

Project SQLite SHALL 通过 WorkRound 的 worker 和 reviewer 绑定索引提供所选 Session 的轮次归属查询。索引 SHALL 由既有 WorkRound 记录维护，不新增持久业务事实。

#### Scenario: 相邻版本增加 reviewer 绑定索引

- **WHEN** 项目库从已登记的 v44 升级到 v45
- **THEN** 执行器 SHALL 在同一事务新增 reviewer 索引并提交数据库版本，保留既有轮次记录和角色归属
- **AND** 失败时 SHALL 保留 v44 格式；重试 SHALL 依据已提交版本决定是否执行
