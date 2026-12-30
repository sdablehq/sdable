# Agent 设置与连接层替换方案

> [实施顺序与约束](agent-runtime-roadmap.md)规定连接基础层使用 Rust，保留凭据管理。Orca 与 T3 的 TypeScript 模块只作源码和行为对照。

设计提案 · 延续[基础层边界](agent-connection-boundary.md)与[连接层源码清单](agent-connection-sources.md)。本轮覆盖桌面端 Agent 设置、从工作入口返回设置的路径，以及设置如何影响下一次真实执行。没有切换生产实现。

**建议把旧 Agent 设置拆成「连接」和「工作用途」两个区域。连接区按 T3 的实例组织，借用 Orca 的就地发现与修复，添加入口参考 Zed。工作用途由 Sdable 决定。先替换自定义 ACP 的完整使用路径，再把同一套操作接到内置 Agent。**

不把更换页面、迁移配置存储、切换协议绑成一次发布。每步都从设置进入真实工作，用同一组结果决定旧实现能否退出。只要能完整承接一项职责，模块中的其他能力可以原样保留。

## 用户看到什么

沿用 [Settings 导航](../../apps/desktop/src/features/settings/SettingsWorkspace.tsx) 和[相邻设置页的分组与控件](../../apps/desktop/src/features/settings/SettingsGroup.scss)。下面是示意数据。实际文案随入口、授权和可用能力变化。

```text
设置  /  Agent 连接

连接                                             添加 Agent
  Codex          Codex App · 已登录       可按需启动     管理
  Claude Code    本机 CLI                需要登录       登录
  本地助手        自定义 ACP               找不到程序     选择文件
  其他可接入的 Agent                                    展开

工作用途
  默认顺序        Codex → 本地助手                         编辑
  讨论            沿用默认 · 当前为 Codex                  编辑
  执行            沿用默认 · 当前为 Codex                  编辑
  复核            指定 Claude Code · 需要登录              去处理
```

