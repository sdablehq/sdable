# ACP 恢复时的 MCP 工具发现修复

日期：2026-09-30。范围：Host 的工具发现与执行准入；本 Change 仍为 Proposed。此次工程验证不代替 Human Accept、正式安装包验收或其他 Provider 的兼容性证明。

## 问题归集与责任边界

隔离原生验收的第八次运行中，第一次真实 Codex Turn 成功调用 `sdable_create_change`；App 重启后，第二次 Turn 保留原 Core Session、Provider Session 和工作区绑定，但 Agent 工具目录已不包含该工具。第二次 Turn 完成不代表第二个 Draft 已建立，原断言因此失败。

| 关联表现 | 触发条件与证据 | 所属责任与统一修法 |
| --- | --- | --- |
| 恢复期间发现空目录 | ACP `restore_for_turn` 开启 history guard；bridge 在处理目录查询前按同一 guard 隐藏全部工具；原单测要求空目录 | `acp_mcp_bridge` 将只读发现与执行准入分开；保留真实执行请求的拒绝 |
| 恢复结束后目录仍为空 | stdio MCP 服务在初始化时读取并缓存目录；history guard 结束不改变注册名称或 revision | `sdable-mcp-host` 在每次标准 `tools/list` 请求时读取 Host 当前目录，删除初始化目录副本 |
| 同名工具更新后查询仍可能读到旧契约 | registry 只在名称变化时通知；旧 MCP 缓存依赖该通知更新 | 同一目录读取修法覆盖该路径；现有 `tools/list_changed` 继续负责提示 Agent 重新查询 |

最小责任模块为 Session 工具 registry 的消费者 bridge 与 stdio MCP 服务。工具 handler、Turn admission、Permission、Provider 身份和持久化协议均复用既有实现。恢复期间可见的目录不授予执行权限，也不从其他 Session 补齐工具。缺少注册时仍返回空目录，未知和已移除的工具仍失败关闭。

## 成熟协议依据

- [ACP 会话协议](https://agentclientprotocol.com/protocol/v1/session-setup)：new、load、resume 接收 MCP 服务配置；恢复会话重新连接服务，历史回放与继续执行具有不同语义。
- [Zed ACP Host 固定源码](https://github.com/zed-industries/zed/blob/f2cdf3d5bd87c4240a634eafa05c51fcf9827ede/crates/agent_servers/src/acp.rs#L1550)：三种入口都从项目读取当前 MCP 服务配置。
- [Codex ACP 1.12.0 固定源码](https://github.com/agentclientprotocol/codex-acp/blob/a7afd2ae077d625710194d9701b83595494449de/src/CodexAcpClient.ts#L519)：恢复时使用请求的 `mcpServers` 重新构造 Codex 配置。
- [MCP 工具协议](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)：`tools/list` 负责发现，`tools/call` 负责执行，`notifications/tools/list_changed` 提示目录变化。

SDable 已在 ACP 恢复请求中传入当前 MCP 配置。修复删除发现路径上的错误限制与副本，不新增专用恢复协议、补注入状态或替代 Provider Session。

## 验证记录

- 修复前：邻近单测 `replay_discovers_live_tools_but_rejects_execution` 与真实 TCP bridge/stdio MCP 回归 均在恢复时目录缺失断言失败。另一个无注册工具场景通过。
- 修复后：`cargo test --locked -p sdable-desktop --lib --no-default-features agent_runtime:: -- --test-threads=2` 实际执行 161 项通过、0 失败、29 忽略，运行 20.85 秒。忽略项不计作真实 Provider 验证。
- 新的 stdio 回归使用生产 registry、bridge 与构建后的 MCP 服务，覆盖首次发现、重连期间发现、恢复期间拒绝调用、恢复后同一连接成功调用、同名契约更新和移除后拒绝。原有目录变化通知、Permission 拒绝、恢复失败和 Session 身份回归同时通过。
- `mcp-bridge-client`、`mcp-tool-annotations`、`mcp-tool-schema` 三组 Node 契约实际 12 项通过。
- OpenSpec strict 校验通过；164 个 Proposed Scenario 均有精确 coverage 行且只引用已有 Test Definition。代码规模、quality source boundary 与 `git diff --check` 通过。
- 额外的独立 runtime 严格类型探测未通过：同参数在隔离 HEAD 副本和当前源码均产生相同 16 条诊断，包括未配置的 Node 类型与未修改 `mcp-tool-result.ts` 的联合类型访问；本 fix 没有新增诊断。该命令不属于仓库既有 TypeScript project 检查，不能计为通过。实际 MCP 打包与契约执行通过。
- 隔离原生 App 第九次 fresh full 实际通过：`native_preview::runtime::tests::storage_compatibility_native_full -- --ignored --exact --nocapture`，1 passed、0 failed、0 ignored，364.36 秒。实际 Codex ACP 在原 Core Session、Provider Session 和工作区上 `loaded` 历史并回放首条输入；重启后的第二 Turn 通过 SDable ToolGateway 创建第二个不同 Draft。两轮及两个 Draft 均由实际业务读回断言，不以 Agent 自述或 Turn completed 推断。
- `.test-results/storage-closeout/artifacts/attempt-9/` 保全了 App、`result.json`、`agent-history-continuation.json`、`source-artifact-identity.json` 与原始测试日志。18 个相关源码指纹与构建输入一致；可执行文件 SHA-256 为 `785ae56cf37ae150f7ff2f67bcf0df0a1841556016fc47c9c878f078efffe8ce`。该 App 来自基线提交及本工作区当时明确记录的存储收口与本 fix 修改，不冒称基线提交的干净产物。
- 真实验收仅操作随机 App 身份和临时 Project，没有替换正式 App 或迁移用户生产数据。此证据覆盖所测 Codex ACP 版本，不能扩为所有 Provider、正式分发包或 Human Accept。
