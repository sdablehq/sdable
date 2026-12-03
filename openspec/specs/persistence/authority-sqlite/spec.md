# persistence/authority-sqlite Specification

## Purpose

在所属 Project 数据库内原子提交 Authority 关系和命令回执，按范围读取。业务恢复消费者以原请求和已存回执为依据。

## Requirements

### Requirement: 读取已提交的限定范围

Project owner SHALL 通过 SQLite 读取事务按范围提供列表摘要、单项详情或文档。Change、Attempt、Requirement、Review、Effect、Accept 事实保存在数据库，运行期视图可重建。

#### Scenario: 列表只读取有界摘要

- **WHEN** Human 查看一个 Project 的 Change 列表
- **THEN** 系统 SHALL 分页读取摘要，SHALL NOT 读取所有 Definition 或命令结果

#### Scenario: 独立读取文档

- **WHEN** Human 或 Agent 请求一个 Change 的 Definition
- **THEN** 系统 SHALL 只读取所请求的材料，原样返回已保存的内容与对应指纹

### Requirement: 按命令原子提交领域事实和回执

Project SQLite SHALL 在一个事务内完成所属命令的归属、指纹及 expected revision 检查、关联数据和幂等回执写入。业务 owner 提供资格与写入内容，Git、进程和 Agent 效果由事务外的原 owner 负责。数据库恢复 SHALL 使用 SQLite 事务或已登记的一致性集合发布协议；不得通过覆盖主文件回滚数据库。

#### Scenario: 重复请求与并发创建

- **WHEN** 两个连接以同一创建依据或同一命令提交，或使用过期 revision 或冲突参数
- **THEN** 唯一约束与事务 SHALL 使原创建依据、Change 和回执一起生效，同一命令可回读原响应；拒绝的写入保留原记录。

#### Scenario: 提交前失败

- **WHEN** 修改多个关联记录时写入或最终提交失败
- **THEN** 数据库 SHALL 同时保留此前的关联、事实和回执。以原请求重试时按已提交数据重新核对。

### Requirement: 提交结果以持久回执和提交后的视图发布

数据库 owner SHALL 以事务提交和持久回执判定成功，并仅在提交成功后发布或使读视图失效。新读取从已提交数据库取得一致 revision。读取缓存、通知与外部效果均不得充当写入依据。

#### Scenario: 提交后读取或通知失败

- **WHEN** 事务已提交而读取快照发布、通知或调用响应失败
- **THEN** 调用方 SHALL 能凭原回执取得结果，后续读取从正式数据恢复。已完成的外部效果不得重放。

#### Scenario: 未提交与结果未知

- **WHEN** 写入失败或连接丢失而结果待定
- **THEN** owner SHALL 不发布推测的 revision；已知失败的读取保持原事实，未知结果须重开正式库沿原回执确认。重启仅从持久状态重建，禁止以第二 WAL、binlog 或异步补写承诺成功。
