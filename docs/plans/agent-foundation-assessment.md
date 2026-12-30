# Agent 连接基础层逐项评估

[按六个工作上下文查问题](agent-contexts/README.md) · [逐域评估方法](agent-contexts/README.md#怎样逐域评估)

沿用[能力全集](agent-connection-boundary.md#基础层能力全集)的六个能力域和 18 个模块。编号只用于对照。每张表记录源码中可见的能力，表下同号条目说明 Sdable 可以复用什么、保留什么。驱动接口声明的可选操作要由实际连接确认支持。

对照 [Sdable 的五项变更](agent-runtime-roadmap.md)（本地 dev `af9413284`）及[上游固定提交](agent-connection-sources.md)（Orca `9cd26919`、Zed `a83ce671`、T3 Code `b050b3b7`）。[已有 Settings 实测](../../openspec/changes/unify-agent-settings-and-launch-status/verification.md)覆盖 Codex、Claude Code 和 OpenCode 收发，Cursor 只确认检测与未登录状态。本次是静态对照，未运行三家产品或试编替代模块。

**复用口径**　直接复用指使用已有外部组件或引入完整、独立的 Rust 依赖。Orca 和 T3 的 TypeScript 仅用于对照机制和测试。Zed 的 [agent_servers](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/Cargo.toml#L6) 与 [acp_thread](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/Cargo.toml#L6) 标注 GPL-3.0-or-later，且依赖编辑器环境，这两块只参考行为。下文的 Rust 移植均不计作直接复用。

## 整套采用的取舍

**建议继续使用上游厂商连接器，在 Rust 中按 Orca 的做法统一一次会话由哪个驱动接手、如何投递、何时释放。** 这是一处跨越 06、08、10、12 的改动。05 单独验证现成 Rust 依赖能否接管标准 ACP。其余能力随现有实现演进，表中的三个参考产品不构成引入清单。

判断成熟度时看现有能力能否完成真实操作、遇到中断后能否说清结果。判断成本时看新增一个驱动、升级一次协议、恢复一份旧数据需要改动哪些地方，以及上游修复能否通过升级获得。以下是基于源码和现有验收的工程判断，没有估算工期。

| 可选路线 | 今天可以利用的能力 | 之后由谁维护，何时值得采用 |
| --- | --- | --- |
| 完整沿用 Orca 的结构化会话运行时 | 驱动从获取、投递到退出有连贯的处理方式，[只重试确定未发送的输入](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/host/testing/structured-agent-session-unsent-codex.test.ts)也有测试 | Rust 移植后要自行跟进上游。[投递循环的依赖](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/delivery/structured-agent-session-delivery-loop-deps.ts)包含日志、待发项和启动状态，[路由](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter-router.ts#L87-L96)还参与 Bot 群组决策。若连日志一起采用，需要迁移已有的本地可见历史并交接写入权。只取能独立交接的驱动职责。 |
| 完整沿用 Zed 外部 Agent 层 | ACP 版本协商、会话操作、早到事件和历史回放相互配合 | [连接接口](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)带入编辑器项目和线程模型，非 ACP 驱动仍要另行维护。将独立的协议依赖与编辑器代码分开评估。 |
| 完整沿用 T3 Provider 层 | 同类多实例、配置变更协调、驱动统一操作已有成套模型 | [会话接口](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts#L997-L1047)依赖 T3 的线程和运行身份。若引入完整实例系统，还需要迁移设置、密钥和历史引用。需要同一驱动多套配置长期并行时，再采用其实例模型。 |
| 保持当前实现不变 | 已有实际发送、停止、重启与恢复记录，现有绑定和设置无需迁移 | 标准协议演进要自己跟进。读历史、执行和追加各自识别通道，新增协议通道时容易漏改。保留已验证行为，替换这些重复判断。 |

### 一次会话如何贯穿四项能力

当前 [Supervisor](../../apps/desktop/host/src/agent_runtime/supervisor.rs#L68-L129) 为历史分页、读取模式、完整回放以及[实际执行](../../apps/desktop/host/src/agent_runtime/supervisor.rs#L189-L207)分别选择 SDK 或 ACP，[轮中追加](../../apps/desktop/host/src/agent_runtime/steering.rs#L365)也有通道选择。新增一种原生通道时要逐个找到这些入口。

采用 Orca 的[会话路由](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-acquisition-route.ts#L16-L64)和[投递结果](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-dispatch-outcome.ts#L14-L29)作为同一套设计。获取时记录实际驱动和本次启动身份，后续操作沿用这次绑定，释放时指向同一个持有者。驱动报告已接收、已进入传输但待确认、拒绝或结果未知。现有 [Core 队列](../../crates/sdable-core/src/session/message_queue.rs)继续保存未决输入和结论。[投递循环](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/delivery/structured-agent-session-delivery-loop.ts)中的停止与重查场景用于验收，循环本身依赖 Orca 日志，留在上游。

**检验替换是否划算**　以现有 ACP 和 Cursor SDK 两条路径验证。若读历史、追加、停止和释放仍须各自选择通道，或新结构还得同步另一份队列，说明改造没有省下维护工作。保留两类驱动内部的原生差异，不要求能力对齐。连接重建后仍要核对原绑定和授权。

## 接入与管理

[本域职责、交接与验收](agent-contexts/access.md)

| 模块 | Sdable | Orca | Zed | T3 Code |
| --- | --- | --- | --- | --- |
| 01 驱动注册与实例管理 | [目录](../../apps/desktop/host/src/agents/catalog.rs)登记内置和自定义入口，选择还涉及提供方路由。 | 按主机读取[启动设置](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/runtime/client/settings/runtime-client-settings.ts)，[运行实例](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)单独获取和释放。 | [AgentServerStore](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/project/src/agent_server_store.rs)按标识登记注册表来源和自定义命令，配置变化后重新登记。 | [实例注册表](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.ts)把驱动与实例分开，同类可多开，按配置变化协调实例。 |
| 02 环境与组件管理 | 有程序探测、[固定版本与完整性](../../connectors/catalog/catalog.json)、[组件安装更新](../../apps/desktop/host/src/agent_connectors.rs)。 | [启动解析](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-launch/structured-agent-command-resolution.ts)结合主机、命令覆盖和环境，缺少程序时返回诊断。 | [管理安装版本](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/project/src/agent_server_store.rs)，运行中的命令持有安装目录的使用权。 | [分发设置](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp-registry/src/settings.ts)允许自动选择、二进制、npx、uvx 或指定命令。 |
| 03 账户与凭据 | 有[系统钥匙串](../../apps/desktop/host/src/agents/adapter_process/keychain.rs)、[认证入口](../../apps/desktop/host/src/commands/application/agents/agent_authentication.rs)和账户检查。 | Claude 路径按配置目录[读取和移除钥匙串凭据](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/claude-accounts/runtime-auth/keychain.ts)，区分当前账户。 | [认证方法](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)和[连接认证状态](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp/auth_status.rs)分开，支持主动查询与变更通知。 | 按实例解析[密钥引用](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.ts)，凭据不可读时保留配置并标记不可用。 |
| 04 配置与设置服务 | [连接详情](../../apps/desktop/host/src/commands/application/agents/agent_connection)与实际启动共享 Rust 选择依据，支持保存后重新检查。 | [远端串行修改](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/runtime/client/settings/runtime-client-settings.ts)启动设置，[启动时解析](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-launch/structured-agent-command-resolution.ts)生效命令。 | [外部 Agent 表单](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/settings_ui/src/pages/external_agents_page.rs)检查冲突、保留高级字段，移除前核对来源。 | 驱动[声明字段](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp-registry/src/settings.ts)，[按实例保存](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerInstanceSaves.ts)，[服务端协调运行实例](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.ts)。 |

**01**　**保留现有登记。** 内置和自定义入口已有稳定引用。若要让同一内置驱动的多套账户或端点并行运行，再按 T3 引入实例身份，并一次处理 03、04、18 的关联。单纯增加一种 Agent 无需先迁移旧 ID。

**02**　**保留安装器和版本目录。** [现有组件维护](../../openspec/specs/agent-collaboration/connection-preparation/spec.md#L342)已按 Agent 隔离。只有需要旧会话不停机使用旧版、新会话同时启用新版时，Zed 的安装版本占用机制才值得移植。

**03**　**保留凭据实现。** 已有按实际入口认证和钥匙串回读，真实凭据故障与合成密钥读写均有[验证记录](../../openspec/changes/unify-agent-settings-and-launch-status/verification.md)。沿用源自 Orca 的实现，实例范围变动时再调整密钥归属，避免无收益的密钥迁移。

**04**　**保留设置服务和界面。** 设置、启动和重启回读已有共同依据。继续让 Rust 决定实际生效值和失效范围。若驱动数量增长到每次接入都要重复写同类表单，再引入声明式字段。用途继承和修复入口留在 Sdable。

## 协议与适配

[本域职责、交接与验收](agent-contexts/protocol.md)

| 模块 | Sdable | Orca | Zed | T3 Code |
| --- | --- | --- | --- | --- |
| 05 通信与协议客户端 | [自有 Rust 传输](../../crates/agent-transport/src/lib.rs)与 [Host](../../apps/desktop/host/src/agent_runtime/acp_transport.rs)共同处理帧、双向 RPC 和扩展。 | 有[通用分帧](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/shared/json-stream/main-process-ndjson-framer.ts)和[结构化 ACP 握手](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/acp/session/start/acp-structured-handshake.ts)，厂商原生路径另行处理。 | 使用[独立 Rust SDK](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/Cargo.toml#L521)，[连接层](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)处理版本选择和回退。 | [effect-acp](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/effect-acp/src/client.ts)统一协议版本与双向调用，另有[原生 Codex 客户端](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/effect-codex-app-server/src/client.ts)。 |
| 06 Provider 驱动 | [Provider 模块](../../apps/desktop/host/src/agent_runtime/providers)覆盖 Codex、Claude、OpenCode、Cursor 和自定义入口，已有外部连接器与原生桥。 | [统一适配器](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)让原生和 ACP 各自处理启动、发送、追加和退出。 | [外部命令](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/custom.rs)接入 [AgentConnection](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)，可选操作显式声明。 | [ProviderAdapter](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)定义操作、事件与错误，[ProviderHost](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderHost.ts)提供宿主能力。 |
| 07 能力与模型目录 | 已有[发现](../../apps/desktop/host/src/commands/application/agents/agent_model_discovery)、[能力判定](../../apps/desktop/host/src/agent_runtime/connection_capabilities.rs)和[发送前配置核实](../../apps/desktop/host/src/agent_runtime/acp_session_config.rs)。 | [探测缓存](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/shared/concurrency/capability-probe-cache.ts)区分支持、不支持和未知，[活跃会话](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/acp/session/acp-structured-session-adapter.ts)报告选项变化。 | [连接接口](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)按能力提供模型选择与会话操作。 | [ACP 运行时](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/AcpSessionRuntime.ts)接收模型、模式、选项和可用命令的更新。 |

**05**　**验证整包替换。** [当前客户端](../../crates/agent-transport/src/acp.rs#L1)自行维护 ACP v1。协议版本演进的成本适合交给[独立 Rust ACP SDK](https://docs.rs/agent-client-protocol/latest/agent_client_protocol/)。接管标准请求跟踪、反向调用、断连且保住自定义扩展后，才删除对应手写路径。若仍需并行维护两套标准 RPC，则维持现状。[Cursor 通道](../../apps/desktop/host/src/agent_runtime/cursor_sdk.rs)仍使用通用传输。

**06**　**复用现成连接器，调整驱动入口。** Codex 和 Claude 继续使用[已登记的上游原包](../../connectors/catalog/catalog.json)。采用 Orca 的会话路由，让新通道实现一次驱动操作即可接入。去掉上层重复选择 ACP 或 SDK 的分支，不移植 Orca 自有的厂商后端。

**07**　**保留能力和模型目录。** [当前实现](../../apps/desktop/host/src/agent_runtime/connection_capabilities.rs#L52-L99)已经区分支持、不支持、未知和失败，并核实会话配置。另加探测缓存会增加失效维护。若测得重复探测影响启动，再处理同一来源的并发请求。

## 运行时

[本域职责、交接与验收](agent-contexts/runtime.md)

| 模块 | Sdable | Orca | Zed | T3 Code |
| --- | --- | --- | --- | --- |
| 08 进程与连接生命周期 | [Supervisor](../../apps/desktop/host/src/agent_runtime/supervisor.rs)、[预热](../../apps/desktop/host/src/agent_runtime/warmup.rs)与 [Host](../../apps/desktop/host/src/agent_runtime/acp_host.rs)分担复用、空闲回收与退出。 | [共享服务](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/codex/app-server/shared-servers/codex-shared-server-lease-set.ts)按会话跟踪占用，[获取与释放](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)区分连接失效和进程退出。 | [传输](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp/transport.rs)关联子进程、退出和安装版本占用，[连接](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)负责协商。 | [运行时](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/AcpSessionRuntime.ts)管理启动和关闭，[契约测试](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-testing/src/adapterContract.ts)覆盖握手挂起、传输死亡。 |
| 09 执行环境与隔离 | [工作区绑定](../../apps/desktop/host/src/agent_runtime/session_controller/turn_workspace.rs)锁定本轮目录，启动环境和执行权限由不同路径落实。 | [启动环境](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-launch/structured-agent-command-resolution.ts)按主机解析，[Claude 启动参数](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/claude/structured/launch/claude-structured-launch-flags.ts)控制环境和 MCP 配置传递。 | [工作目录](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)包含主目录和附加路径，[程序解析](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/project/src/agent_server_store.rs)接入项目环境。 | [会话运行时](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/AcpSessionRuntime.ts)传目录和环境，[宿主](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderHost.ts)限定附件路径。 |
| 10 原生会话管理 | [获取原生会话](../../apps/desktop/host/src/agent_runtime/acp_turn_session.rs)时核对绑定，支持新建、复用、恢复和关闭。 | [握手](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/acp/session/start/acp-structured-handshake.ts)区分原会话恢复和替代，[适配器](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)可声明回退、分叉与压缩。 | [会话接口](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)区分加载历史、只恢复、分叉、截断和列表管理。 | [ACP 运行时](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/AcpSessionRuntime.ts)按能力选择打开方式，[驱动契约](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)另有快照、回退和分叉。 |

**08**　**沿用进程控制，统一获取与释放。** [当前资源管理](../../apps/desktop/host/src/agent_runtime/acp_host.rs#L201-L248)会阻止旧连接尚未完成清理时被替换。把这个保证保留下来，随 06 将实际占用者交给同一路由追踪。独占进程无需引入共享服务池。

**09**　**保留工作区与权限边界。** 已有本轮目录绑定。目录参数只能证明选中了路径，不能证明沙箱或资源限制生效。需要新的隔离保证时，按实际执行后端独立验证，避免维护一套各驱动无法兑现的统一承诺。

**10**　**复用同一次驱动绑定。** 将新建、读历史、恢复执行、关闭交给 06 的路由，保留[原身份恢复规则](../../openspec/specs/agent-collaboration/provider-sessions/spec.md#L53-L71)。恢复失败要能指向原会话重试，禁用自动替代。分叉、回退等操作按驱动能力开放。

## 交互与执行

[本域职责、交接与验收](agent-contexts/execution.md)

| 模块 | Sdable | Orca | Zed | T3 Code |
| --- | --- | --- | --- | --- |
| 11 消息与上下文 | [结构化输入](../../crates/sdable-core/src/session/structured_input.rs)、[上下文补充](../../apps/desktop/host/src/agent_runtime/agent_input.rs)和[压缩](../../apps/desktop/host/src/agent_runtime/providers/context_compaction.rs)已接入，包含项目材料语义。 | [Codex 发送](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/codex/structured/turns/codex-structured-turn-start.ts)组合正文、单条消息选项和 MCP 应用上下文。 | [内容块接口](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)在发送前校验输入，并支持会话级发送。 | [消息契约](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)携带附件与追加消息标识，[宿主](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderHost.ts)解析可读附件。 |
| 12 投递与轮次控制 | [持久队列](../../crates/sdable-core/src/session/message_queue.rs)、[轮中追加](../../apps/desktop/host/src/agent_runtime/steering.rs)和停止已有未决、迟到及恢复处理。 | [投递循环](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/delivery/structured-agent-session-delivery-loop.ts)等待后复核是否已停止或换代，[停止和关闭](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/termination/structured-agent-session-host-lifetime.ts)分别处理。 | [发送接口](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)区分接收回执和执行完成，支持关联客户端消息。 | [驱动契约](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)标出首次可能送达的时点，追加另有接收状态。 |
| 13 事件与输出 | [ACP 更新](../../apps/desktop/host/src/agent_runtime/acp_updates.rs)、[原生事实](../../apps/desktop/host/src/agent_runtime/native_facts.rs)与项目事件之间已有转换。 | [会话事件路由](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/acp/timeline/acp-session-event-routing.ts)区分流式内容、工具更新和选项变化。 | [会话更新](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp/session_updates.rs)暂存早到事件，[连接](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)协调消费完成与回放。 | [ACP 适配](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/adapter.ts)转换工具与用量等事实，[统一事件](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)面向上层消费者。 |

**11**　**保留输入和材料交付。** 通用内容块可随 05 使用 SDK 类型。材料可见范围、补充指令和各驱动实际支持的编码已有独立需求，另建通用消息模型会多一次转换。新增附件类型时再核对通用表示能否直接承载。

**12**　**按 Orca 统一驱动回执，沿用唯一队列。** [现有回归](../../openspec/changes/reconcile-agent-delivery-after-reconnect/tasks.md)已覆盖旧连接退出、断线未知及显式重试。只移植驱动报告送达证据的约定，沿用本地排队、暂停、恢复和结算。等待回执期间不能因超时自动重发。

**13**　**保留事件处理。** 现有[事件投影规则](../../openspec/specs/agent-collaboration/session-history/spec.md#L9-L28)要求保留原生来源、区分控制更新和可见内容。05 可接管标准消息解析。只有多个驱动反复实现相同的事件排序、关联逻辑时，才把相同部分上移。

## 双向协作

[本域职责、交接与验收](agent-contexts/collaboration.md)

| 模块 | Sdable | Orca | Zed | T3 Code |
| --- | --- | --- | --- | --- |
| 14 交互与授权执行 | [权限](../../apps/desktop/host/src/agent_runtime/acp_permission.rs)、[提问](../../apps/desktop/host/src/agent_runtime/acp_elicitation.rs)与 [Core 交互记录](../../crates/sdable-core/src/session/interaction.rs)已有对应处理。 | [回答流程](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)先占用有效回调，准备答复并记账，再交还 Agent。 | [连接](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)按会话定位权限和表单请求，处理取消。 | [协议客户端](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/effect-acp/src/client.ts)接收反向请求，[驱动](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)统一接收批准决定和用户答案。 |
| 15 工具与宿主服务 | 已有 [MCP 注册](../../apps/desktop/host/src/agent_runtime/mcp_registry.rs)、[请求桥](../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/request.rs)和业务工具执行入口。 | [运行中会话](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)提供 MCP 管理和应用调用，[启动层](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/claude/structured/launch/claude-structured-launch-flags.ts)处理厂商配置传递。 | 从[项目配置](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)接入 MCP，终端能力与编辑器宿主配合。 | [客户端](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/effect-acp/src/client.ts)暴露文件、终端和扩展处理器，[MCP 桥](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/mcpOverAcpBridge.ts)管理会话与清理。 |
| 16 多会话协作与主动通知 | 已有[委托](../../apps/desktop/host/src/agent_runtime/delegation.rs)、[主动通知](../../apps/desktop/host/src/agent_runtime/notifications.rs)与按会话、轮次隔离的投递。 | [子会话更新](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/acp/timeline/acp-subagent-update.ts)关联外层会话、子会话、工具和回放状态。 | [父子会话路由](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)由根会话控制子会话的可寻址范围，分别处理回放。 | [子会话事件](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/adapter.ts)形成子线程及活动记录，[驱动](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)上报子 Agent 状态。 |

**14**　**保留交互处理。** 05 接管标准反向调用时，移除相应的请求编解码。授权决定、答复有效期和执行记录沿用现有通路。引入另一套审批状态将增加取消与恢复时的核对成本。

**15**　**保留 MCP 和工具宿主。** 已有工具发布、路由和准入。标准协议部分跟随 05，业务处理器保持原位。若新增驱动需要独立的文件或终端服务，再抽取相应宿主操作，避免为未开放的能力扩大权限范围。

**16**　**保留协作和通知。** [本地行为](../../openspec/changes/add-agent-notifications/proposal.md)需要按轮查询、取消和隔离迟到响应。三家的子会话事件可表达活动与父子关系，尚不足以替代这条通知路径。驱动可以报告原生父子关系，正式委托、Observer 交付和 Workspace 推进由 Sdable 掌握。

## 数据与运维

[本域职责、交接与验收](agent-contexts/history.md)

| 模块 | Sdable | Orca | Zed | T3 Code |
| --- | --- | --- | --- | --- |
| 17 持久化、历史与恢复 | Core [保存可见消息](../../crates/sdable-core/src/session/history.rs#L95-L165)，Host 支持[本地读取](../../apps/desktop/host/src/agent_runtime/session_controller/history/local.rs)，旧缺口可按原绑定从[原生历史](../../apps/desktop/host/src/agent_runtime/native_history)补齐。 | [会话日志](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/host/structured-agent-session-host-types.ts)维护游标和写入，[恢复路径](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts)可从原生历史补齐记录。 | [会话列表与加载](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/acp_thread/src/connection.rs)配合[回放标记](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)区分读取旧内容和继续会话。 | [驱动](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-core/src/server/ProviderAdapter.ts)可读取原生线程快照，[运行时](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/AcpSessionRuntime.ts)区分加载和恢复。 |
| 18 状态、诊断与维护 | 已有[状态汇总](../../apps/desktop/host/src/commands/application/agents/agent_connection_projection/mod.rs)、[诊断处理](../../apps/desktop/host/src/agents/diagnostic_text.rs)和设置页检查入口。 | [命令解析](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-launch/structured-agent-command-resolution.ts)给出启动诊断，[重新附着](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/startup/structured-agent-session-kept-agent.ts)区分成功、未决、失败与进程消失。 | [连接错误](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp.rs)携带退出信息与末段错误输出，[认证状态](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/acp/auth_status.rs)可单独刷新。 | [不可用实例快照](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/unavailableProviderSnapshot.ts)保留错误状态，[错误输出](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp/src/server/stderr.ts)限长并脱敏。 |

**17**　**保留本地可见历史和原生补缺。** [本地历史变更](../../openspec/changes/persist-local-session-history/specs/agent-collaboration/session-history/spec.md#L92-L108)已调整基础规格。已有[离线翻页和补录去重测试](../../apps/desktop/host/src/agent_runtime/session_controller/history/local/tests.rs#L216-L270)。换用 Orca 日志要交接现有消息、附件和未决提交，尚未发现能抵消迁移成本的能力缺口。读取记录不能证明送达或触发重发。

**18**　**保留状态汇总与修复入口。** [配置测试与实时连接已分开](../../openspec/specs/agent-collaboration/connection-preparation/spec.md#L393)。让 06 直接报告驱动、阶段和退出事实。若 01 引入并行实例，再把诊断按实例隔离，避免一份状态覆盖另一份。

具体故障用例见[源码对照与验证备忘](agent-connection-sources.md#后续替换时的验证备忘)，设置交互见[Agent 设置与连接层替换方案](agent-settings-replacement.md)。
