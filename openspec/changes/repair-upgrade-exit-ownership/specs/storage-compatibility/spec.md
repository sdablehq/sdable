## ADDED Requirements

### Requirement: 准备前发现保留旧 Project 的 Git 排他事实

Host SHALL 在已登记 Project 尚未激活当前格式时，使用 v30 的精确来源验证与恢复投影发现其原有 Git 排他事实；更早已登记来源遵循其现有转换契约，不由此声明支持准备前发现。发现 MUST NOT 授予普通业务读取旧格式的能力，也不改变原维护请求的恢复顺序。未知、无法验证或无法确定排他事实的来源 MUST 继续拒绝可能冲突的写入。

#### Scenario: 支持的旧 Project 需要 Git 清理才能升级

- **GIVEN** 已登记 Project 的v30 数据与未完成的升级请求需要由 Git owner 清理旧资源
- **WHEN** Host 在准备前发现原有 Workspace 恢复事实
- **THEN** Host 按该来源的原业务状态和全部相关收据恢复未决排他，并允许不冲突的必要清理继续原升级请求
- **AND** 普通 Project 业务读取仍须等待当前格式发布

#### Scenario: 历史来源或恢复事实无法确定

- **GIVEN** 某 Project 的来源不受支持、验证失败或恢复依据不完整
- **WHEN** Host 发现其 Git 恢复事实
- **THEN** Host 保留失败与写入限制，不猜测无未决工作、移除收据或覆盖原数据

### Requirement: Session 重启恢复使用完整的 Definition 工作集

Project 启动时，Session 重启恢复 SHALL 在执行既有持久化校验前读取同一 Session 工作集的 Definition plan、关联及预留事实；真实并发变化仍 SHALL 按原校验拒绝，不得以空投影覆盖或绕过校验。

#### Scenario: 带 Definition plan 的 Session 需要重启收束

- **GIVEN** 当前 Project 包含已持久化 Definition plan 和预留，且 Session 有需要重启收束的状态
- **WHEN** Host 启动 Project 并恢复 Session
- **THEN** 恢复 SHALL 读取并保留原 plan 与预留，完成必要收束；再次启动不重复改变已收束结果
- **AND** 工作集被并发修改时原提交校验继续拒绝
