## ADDED Requirements

### Requirement: Cancelled 方案的新建请求按命令去重

从 Cancelled 方案创建 Draft SHALL 在所属 Authority 事务内核对来源 Project、Change、revision 及清理围栏，并原子提交新 Change、创建事件与命令回执。此入口 SHALL 以命令身份建立创建依据，独立于普通创建的内容去重规则。请求输入 SHALL 绑定源 Change 和呈现的 revision。

#### Scenario: 创建回执重放原草稿

- **WHEN** 同一请求重复提交、响应丢失或进程重启后重试
- **THEN** 系统 SHALL 先查原命令回执并返回同一新草稿的原始创建结果，包括来源后来被移除或 Project 的 Git 材料已改变或不可读的情况
- **AND** 同一命令身份携带不同来源或 revision SHALL 被拒绝

#### Scenario: 创建事务失败可重试

- **WHEN** 新建事务在提交前失败
- **THEN** 系统 SHALL 不留下新草稿、历史事件或成功回执，重试 SHALL 可继续使用原命令身份

## MODIFIED Requirements

### Requirement: 新 Change 与 Workspace 共用唯一短身份

系统 SHALL 为新普通和后继 Change 分配十二位小写十六进制后缀，以 change: 为 Change 前缀、workspace- 为 Workspace 前缀；数据库 SHALL 保证 Change ID 唯一，保留确定性创建去重和命令幂等。已有 ID 和目录 SHALL 保持不变。

#### Scenario: 短身份冲突
- **WHEN** 待分配短 ID 已被另一 Change 使用
- **THEN** 系统 SHALL 有界重试分配其他 ID，SHALL NOT 返回或覆盖另一 Change

#### Scenario: 并发创建同一请求
- **WHEN** 不同连接同时创建相同内容，或重试同一命令
- **THEN** 数据库 SHALL 原子提交唯一的创建去重依据、Change 与命令回执；普通创建的相同内容 SHALL 返回同一现存 Change；从 Cancelled 方案创建 Draft SHALL 按该操作的命令身份去重；相同命令 SHALL 重放原响应
- **AND** 相同命令携带不同参数 SHALL 被拒绝

#### Scenario: 身份分配耗尽或创建提交失败
- **WHEN** 有界分配始终命中现存或已清理身份，或创建事务中途失败
- **THEN** 系统 SHALL 显式失败且不留下 Change、子记录或命令回执；重试 SHALL 可重新执行

#### Scenario: 后继创建保留终态前驱
- **WHEN** Human 从同一 Cancelled 方案的呈现 revision 发起显式创建
- **THEN** 每个独立命令可以创建自己的新 Draft 和 Workspace，源方案及其历史保持原样。同一命令重放原响应，不能只按源 revision 合并不同请求。
- **AND** Done 只读。首次创建时，来源业务删除或 Remove 请求尚未结算则拒绝。已结算 Delete 仅剩可独立重试的资源时，允许从 Cancelled 显式创建。

#### Scenario: 既有长身份继续执行
- **WHEN** 已导入的长 ID Change 继续执行或恢复
- **THEN** 系统 SHALL 使用原 Workspace 身份与 Git 目录
