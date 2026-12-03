## MODIFIED Requirements

### Requirement: 持久交互沿数据库版本链精确转换

交互和去 AwaitRun SHALL 使用既有数据库唯一相邻版本链、事务及 Host 串行升级，不新增每 interaction 格式版本。保留的交互 SHALL 使用已登记的精确来源定义，未知归属 SHALL 保持未知。历史内存 modal 已丢失 SHALL 不宣称恢复。旧 Session HumanBlocker 按「开发期 Project 移除旧 Session HumanBlocker」退役。

#### Scenario: 真实旧 payload 拆条和未知来源

- **WHEN** 已登记的开发期来源含退役的 Session blocker 或旧 Action blocker 输入
- **THEN** 转换 SHALL 丢弃旧输入，保留其他业务事实，SHALL NOT 为旧输入拆条、重建决定或推断来源

#### Scenario: 转换失败原子回滚后重试

- **WHEN** 相邻迁移在 payload 或版本提交期间失败或中断
- **THEN** 数据和版本 SHALL 原子提交或全部回滚；重启 SHALL 从最近已提交版本重试，已提交步骤 SHALL 不重复执行且业务可回读

#### Scenario: 移除旧许可不自动恢复

- **WHEN** 旧 AwaitRun 或暂停队列数据库完成迁移并二次启动
- **THEN** 系统 SHALL 不自动运行、不恢复旧队列、不复活旧请求；历史已丢失 modal SHALL 不伪造，正常路径 SHALL 无旧许可读取和 fallback

#### Scenario: 已登记共享导入复用精确历史转换

- **WHEN** 已登记共享 Project 导入读取其真实旧 Action payload 和 Session19 来源
- **THEN** 导入 SHALL 与相邻升级复用精确 Action 适配器，丢弃旧 blocker 输入，其余事实继续参与资料保全检查。

#### Scenario: 导入当前状态转换而原始历史保留

- **WHEN** 已登记导入来源的当前 Change 为 AwaitRun 且保留旧 command receipt 或历史事件
- **THEN** 发布后的当前 Change SHALL 为 Idle 且不自动运行；原始历史中的 AwaitRun、整体 Human decision 和 blocker 审计 SHALL 原样保留，重启回读 SHALL 不重复生成交互

#### Scenario: 隔离 staging 失败不发布部分导入

- **WHEN** 已登记共享导入在隔离 staging 的 Authority、Session 或 Work 写入或最终发布前失败
- **THEN** 目标 SHALL 不发布部分 Project，原始来源 SHALL 保留；成功后 SHALL 可从目标回读 Action、交互和当前 Change，重试 SHALL 复用既有发布边界；多个 staging Store 写入 SHALL 不冒称单个 SQL 事务

## ADDED Requirements

### Requirement: 开发期 Project 移除旧 Session HumanBlocker

开发期 Project 相邻版本清理 SHALL 原子移除已退役的 Session HumanBlocker 及由旧接管逻辑产生的 WorkRound 副本和历史占位。早期受支持来源 SHALL 丢弃该类记录，SHALL NOT 重建 Session blocker、将它接管到 WorkRound 或产生阻塞决议历史。新建数据直接使用当前布局。其他 Session 交互、真实 WorkRound 事项和决定 SHALL 保持原值；源备份按存储升级原有边界保留。

#### Scenario: 清理旧事项并保留正常业务
- **WHEN** 开发期 Project 包含旧 Session blocker、旧接管副本及真实 WorkRound blocker
- **THEN** 升级 SHALL 在同一事务移除旧事项及副本，保留其他交互和真实 WorkRound 内容与决定
- **AND** 失败 SHALL 保持原布局和所有记录，重试 SHALL 从最近已提交版本继续
