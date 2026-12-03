## ADDED Requirements

### Requirement: Capture 登记通过相邻 Runtime 转换迁出
Runtime owner SHALL 注册唯一 v11→v12 转换，迁出旧 Binding Capture 并移除旧字段。Project layout 8→9 SHALL 在同一所属事务提交 payload、逻辑版本及物理版本并回读；来源使用稳定旧模型，不依赖当前类型补默认值。

#### Scenario: 转换真实 v11 结构
- **WHEN** 支持来源含当前和历史 Binding Capture
- **THEN** SHALL 保留原 ID、路径、摘要、时间与 verificationBasis，增加可证明归属，捕获时运行和 Bundle 来源保持未知，其他业务事实不变

#### Scenario: 未知或冲突来源
- **WHEN** 版本、结构或 Capture 归属冲突，无法唯一转换
- **THEN** SHALL 在提交前拒绝并保留原件及原版本，不猜测覆盖

#### Scenario: 单步提交失败
- **WHEN** 转换或 SQLite 提交失败
- **THEN** 数据与版本 SHALL 同时回滚或同时提交，不暴露部分迁出；不确定结果遵循既有 reopen 边界

#### Scenario: 重开和二次打开
- **WHEN** 已提交转换后重开并二次打开
- **THEN** SHALL 读取同一登记，不重复转换或改写历史，不以旧转换源码身份决定正常打开

#### Scenario: 新建数据使用当前格式
- **WHEN** 新建 Project 或 Capture
- **THEN** SHALL 直接写当前格式，不伪造迁移，不保留 Binding 嵌入登记的兼容写入
