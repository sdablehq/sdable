# 05 Rust ACP 客户端试编与回放

**保留现有客户端。** 在写入 `session/cancel` 时注入刷新失败，现有调用方直接收到 `BrokenPipe`。候选 SDK 在类型化和原始消息两条路径均先返回 `Ok(())`，随后由连接报告 `-32603`。这会改变[逐行写入失败回到调用者](../isolate-rust-agent-rpc/specs/agent-collaboration/provider-protocol/spec.md)的约定。另有两类类型化解码差异会影响认证与原会话恢复。06、07 可继续使用现有传输。

## 实验边界

2026-12-30，基线 `af94132843bec9e3876593a04145065b78216a7a`，macOS 27.0.1 arm64，Rust 和 Cargo 1.97.1，Node 24.15.0。按[协议与适配验收表](../../../docs/plans/agent-contexts/protocol.md)在 `.test-results/agent-six/sdk/` 建立独立 Cargo 工作区、锁文件和 target。[完整清单、请求样本、两个调用方和复现命令](sdk-replay.md)可在新目录还原。主工程不引入候选依赖。

| 依赖 | 版本、特性与用途 |
| --- | --- |
| [agent-client-protocol](https://docs.rs/agent-client-protocol/5.10.0/agent_client_protocol/) | 固定 5.10.0，Apache-2.0，Rust 最低 1.88.0。使用稳定 `Client.v1()`、`Lines` 和 `ByteStreams`。无默认和可选特性，不启用进程托管、stdio 或草案 v2 |
| agent-client-protocol-derive、agent-client-protocol-schema | 解析到 5.10.0 和 1.26.1，均为 Apache-2.0 |
| [agent-transport](../../../crates/agent-transport/src/lib.rs) | 路径依赖 0.1.0。当前调用方使用原始逐行读写、消息分类、Routes、握手、能力解析与取消函数 |
| 试验辅助依赖 | futures 0.3.34、serde_json 1.0.157、tokio 1.55.1。tokio 使用 macros、rt、time、sync |

候选 crate 校验和为 `66ced73f124af0757e04b871b75ab9496d1f14a7e49e6c56cab77eeb5283daa2`，本次独立 Cargo.lock 的 SHA-256 为 `379013b8372a0213c36c712070aa1685428a2c364011555aa3f39076f1c2410b`。从文档在新目录离线复测，直接依赖相同，部分传递依赖解析到不同版本，锁文件 SHA-256 为 `d6128d72dceee2c5061f42bbd9dd6928d2026d61dd58d8213760bdc19a6e62b3`。回放与通知结果一致。

这组记录来自[传输测试](../../../crates/agent-transport/tests/transport.rs)、[受管 Bridge 的更新格式](../../../apps/desktop/sidecars/acp/sdable-acp-bridge.ts)与[实际通知窗口](../../../apps/desktop/sidecars/acp/notifications.ts)在合成输入下产生的请求。两端重放同组数据，各自保留客户端分配的编号。测试不启动 Desktop、真实厂商进程或工具，不验证模型是否读到了通知。当前端使用真实传输 crate 与独立测试循环，候选端使用 SDK 的连接驱动。通知查询的业务结果由试验提供，Host 令牌核验、来源准入和工作线程归[通知测试](../../../apps/desktop/host/src/agent_runtime/notifications/tests.rs)另验。

## 对照结果

| 操作与预期 | 当前客户端 | SDK 5.10.0 | 判断 |
| --- | --- | --- | --- |
| v1 握手，打开 `s`，流式正常结束，再取消第二轮 | `first → end_turn`。第二轮依次发出 `$/cancel_request`、`session/cancel`，原请求以 `cancelled` 结束 | 同序，同会话，同原因。取消携带 SDK 分配的字符串编号 | 通过 |
| 版本 2 或缺少版本时禁止发送业务消息 | 两次均拒绝，业务消息 0 | 分别为 Invalid request、Invalid params，业务消息 0 | 通过 |
| 等待 Prompt 时接收同号反向查询，随后接收字符串编号查询 | 向两个原编号答复，Prompt 仍等待 | `UntypedMessage` 处理两次查询，原编号和参数均保留 | 通过 |
| 取消后迟到的 Prompt 回复与 `session/load` 交错，历史先于响应 | 未覆盖加载请求，接收 history 后加载完成，随后恢复 `s` | 顺序及身份一致。恢复时省略空的 `mcpServers` 数组 | 此样本通过 |
| 两连接各挂起两次请求，使用相同反向编号，旧端先断开 | 同号本地请求分属各连接，各端断开只结束自己的两个等待者 | 本地编号是不同 UUID。将新编号响应送旧端后关闭旧端，新端仍可处理同号反向请求。两端各有两个明确的断连错误 | 已测路径通过。SDK 未强制复用本地 UUID |
| 让 Bridge 取消一次查询、超时一次，再发起第三次，按旧到新顺序回放回复 | 三个字符串编号和参数原样保留 | 三份响应逐条等于当前端。共用的 Bridge 忽略前两份，第三份收到 `ok` | 通过 |
| 登录声明 `{"methodId":"shell","type":"terminal"}` | 识别出需终端登录 | 类型化握手的 `authMethods` 为空 | 与现有兼容行为不符 |
| 在标准文本块间插入 `sdable_item_status` | 保留消息 ID 和完成元数据 | `SessionNotification` 解码报告 unknown variant。改用原始通知处理器可完整交付 | 类型化接口有差异，原始路径可保留 |
| 请求恢复 `s`，对端在 load、resume 各返回 `{"sessionId":"other"}` | 两次均可识别错误身份 | 两个类型化结果都变为 `{}`。切至原始请求后均能核对身份 | 类型化结果缺少拒绝错误恢复的证据 |
| 写端接受全部字节，但刷新时返回 BrokenPipe | 原调用立即获得 I/O 错误 | 类型化与原始通知均报告入队成功，随后在连接级别收到 Internal error | **阻断切换** |

当前端另运行 [rpc](../../../crates/agent-transport/tests/rpc.rs) 2 项与 [transport](../../../crates/agent-transport/tests/transport.rs) 5 项，全部通过。其中同号本地请求的迟到响应和旧连接退出由 `late_reply_and_disconnect_cannot_complete_a_reused_id_on_another_connection` 单独验证。SDK 的同号覆盖限于两条连接复用反向编号、同一连接两个方向复用编号，以及向旧连接注入另一条连接的响应。

## 影响与复查条件

[恢复身份检查](../../../apps/desktop/host/src/agent_runtime/acp_transport.rs#L464)和[历史读取](../../../apps/desktop/host/src/agent_runtime/acp_history.rs#L268)需要知道对端是否明确返回了另一个会话。[登录判断](../../../apps/desktop/host/src/agent_runtime/acp_transport.rs#L68)须区分终端登录和未声明方式。此处核对的是 Sdable 已支持的兼容行为，不能由这些样本推断对端遵循全部标准字段。原始消息接口能保留部分字段，仍需维护相应方法的兼容解析。

SDK 的入队结果不能作为[原调用的写入回执](../../../apps/desktop/host/src/agent_runtime/acp_transport.rs#L100)。即使改用原始消息，此次实验仍无法由发起调用直接得知刷新失败。若另行关联每帧和实际写端的完成结果，就需要在标准发送路径之外继续维护待写操作与失败归属。本次不增加这条并行路径。

05 删除项为零。保留 `agent-transport` 的 ACP 编解码、请求路由与断连处理，以及 Host 的现有读写、反向请求、历史、配置与关闭关联。后续若 SDK 或单一传输适配能把实际写入结论与原始错误交给对应调用方，且能保留现有身份、登录声明和私有事件，再以同一批样本复测。只有能同时撤下旧标准 ACP 编解码和请求跟踪才切换。Cursor 仍需通用传输，不据此删除整个 crate。
