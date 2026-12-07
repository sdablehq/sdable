## REMOVED Requirements

### Requirement: 准备期维护只服务当前正式格式
**Reason**: 以长期来源与升级规则替代首发规则。
**Migration**: 采用下列新增 Requirement。

## ADDED Requirements

### Requirement: 准备期识别登记来源并升级

Host SHALL 在打开业务 owner 前按精确来源提供必要的只读恢复投影，使维护能交由原资源 owner 取得排他。扫描不得执行 Git 写入或结算业务。来源未验证、回执不可读或依赖未收束时，保留具体原因与原件并拒绝受影响的写入。已登记的前序格式 SHALL 允许按来源读取恢复所需事实；持有 Project 排他写租约的准备入口 SHALL 在一致备份后逐步升级，并在业务激活前回读。

#### Scenario: 登记的前序项目升级后重开

- **WHEN** 已登记的前序 Project 进入恢复观察及正常打开，包括建库时尚无专项表的已发布布局
- **THEN** 观察只读，正常准备 SHALL 自动执行所需的相邻步骤，在排他写租约与备份下原子提交布局和版本，回读原有数据后才交付当前库；重试沿用已提交结果

#### Scenario: 当前正式格式项目在业务激活前完成维护

- **WHEN** 当前正式格式 Project 需要维护，当前格式的业务 owner 尚未建立
- **THEN** Host SHALL 提供只读维护投影并取得原资源 owner 排他
- **AND** 普通业务 SHALL 继续等待项目激活成功

#### Scenario: 恢复事实不完整时保持维护阻塞

- **WHEN** 可能冲突的维护写入尚未取得原资源 owner 的可验证发现结果
- **THEN** Host SHALL 保留原受阻原因，禁止启动该写入

#### Scenario: 未登记来源保持拒绝

- **WHEN** 准备遇到未知、更高版本、损坏或未登记的来源
- **THEN** Host SHALL 拒绝并保留原件与诊断
- **AND** SHALL NOT 猜作旧版本、补默认值或构造当前业务 owner 来尝试读取
