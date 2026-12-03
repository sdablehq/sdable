## ADDED Requirements

### Requirement: Attempt 删除回执作为独立当前格式登记

Host SHALL 使用既有 ManagedJson 与 StorageUpgradePackage 将 `attempt-runtime-removal` 登记为独立运行时 JSON kind，当前数据版本为 v1。该格式 SHALL 只由 Host 创建和读取，版本与 payload SHALL 同属原子完整文件提交单元；Project startup preparation、storage manifest 与 inspect SHALL 从同一格式定义识别、验证并呈现未结删除事实。首次新建 SHALL 直接写 v1；无已声明历史来源时 SHALL NOT 虚构 v0 或数字迁移步骤。该独立对象 SHALL 不要求 RuntimeStore / Core layout 升版，不让 Node 或 Bundle 成为 receipt 格式生产者。校验 SHALL 只覆盖精确 Project / Attempt 归属、已停止范围和固化 source / retired 目标等本次恢复契约，不将历史审计或源码摘要扩张为正常数据准入。

#### Scenario: 新 receipt 原子创建并回读

- **WHEN** Host 为已停止的精确 Attempt 删除创建 receipt
- **THEN** 正式文件 SHALL 使用 `attempt-runtime-removal` v1 并能通过所属当前格式验证器回读，版本与 payload 不发生部分提交
- **AND** 新建或回读 SHALL NOT 执行 Provider、推断 Human 删除权限或伪造旧格式迁移

#### Scenario: Project 重启准备发现未结 receipt

- **WHEN** Project 重启且目录退役或删除尚未完成，生产 preparation 枚举到已提交 receipt
- **THEN** Host SHALL 在正常资源导入前通过同一迁移包入口验证其当前 v1，保留未结事实并让已授权业务 retry 可达
- **AND** 当前 v1 无 numeric steps SHALL 不运行虚构转换；preparation 和 inspect SHALL 不自动执行业务删除

#### Scenario: receipt 格式未知或归属不符

- **WHEN** receipt 的 kind、版本、Project / Attempt 归属或目标范围不受支持
- **THEN** Host SHALL 在目录修改前明确拒绝并保留原件与错误，不猜测、补默认值或覆盖 receipt
- **AND** 没有 receipt SHALL 不将缺 owner 的旧目录自动接纳为合法删除恢复来源

#### Scenario: 独立 receipt 不改变其他数据版本

- **WHEN** 新增 receipt 存储登记而 RuntimeStore 和 Core layout 的持久格式未改变
- **THEN** 这些既有 Store SHALL 保持原数据版本；manifest 与 inspect SHALL 单独登记 receipt 的版本和未结删除事实
- **AND** 后续若 receipt payload 语义变化 SHALL 遵循所属版本连续迁移与真实来源测试，不以 serde 默认值替代转换
