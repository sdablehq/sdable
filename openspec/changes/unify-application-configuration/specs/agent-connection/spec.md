## ADDED Requirements

### Requirement: 连接组件交付使用注入的目录包与同一包源

Managed Connector SHALL 从只读应用配置取得共享目录包、发现标签、npm Registry 和检查间隔。production SHALL 固定使用官方 npm Registry 的 `@sdable/connector-catalog@stable`；test SHALL 固定使用同一官方 npm Registry 的 `@sdable/connector-catalog@test`。目录通道由构建环境确定，普通用户不能切换来源或通道。默认检查间隔 SHALL 在配置层唯一声明为 21600 秒，消费者不得另设默认值。

目录获取、Connector 元数据/完整性查询、精确安装及依赖获取 SHALL 使用同一注入 Registry；实际归档和依赖下载地址 SHALL 使用该官方 Registry，不修改用户全局 npm 配置。已选通道失败 SHALL 明确失败，不转向其他标签、历史 URL、packaged、本机 Registry 或另一 Registry。

配置层 SHALL 只生产输入，不拥有候选、来源记忆、兼容、安装或恢复事实。新流程 SHALL 删除旧来源选择/记忆读写；旧来源快照及既有安装支持记录只保留历史原字节和原义，不自动迁移成新配置。Connector owner 继续承担数据目录验证、按条目复核、占用保护、原子提交及实际协议验证，行为由其关联 delta 统一定义。

#### Scenario: 两个构建通道使用各自的官方标签
- **WHEN** test 或 production Host 为 Codex 或 Claude Code 检查连接组件
- **THEN** production SHALL 使用官方 Registry 的 `@sdable/connector-catalog@stable`，test SHALL 使用同一官方 Registry 的 `@sdable/connector-catalog@test`
- **AND** 通道由构建环境固定，不接受用户来源覆盖，也不读取旧来源记忆或 packaged 作为选择
- **AND** 所选通道失败 SHALL 保留原安装并返回具体错误，不尝试其他标签或来源

#### Scenario: 测试目录与历史记录隔离
- **WHEN** test App 已有历史 HTTPS 来源或已安装支持记录，并执行目录检查或安装
- **THEN** Host SHALL 只从构建选定的官方 test 通道取得目录及实际制品，不能采用旧来源、本机覆盖或另一通道的候选
- **AND** 旧记录 SHALL 原字节保留且不获得新目录含义；切换构建环境不重写历史事实

#### Scenario: 检查安装与依赖使用同一 Registry
- **WHEN** Host 读取目录、确认精确候选并执行 Human 确认的安装
- **THEN** 目录/Connector 元数据、归档完整性、精确包及依赖获取 SHALL 共用注入 Registry；npm 操作继续使用所选 Node 自带 npm
- **AND** Registry、实际来源或所选候选身份不一致 SHALL 拒绝并要求重新检查，不借用用户全局 Registry；元数据与归档不得通过重定向离开同一 Registry，拒绝前不获取非 Registry 依赖
- **AND** 安装校验 SHALL 使用所选 npm 实际消费的同一元数据及实际解析闭包，未选历史版本与未安装的 optional peer 不构成额外必需材料

#### Scenario: 所选官方通道不可用后显式重试
- **WHEN** test 或 production 检查或安装所需目录包、Connector 或依赖在所选官方通道缺失、不兼容或不可信
- **THEN** 操作 SHALL 报告目录包、所选标签及具体原因并明确失败，不转向另一标签、远端替代物或本机 Registry，保留最近完整安装与原有 Turn
- **AND** 源材料修复后 Human SHALL 可显式重试同一通道；安装成功不代替配置测试、连接、工具交互与 Turn 验证
