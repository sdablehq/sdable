## MODIFIED Requirements

### Requirement: 按命令原子提交领域事实和回执

Project SQLite SHALL 在一个事务内完成所属命令的归属、指纹及 expected revision 检查、关联数据和幂等回执写入。业务 owner 提供资格与写入内容，Git、进程和 Agent 效果由事务外的原 owner 负责。数据库恢复 SHALL 使用 SQLite 事务或已登记的一致性集合发布协议；不得通过覆盖主文件回滚数据库。

#### Scenario: 重复请求与并发创建
- **WHEN** 创建请求并发提交或同一命令被重放
- **THEN** 每条首次受理的命令原子提交对应的 Change 与回执；重放读取原响应。参数冲突或 revision 过期时保留已提交记录。

#### Scenario: 提交前失败

- **WHEN** 修改多个关联记录时写入或最终提交失败
- **THEN** 数据库 SHALL 同时保留此前的关联、事实和回执。以原请求重试时按已提交数据重新核对。