- **连接列表**以用户配置的实例为行，展示名称、来源、必要的脱敏账户提示、可用状态和一个主要操作。已配置但暂时找不到的入口仍在原处。可发现但尚未添加的选项单独收起。仅可配置的 Agent 不混入对话选择器。列表可查看最后一次成功结果，过期时标明待复查。
- **连接详情**按当前入口提供来源切换、安装或修复、登录或密钥管理、模型与能力、重新检查。常用操作直接可见，命令、参数、环境变量、版本和诊断按需展开。模型目录在这里核实，按用途选择模型放在工作用途区。走现有凭据入口，普通表单不回填已保存的密钥。
- **添加 Agent**先提供已有受管目录、本机入口和自定义 ACP 命令。已有来源直接定位到对应实例。公共 ACP Registry 需要独立的目录获取和制品安装支持，接通后再开放该入口。当前受管目录与公共注册表分开标明来源。
- **工作用途**保留讨论、起草、执行、复核、观察的实际差别。默认顺序、明确覆盖、权限、提示词、Worker 接续、子 Agent 偏好及观察选项按用途呈现。默认列表可以按用户顺序顺延，显式指定的复核连接失效时留在原选择并提供修复入口。沿用 [Host 的 resolve](../../apps/desktop/host/src/agents/intents.rs#L231) 与 [selection / displayTarget](../../apps/desktop/src/types/agentIntent.ts) 表达这一差别。
- **从会话进来**直接定位到发生问题的连接和操作，修复后返回原工作，保留输入草稿和焦点。只执行用户明确发起的发送。设置与输入框共用模型控件、名称和可用性依据。窄窗下说明和操作可换行，同一故障在详情里只出现一份可复制的诊断。

## 三家从设置到执行的路径

以下源码固定到与前次连接层调研相同的提交。官网使用说明用于核对入口，具体实现以固定源码为准。

### Orca · 9cd26919

[快捷设置弹窗](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/agent/AgentSettingsDialog.tsx#L100-L124) 和[完整设置](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/AgentsPane.tsx#L81-L162) 共用 AgentsPane。启动目录按执行环境读取检测结果，区分[已发现与未发现](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/AgentLaunchSettingsCatalog.tsx#L110-L173)。[行内详情](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/AgentCatalogRow.tsx#L303-L351) 提供命令修正和权限等操作。检测结果改变时，[列表移动已有行](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/AgentDetectionCatalog.tsx#L38-L74)，[行宿主](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/AgentCatalogRowHost.tsx#L11-L35) 保持已挂载的编辑器。

[本地写入](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/AgentLaunchSettingsSection.tsx#L153-L169) 与[远端读取和串行更新](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/HostAgentLaunchSettings.tsx#L67-L137) 分流。运行时的 [mutateAgentLaunch](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/runtime/client/settings/runtime-client-settings.ts#L183-L224) 持久化更新，处理回滚与自有钩子。后续[结构化会话启动](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-launch/structured-agent-command-resolution.ts#L141-L208) 解析命令覆盖值和实际可执行程序，找不到程序可以在启动前给出诊断。

**取舍**　采用同一详情入口、就地修复和编辑时保留焦点。Orca 的默认终端 Agent、终端与聊天启动方式、自动权限、团队策略和钩子同步已经进入[设置模型](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/shared/agent-launch/choices/agent-launch-settings.ts#L61-L107)。直接挂载整页会引入这些决定。保留[权限不能因参数转换而扩大](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/shared/agent-launch/choices/agent-launch-preferences.test.ts#L11-L84)的测试场景。

### Zed · a83ce671

[External Agents](https://zed.dev/docs/ai/external-agents) 聚焦外部 Agent 的登记。[添加菜单](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/settings_ui/src/pages/external_agents_page.rs#L281-L298) 分成注册表安装与自定义命令。[保存](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/settings_ui/src/pages/external_agents_page.rs#L717-L775) 检查冲突，[表单构造](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/settings_ui/src/pages/external_agents_page.rs#L810-L876) 保留高级配置并检查环境变量，[移除](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/settings_ui/src/pages/external_agents_page.rs#L224-L247) 核对来源是否仍然一致。配置变化使 [AgentServerStore](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/project/src/agent_server_store.rs#L294-L344) 重新登记，连接时[取出实际命令交给 ACP](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/agent_servers/src/custom.rs#L198-L284)。

**取舍**　采用入口分流、重复键提示、保留未编辑字段和删除前校验。移除登记、注销账户、卸载程序是不同操作。Zed 这版表单按空白拆参数，带空格的单个参数会改变，因此这里选 T3 的逐行方式。Zed 的 [settings_ui](https://github.com/zed-industries/zed/blob/a83ce67129ca2ba66addf5f5707cd2aa775f9f5b/crates/settings_ui/Cargo.toml#L1-L10) 标注 GPL-3.0-or-later，且依赖 GPUI 和编辑器。本方案只取行为和用例，不复制该页源码。

### T3 Code · b050b3b7

[Providers 使用说明](https://t3.codes/docs/providers-acp) 和[添加对话框](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/web/src/components/settings/AddProviderInstanceDialog.tsx#L283-L352) 体现了按实例配置的方式。[实例详情](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/web/src/components/settings/ProviderInstanceDetail.tsx#L606-L692) 把登录、启动配置、环境和模型分开。[驱动声明](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp-registry/src/settings.ts#L10-L68) 给出字段、顺序和可见性，[表单](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/web/src/components/settings/ProviderSettingsForm.tsx#L430-L466) 按声明渲染。同种驱动的设置和凭据属于各自的实例。

[单实例编辑串行保存](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/web/src/components/settings/ProviderSettingsPanel.tsx#L1028-L1051) → [服务端接收变更](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/ws.ts#L2529-L2541) → [设置变更后重读并协调实例](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistryHydration.ts#L145-L163) → [按变化范围替换运行实例](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.ts#L535-L572) → [启动前核对实例仍有效](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.ts#L474-L484)。[ACP 适配器](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp-registry/src/server/adapter.ts#L163-L199) 接入运行时，底层协议见[前次清单](agent-connection-sources.md)。改显示名不终止会话，目录变化与凭据、程序变化有不同处理，见[分类实现](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.ts#L86-L104)和[回归测试](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/provider/ProviderInstanceRegistry.test.ts#L442-L467)。

**取舍**　采用实例作为设置与启动的共同对象。T3 的[前端更新计划](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerInstanceSettings.ts#L514-L538)会在禁用特定实例时重置文本生成选择，[服务端移除](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/apps/server/src/serverSettings.ts#L264-L307)还会清理项目覆盖和偏好。Sdable 要保留历史引用和不可用的显式选择，不能整段接管这些写入。

## 上游行为对照

下列 TypeScript 文件只用于源码对照。若另有可整块复用的 Rust 模块，按[第三方声明](../../THIRD_PARTY_NOTICES.md)记录来源、测试与依赖。

| 上游源码 | 结论 | 取用方式与退出条件 |
| --- | --- | --- |
| T3 [argumentRows.ts](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/argumentRows.ts) | 行为参考 | 保留启动参数的顺序、空值和边界，采用现有设置控件。 |
| Orca [settings-list-scroll.ts](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/section-layout/settings-list-scroll.ts) | 行为参考 | 定位具体设置行时验证窄窗与嵌套滚动。 |
| Orca [agent-catalog-row-placement.ts](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/launch/agent-catalog-row-placement.ts) | 行为参考 | 编辑时保持行位置和焦点稳定。 |
| T3 [providerInstance.ts](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/contracts/src/providerInstance.ts)、[baseSchemas.ts](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/contracts/src/baseSchemas.ts)、[secretReference.ts](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/contracts/src/secretReference.ts) | 行为参考 | 延续 Rust 配置模型与凭据引用，回归旧 ID 和未知字段。 |
| T3 [providerInstanceSaves.ts](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerInstanceSaves.ts) 和[测试](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerInstanceSaves.test.ts) | 行为参考 | 继续使用 Host 的版本校验，测试保存与推送交错。 |
| T3 [effect-acp](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/effect-acp/package.json)、[effect-codex-app-server](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/effect-codex-app-server/package.json) | 行为参考 | 提取消息方向、取消和退出场景，在 Rust 传输层回放。 |
| Orca [能力探测缓存](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/shared/concurrency/capability-probe-cache.ts)、[分帧模块](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/shared/json-stream/main-process-ndjson-framer.ts)、[Codex 租约索引](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/codex/app-server/shared-servers/codex-shared-server-lease-set.ts) | 行为参考 | 按缺口补充 Rust 探测、分帧与租约用例。 |
| T3 [表单推导](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerSettingsForm.ts#L1-L18)、[实例设置](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerInstanceSettings.ts)、[注册表包](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/provider-acp-registry/package.json)、Orca [AgentsPane](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/renderer/src/components/settings/agents/AgentsPane.tsx) | 行为参考 | 排除工作区状态和隐式副作用，设置沿用 Sdable 控件。 |

### 为什么暂不直接采用 T3 的实例 ID

Sdable [已有校验](../../apps/desktop/host/src/agents/catalog.rs#L76) 允许点号，T3 [格式](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/contracts/src/providerInstance.ts#L7-L28) 要求以字母开头，最多 64 字符，不能含点号。T3 [按名称生成 ID 的函数](https://github.com/pingdotgg/t3code/blob/b050b3b7341fc0296070a4f6866969c7feca1fb1/packages/client-runtime/src/providerInstanceIds.ts) 对纯中文名称可能生成空串。旧的 `dev.local` 必须仍能被工作用途、原会话和自定义入口引用。展示名改变也不能重建身份。先沿用现有稳定 ID。展示名与启动参数都不能作为实例身份。

### 已做的小范围验证

在本机 Node 24.15.0 的内存里，用固定提交的 T3 参数行、实例 ID、Orca 滚动计算与 [Sdable 原表单函数](../../apps/desktop/src/features/settings/CustomAgentsDialog.tsx#L16) 运行 9 项合成断言。未启动 GUI 或 Provider。

| 输入 | 观察 | 替换验收 |
| --- | --- | --- |
| 多行粘贴含空行、单个参数内有空格、首尾有空格 | T3 保留非空行内容，焦点指向最后一个新行，未编辑的行 ID 不变。旧表单去掉首尾空格 | 实际子进程收到的参数数组逐项一致，空行粘贴与显式空参数分开检查 |
| 环境输入含 MODE=one、MODE=two 和 BADLINE | 旧表单只保留 MODE=two，格式错误行消失 | 在转换为键值表前逐行检查，指出重复和错误行，修复前不覆盖已保存值 |
| 名称「本地助手」和已有同名英文 ID | T3 的名称生成返回空串，英文重名可顺延到第三个候选 | 名称与身份独立。中文名可保存，改名后旧引用可用 |
| 400 像素视口内，目标高 40，顶部为 100 或 390 | Orca 计算的滚动量分别为 0 和 54 像素 | 真实窄窗另验焦点、按钮、嵌套滚动和返回位置 |

## Sdable 的实现与切换顺序

### 1. 先替换自定义 ACP

[CustomAgentsDialog](../../apps/desktop/src/features/settings/CustomAgentsDialog.tsx) 的整组编辑改为从列表新建或编辑单个实例。参考 T3 的参数边界和 Zed 的重复键校验。普通输入沿用逐行编辑，既有空参数或多行值使用 JSON 字符串数组无损编辑。Host 继续执行[现有校验与版本检查](../../apps/desktop/host/src/commands/application/agents/agent_connection/mod.rs#L203)。第一步可继续按当前接口提交带版本的完整列表。冲突时重读，其他实例变更可保留，当前实例发生冲突则展示差异并保留草稿。

跑通新增、保存、检查、发现模型、设为讨论默认、真实发送、重启、原身份续聊、故意改坏再修复、移除登记。旧入口在并发编辑、诊断、草稿和历史引用验证后退出。若需要消除全量提交，再把单实例变更移到 Host 当前配置事务里，保留同一份存储和版本校验。

### 2. 内置 Agent 共用一个连接详情

让 [AgentSettingsContent](../../apps/desktop/src/features/settings/AgentSettingsContent.tsx) 组织连接与用途，替换 [AgentConnectionsPanel](../../apps/desktop/src/features/settings/AgentConnectionsPanel.tsx) 内的固定选项分支。以 [AgentIntegrationDefinition](../../apps/desktop/src/types/session.ts#L608) 给出的来源和认证方式渲染，以 [AgentConnectionLayers](../../apps/desktop/src/types/session.ts#L731) 和模型发现结果显示操作。保留现有安装、[认证与密钥回读](../../apps/desktop/host/src/commands/application/agents/agent_authentication.rs#L359)、[准备连接](../../apps/desktop/host/src/commands/application/agents/agent_connection/mod.rs#L358)和[模型发现](../../apps/desktop/host/src/commands/application/agents/agent_model_discovery/mod.rs#L212)实现，直到有模块能完整承接。

- 初期内置实例沿用 adapter ID，自定义入口沿用其已有 ID。Codex App 与 CLI 仍是来源选择。若要并存两个同驱动账户，先将凭据、目录、操作锁、会话绑定和回调按实例隔离，再开放新增账户。单改页面键值无法提供隔离。
- 设置保存回执只证明配置已写入。[按版本接收目录](../../apps/desktop/src/features/settings/useApplicationAgents.ts#L23)，旧探测不能覆盖新选择。改展示名不触发重连，改来源、凭据或启动环境需重新核实。工作占用时按 Host 的锁定事实处理，不能悄悄迁移执行中的会话。
- 「可按需启动」依据与工作入口相同的发送准入。仅检测到程序、曾成功连接、保存了密钥，都不足以判定可用。状态未知时提供检查。移除 [agentConnection.ts](../../apps/desktop/src/components/agent/agentConnection.ts#L42) 与各页面中重复判断前，先证明设置、输入框和真实 Host 的操作结果一致。

### 3. 重做工作用途的呈现，保留业务判断

[AgentIntentsPanel](../../apps/desktop/src/features/settings/AgentIntentsPanel.tsx) 的关系图和编辑布局均可替换。默认列表和每个用途先显示实际结果，再进入编辑。继续复用 [模型选择](../../apps/desktop/src/components/agent/AgentModelSelection.tsx)、[权限选择](../../apps/desktop/src/components/agent/AgentPermissionSelection.tsx) 和 [用途保存](../../apps/desktop/src/features/settings/useAgentIntents.ts)。由 Sdable 处理候选顺序、执行资格、复核授权、已接纳工作的快照与引用。比较默认顺延、明确覆盖失效、保存失败和旧读取晚到四种场景后退出旧布局。

### 4. 用同一设置页决定底层是否更换

固定用户选择和 Agent 制品，用上游协议用例对照 Rust Host 的消息分类、序列化、取消、退出回收与分发。只让一个客户端持有真实会话。用隔离数据或记录回放对照，不对实际工作重复发送。

若新实现能承接现有协议、兼容与错误处理，并使维护或用户体验有明确改善，再退出被接管的 [ACP 传输与路由](../../apps/desktop/host/src/agent_runtime/acp_transport.rs)。另测 Codex 原生路径时沿用同一个设置实例，核对原会话身份、追加、审批、MCP 和历史。原绑定不能恢复时保留旧会话原通路。参照 Orca 验证投递、日志与恢复的一致性。页面替换不以运行时试验胜出为条件。

## 交付判断

用[设置页七组场景](agent-connection-sources.md#设置页验收场景)和[连接层十组场景](agent-connection-sources.md#验收场景)对照。每项记录新旧结果、实际入口、配置版本、脱敏的运行事实、失败与恢复、保留和删除的模块。用相同账户条件和等价隔离会话比较首次可用、首条回复、重启恢复、进程树内存、维护差异和需要长期保留的补丁。没有真实对端证据的组合标记为未验证。

首个交付以一个已有自定义 ACP 配置和一个内置 Codex 来源为样本。用户从设置完成配置，回到工作发出一次消息并收到匹配回复，重启后能继续原会话。再验证复核的明确覆盖失效不会更换账户或放宽权限。各入口分别切换和回退，旧版界面可重读同一份已保存配置，不依赖一次性数据迁移。
