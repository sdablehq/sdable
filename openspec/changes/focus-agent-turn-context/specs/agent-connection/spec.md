## ADDED Requirements

### Requirement: Provider 复用 MCP 监听并隔离 Session 授权

同一已初始化 Provider 配置下的 MCP 会话 SHALL 共用 Host 监听入口。每个 Session SHALL 保留单独的凭据、连接和请求归属；每次工具请求 SHALL 由已绑定 Session 的当前 Turn 工具面执行。

#### Scenario: 两个 Session 复用监听端口

- **WHEN** 同一 Provider 的两个 Session 建立治理工具通道
- **THEN** Host SHALL 分配各自的凭据，并通过共享端口连接至各自的 Session 工具面
- **AND** 连接一旦绑定，其他 Session 凭据 SHALL 不得切换其路由

#### Scenario: 一个 Session 结束而同 Provider 仍有其他 Session

- **WHEN** 一个 Session 结束、回收或重建其工具通道
- **THEN** Host SHALL 停止该 Session 接纳并收束其连接与请求，同时保留同 Provider 其他 Session 的正常调用
