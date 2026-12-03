# 责任边界与统一问题清单

| 归组 | 现象与触发条件 | 证据及原因 | 责任与处理 |
| --- | --- | --- | --- |
| CUA 接入 | 每次 native control 连接自行启动 MCP proxy 并处理 JSON-RPC | `cua-transport.ts` 自行处理 initialize、pending map、stdout framing 与 close | Bundle 直接调用官方原生 SDK；删除旧 transport 和 executable 参数；Host 保留 daemon 所有权 |
| 分发依赖 | 现有 Tauri staging 仅转译本地 TS，无原生 SDK 依赖 | `stageNodeSource` 使用 transform；SDK native loader 依赖 package 布局与平台库 | 固定 0.28.2 SDK 与 driver，复制当前平台运行闭包并沿既有分发路径签名/收集许可 |
| 验证边界 | 现有 fake MCP 协议不能证明原生 SDK 调用与生命周期 | `native-channel-lifecycle`、`fake-cua-mcp` fixture 为旧传输服务 | 迁移受影响调用方及 fixture，使用真正 SDK 的边界验证并分别记录 native/Agent 限制 |

## 最小模型

官方 `CuaDriver.connect(explicitSocket)` 连接签名 Host 直接拥有的 daemon；不会从 Bundle 创建同进程 runtime、PrivateWorker 或 EmbeddedHost，从而保留 TCC 责任链和 Host bounded manifest。共享 `CuaCall` 仍是当前 Bundle 的内部接口。其 `.raw` 使用 SDK 为开放协议适配提供的 `callTool`，从官方 `ToolResult.rawJson` 保留上游 content、structuredContent、isError 和扩展字段，不重建自有动作表。SDable 对确定目标、主窗口与最内层对话框的选择，是现有 Current 的业务规则，不是底层输入协议。

官方文档与实际 0.28.2 发布包均提供此原生接口。优先同版本接入，不顺带升级 driver 或工具 catalog。`CuaDriver.create` 不满足当前 Host 私有 endpoint 与 bounded runtime 责任边界，`EmbeddedCuaDriverHost` 放到 Node worker 则会改变启动进程与 TCC 归属，因此不采用。

协议/序列化、原生执行和驱动会话归 CUA SDK；Host 生命周期和无重放策略归既有 NativeSessions。超时、取消、上游拒绝和传输失败分别保留真实错误，不用字符串重建第二错误身份。连接结束释放本次 SDK 资源，不关闭他人 daemon，不重放结果未知输入。官方 SDK 0.28.2 没有 idle-close 事件，因此 adapter 仅在空闲时低频调用同一 SDK 实例的 metadata 做活性检查；检查不截图、不输入、不替换观察、不并发执行动作。检测失败结束连接，不另建 socket 协议、不重新连接；错误由既有 Worker/Host 清理通路消费。

## 有限施工批次

1. 本 delta 与责任清单先建立；原生 adapter、依赖分发、测试 fixture 各有唯一 owner。
2. 实现 SDK adapter 与依赖闭包；主协调者适配生产调用方。
3. 适配 SDK 边界及打包测试，验证成功、失败和新连接恢复；统一运行 OpenSpec、coverage、类型检查与受影响测试。
4. 明确区分源码/fixture/官方 SDK 原生库加载、真实 macOS 窗口及真实 Agent 验收。未执行的验收保留具体原因，不以通过断言替代。

## 官方来源

- [0.28.2 SDK source](https://github.com/trycua/cua/blob/cua-driver-rs-v0.28.2/libs/cua-driver/typescript/src/index.ts)
- [0.28.2 npm SDK](https://www.npmjs.com/package/@trycua/cua-driver/v/0.28.2)
- [Embedding responsibility](https://github.com/trycua/cua/blob/cua-driver-rs-v0.28.2/libs/cua-driver/rust/Skills/cua-driver/EMBEDDING.md)
