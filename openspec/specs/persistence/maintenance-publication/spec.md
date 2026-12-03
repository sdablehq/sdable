# persistence/maintenance-publication Specification

## Purpose

在开放业务前维护受影响存储的完整集合，按原请求、备份及激活身份完成发布或显式恢复。应用和项目各自依照实际写入范围停写；首版只服务当前正式格式。

## Requirements

### Requirement: 当前正式格式的维护与恢复在备份副本上完成

Host SHALL 在业务反序列化与句柄开放前预检实际格式。当前正式格式的维护与恢复 SHALL 停止受影响写入、取得有效排他 lease，并在一致可恢复备份完成后执行。未知、损坏、更高版本或无法安全停写 SHALL 阻塞并保留原件。

#### Scenario: 停写期间排空已准入写入

- **WHEN** Project 已安装维护 fence，队列仍有写入或回调
- **THEN** Host SHALL 拒绝新入场并等候已准入写入排空后再关闭句柄
- **AND** 原 Turn 结清身份 SHALL 保留

#### Scenario: 备份或恢复失败保留原件

- **WHEN** 备份、目标校验或恢复发布失败
- **THEN** 系统 SHALL 拒绝发布并保留原数据、原回执与具体诊断
- **AND** SHALL NOT 用默认值覆盖已知损坏

#### Scenario: 恢复完成但响应丢失

- **WHEN** 恢复已持久但维护回执或调用响应未完成
- **THEN** 重试 SHALL 验证同一目标身份并结清原操作，不重做数据替换

### Requirement: 关联 Store 作为当前正式格式完整集合发布

具有跨 Store 不变量的维护 SHALL 以最小完整集合执行，Project 集合仍位于其独立管理根。数据与版本 SHALL 在各自事务或可恢复发布合约中一致成立；不得宣称多次文件 rename 为跨文件原子提交。

#### Scenario: 项目集合恢复保持原请求

- **WHEN** Human 显式选择恢复一个当前格式项目的完整备份
- **THEN** Host SHALL 按原激活身份、备份内容与恢复请求重建完整集合，保留原回执与诊断
- **AND** 不混合旧库与新配置，不自动恢复升级起点备份

#### Scenario: 发布完成但结清响应丢失

- **WHEN** 完整集合已持久但维护回执或调用响应未完成
- **THEN** 重试 SHALL 验证同一目标身份并结清原操作
- **AND** 第二次正常启动 SHALL 不重复发布，旧句柄与迟到写入 SHALL 被拒绝

#### Scenario: 失败不发布部分集合

- **WHEN** 集合发布在完成前失败
- **THEN** 目标 SHALL 不发布部分数据，原集合与备份 SHALL 保留

### Requirement: 准备期维护只服务当前正式格式

Host SHALL 在打开业务 owner 前按精确来源提供必要的只读恢复投影，使维护能交由原资源 owner 取得排他。扫描不得执行 Git 写入或结算业务。来源未验证、回执不可读或依赖未收束时，保留具体原因与原件并拒绝受影响的写入。非当前格式来源 SHALL 拒绝并保留原件。

#### Scenario: 当前正式格式项目在业务激活前完成维护

- **WHEN** 当前正式格式 Project 需要维护，当前格式的业务 owner 尚未建立
- **THEN** Host SHALL 提供只读维护投影并取得原资源 owner 排他
- **AND** 普通业务 SHALL 继续等待项目激活成功

#### Scenario: 恢复事实不完整时保持维护阻塞

- **WHEN** 可能冲突的维护写入尚未取得原资源 owner 的可验证发现结果
- **THEN** Host SHALL 保留原受阻原因，禁止启动该写入

#### Scenario: 非当前格式来源保持拒绝

- **WHEN** 准备遇到未知、更高版本、损坏或不是当前格式的来源
- **THEN** Host SHALL 拒绝并保留原件与诊断
- **AND** SHALL NOT 猜作旧版本、补默认值或构造当前业务 owner 来尝试读取
