## ADDED Requirements

### Requirement: 首版生产 App 停用 Preview

首版生产 App SHALL 由 Host 依据构建配置判定 Web 和 Tauri Preview 不可用。界面和 Agent SHALL 消费这一判定。停用 SHALL 保留已保存的配置、历史 Capture 与 Evidence。

#### Scenario: 首版不提供新的 Preview 操作

- **WHEN** Human 或 Agent 使用停用 Preview 的生产 App
- **THEN** Change 工作区、首次引导和设置 SHALL 不提供创建、配置或启动 Preview 的入口，Agent 工具目录 SHALL 不提供 Preview 工具
- **AND** Host SHALL 拒绝直接发起 Preview 启动、控制、新 Capture 或 Bundle 安装的请求，即使本地已安装 Bundle
- **AND** 已保存的证据 SHALL 继续可读

#### Scenario: 既有 Preview 配置不阻塞执行

- **WHEN** Human 在停用 Preview 的生产 App 启动或恢复含 Preview 配置的 Change
- **THEN** 系统 SHALL 沿用无 Preview 执行路径，无需资格检查、Bundle、Preview 服务或新截图即可提交其他可核查观察并继续到 Ready 与 Human Accept
- **AND** 原配置 SHALL 保留，不因本轮执行改写项目默认值或 Change 选择

#### Scenario: 测试构建保留 Preview

- **WHEN** 使用启用 Preview 的测试 App
- **THEN** Human 与 Agent SHALL 保留既有 Preview 可用性、启停、控制和 Capture 行为
