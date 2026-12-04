## MODIFIED Requirements

### Requirement: 第一方 Git 请求经公共入口执行并由业务方判定完成

Host SHALL 从应用交付的绝对路径启动 Git，统一执行第一方观察与变更。业务调用方只提交有限操作并保留准入及结果提交责任。Host 核验认证范围、仓库、工作区、目标及原操作依据，拒绝任意命令、参数与元数据写入。调用方通过此入口处理 Git 写入和锁。Core 决定生命周期及 Definition、Evidence、Ready 和 Human Accept。Host 执行独立于 Codex、用户 Agent 配置和 Git 外层 sandbox；Agent、项目代码的 Git、文件工具及子进程沿用原生权限。

#### Scenario: 多个业务模块请求 Git 操作

- **WHEN** Project、Workspace、Definition、执行、材料封存或 Accept 模块请求其已获准的 Git 操作
- **THEN** Host SHALL 经同一公共能力核验范围、执行操作并返回结果
- **AND** 各业务模块 SHALL 保留自己的准入与结果提交责任，不另设 Git 执行旁路

#### Scenario: 请求试图扩展到任意执行

- **WHEN** 调用请求任意命令、任意 Git 配置覆盖、未授权仓库或不适用的目标
- **THEN** Host SHALL 在产生 Git 变更前拒绝并说明实际边界
- **AND** SHALL NOT 将原参数转发给 shell 或借公共能力提升项目代码的执行权限

#### Scenario: 使用应用交付的 Git 接入项目

- **WHEN** 机器未提供可供 Host 调用的系统 Git，Human 确认接管一个已有仓库或需要初始化的有效目录
- **THEN** Host SHALL 使用随包 Git 完成识别或初始化、注册和打开，并在重开时使用同一项目身份

#### Scenario: 受管 Git 不可用后重试

- **WHEN** 受管 Git 缺失或无法执行
- **THEN** 依赖操作 SHALL 返回受管 Git 的原始原因，系统 Git 不参与执行
- **AND** 恢复有效交付后，重试 SHALL 从同一来源的实际登记及仓库状态继续

#### Scenario: 读取部分克隆中缺失的材料

- **WHEN** Host 读取本地缺少 blob 的已提交材料
- **THEN** 读取 SHALL 失败，远端传输调用数为零，本地对象库保持原样
- **AND** 显式补齐该对象后，再次读取 SHALL 返回对应提交的内容

#### Scenario: 外部 Git 在 Host 工作树提交

- **WHEN** Host 创建独立任务分支及 worktree，用户或 Agent 使用自己的 Git 在该目录暂存并提交
- **THEN** Host SHALL 识别该提交，按预期旧 OID 核验引用，完成授权的验收与清理；两个 Git 均能读到最终引用及 worktree 列表
- **AND** 目标引用已被外部更新时 SHALL 拒绝过期旧值并保留外部提交