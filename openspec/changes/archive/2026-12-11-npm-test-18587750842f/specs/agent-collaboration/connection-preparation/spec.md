## MODIFIED Requirements

### Requirement: Agent 目录与安装产物由 manifest 驱动且可校验

系统 SHALL 从既有 Agent 目录获取可安装 Agent 的 manifest，并据此解析来源、版本与启动方式。系统 SHALL 保留可在离线状态下解析的本地目录快照，且 SHALL NOT 用宿主包名或版本代替目录来源。Host SHALL 只接受该内置 Agent 已支持的包身份。

安装提交 SHALL 使用既有制品记录保存身份和入口，正常连接与状态读取 SHALL 复用该记录，不重复身份或完整性探测。诊断失败 SHALL NOT 持久化为执行或维护门禁，外部材料变化 SHALL 由实际读取和运行暴露。原安装、升级、交付验证与原子发布保留。

Codex 与 Claude Code 的受管连接器 SHALL 使用构建环境指定的官方 npm 目录通道。

#### Scenario: 两个构建通道发现各自的候选
- **WHEN** 没有运行本地 Registry，test 与 production 分别检查受管连接器
- **THEN** Host SHALL 从 https://registry.npmjs.org/ 的 @sdable/connector-catalog 分别解析 test、stable，开发启动使用 test。首次引导、设置和重试共用所选通道；安装按目录锁定上游精确版本和完整性，包、归档及依赖使用同一官方 Registry。本机覆盖、历史快照及另一通道的候选不得替代本次检查。

#### Scenario: 所选通道不可用后恢复
- **WHEN** 标签缺失、目录格式不兼容或目录引用的包及依赖无法取得或校验
- **THEN** Host SHALL 报告目录包、所选标签及具体原因，保留已提交安装；源材料修复后，显式重试同一通道。

#### Scenario: 从目录安装 Agent

- **WHEN** Human 选择目录中的一个 Agent 进行安装
- **THEN** 系统 SHALL 按 manifest 解析来源与版本，并在安装后校验产物身份

#### Scenario: 安装使用所选 Node 运行时自带的 npm

- **WHEN** 系统安装或修复受管连接组件
- **THEN** 系统 SHALL 使用所选 Node 运行时内、与该运行时同目录的 npm，并 SHALL NOT 从登录 shell 另找一份 npm
- **AND** 该运行时没有随附 npm 时 SHALL 失败关闭并说明原因，SHALL NOT 静默改用其他 npm

#### Scenario: 安装产物损坏或版本不符

- **WHEN** 安装或升级的真实交付验证发现产物版本或摘要与 manifest 不一致
- **THEN** 系统 SHALL 拒绝发布并保留原安装；普通连接的实际错误 SHALL 由其所属操作报告，不记录诊断准入状态
- **AND** 正常连接 SHALL NOT 为寻找这种外部变化重新遍历或哈希安装材料

#### Scenario: 目录中的 Agent 已下架

- **WHEN** 目录快照不再包含已安装的 Agent
- **THEN** 系统 SHALL 保留下架安装记录并返回目录缺失状态。

#### Scenario: 目录之外的 Agent

- **WHEN** Human 显式提供目录之外的 Agent 启动方式
- **THEN** 系统 SHALL 支持该自定义接入，并同样要求协议协商成功
