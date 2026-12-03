# 公共历史读取语义与 Provider 边界

状态：Proposed，2026-11-05。此文是设计说明，行为权威属于同目录 specs delta；受控实现与 Claude 能力探测已记录，真实 Provider 全链路与连接器交付仍未成立。

## Context

| 现象与触发 | 已有证据 | 最早可控边界与影响 |
| --- | --- | --- |
| 非 Codex Session 浏览历史返回 30136 | `apps/desktop/host/src/agent_runtime/native_history.rs` 对非 Codex 直接 Unsupported；命令将该结果转成未声明原生范围的错误 | Host 读取模式与 Provider 适配，影响 CC、OpenCode、Cursor；与底层模型无关 |
| 公共页面要求 Turn/items，原生事实解析仅接受 Codex | 同目录 `native_facts.rs`、`native_history.rs` 及 `connectors/codex/src/NativeFacts.ts` | 不能只删厂商判断；CC 消息 UUID 与 Codex Turn/item 不具备天然等价关系 |
| 完整回放与前端展示不必同粒度 | `acp_history_replay.rs`、`HistoryCache::finish_load_with_verified_ids` 与 `history/page.rs` 已有回放解析、原子快照和有界展示 | 复用既有 owner；生产入口仍需重新接通并实际验证，不把 helper 存在当作实现完成 |
| CC 分页参数不等于原生范围读取闭环 | 官方 SDK 提供 `getSessionMessages` 的 limit/offset；现有 CC ACP 原包实现 session/load，但未接入本项目分页扩展 | 必须验证源码/实际数据读取、尾页定位、分页一致性和身份，然后交付 ACP 能力，不能先宣称支持 |

问题按共同读取契约归集；不延伸修复发现、模型配置、权限策略或无关存储问题。

## Goals / Non-Goals

目标是一个真实可执行的读取闭环：原 Provider 会话 → 当前 ACP 能力 → 明确读取模式 → 所属适配器 → 同一 Host 内存缓存 → 有界页面。支持成功、失败、显式重试、重启和过期响应隔离。

不引入新的持久历史库、消息总线、后台同步服务、Provider 直连旁路、Agent 必填参数或新的业务 Turn。用户不需要手选游标类型或维护 Provider 锚点。精确 Turn 刷新沿原能力边界独立成立。

## Authority and Reuse

| 事实 | 唯一 owner | 生产者 / 消费者 / 生命周期 |
| --- | --- | --- |
| 普通正文和可读取历史 | Agent | Agent 生产；连接器读取；Host 只保留进程内投影，重启后回源 |
| Sdable Session、Turn、原 Provider 绑定和治理依据 | Core | 真实提交/回执生产；Host 校验；历史阅读不重建或接纳这些事实 |
| 实际连接能力与读取模式 | 既有 Host ACP runtime | 初始化声明和已实现契约生产；历史入口消费；连接或后端失效后旧结果失效 |
| 原生游标、消息及定位锚点 | 所属 Provider 连接器 | 原生接口生产；适配器验证解释；共享层透传关联，不按文本或位置补造 |
| 读取在途、发布与展示代次 | 既有 Session 历史 owner | 复用 HistoryReadLease、HistoryRequests、HistoryCache 和现有 revision；页面只投影 |
| 交付与支持证据 | 既有 Connector owner | 精确上游、制品、完整性与实测范围；目录记录不能代替本次能力协商 |

公共实现优先扩展最近的历史责任模块；无状态页面投影、图像和 Part 解析继续引用现有实现。连接器的原生请求、游标解释与身份映射按语义保持独立，不为减少代码行数合并不同原生规则。

## Mature Solutions

| 来源 | 已有语义 | 采用与边界 |
| --- | --- | --- |
| [ACP v1 session setup](https://github.com/agentclientprotocol/agent-client-protocol/blob/main/docs/protocol/v1/session-setup.mdx) | load 通过 update 完整回放，resume 可不回放；会话列表分页不是正文分页 | OpenCode/Cursor 使用标准完整回放；只声明 resume 不等于有历史 |
| [Claude Agent SDK](https://code.claude.com/docs/en/agent-sdk/typescript#getsessionmessages) | 消息读取可传 limit/offset，保留消息 UUID | 在 CC 连接器内部适配；不将 offset 冒称稳定原生游标，不将消息 UUID 冒称 Turn/item；物理读取成本仍待验证 |
| [OpenCode ACP replay 源码](https://github.com/anomalyco/opencode/blob/893e8dc43f05e872d4cac603486ce8a7181170fa/packages/cli/src/acp/replay.ts) | 内部按页读取后完成整段 ACP 回放 | 本次仍选完整回放；连接器内部优化不等于 Host 原生分页能力 |
| [Cursor ACP](https://cursor.com/docs/cli/acp) | 支持 session/load；本次公开文档未确认独立正文分页 | 不虚构分页或精确 Turn 支持；实际版本仍须真实运行验证 |
| [Tutti adapter 工厂](https://github.com/tutti-os/tutti/blob/207beeea554435618dffd3b579d0ffe112b065c4/packages/agent/daemon/runtime/provider_descriptors.go#L45) 与 [统一消息查询](https://github.com/tutti-os/tutti/blob/207beeea554435618dffd3b579d0ffe112b065c4/packages/agent/store-sqlite/activity_message_read.go#L12) | 公共上层接口、各家适配；历史分页来自自己的持久消息库 | 借鉴适配边界；不引入其正文持久化或 Codex/Claude 直连路径，因为本项目保留 Agent 所有权与 ACP 唯一连接 |

以上是文档和源码研究，不是本机连接器、真实 Agent 或 Tutti 云端 VM 版的兼容认证。

## Shared Contract

先定义共同语义，再确定最小 DTO；公共类型不得由复制 Codex 类型生成。以下是语义约束，不是已发布 Schema：

| 公共语义 | 适配责任 |
| --- | --- |
| 原会话与当前请求范围 | 始终绑定 Core 已保存的原 Provider Session、工作区和当前读取代次；不扩大到其他会话 |
| 有序消息与展示内容 | 保留来源真实消息边界、内容块与顺序；一页不等于一个业务 Turn，也不强制每条消息都具有 Turn/item |
| 原生关联 | 只投影能由生产者证明的原生消息、Turn、item、工具及提交回执关联；可选关联缺失不伪造 |
| 续读边界与完成情况 | 明确当前页是否还有更早材料、所请求范围是否完成；没有加载不能解释为删除或完整 |
| 不透明续读位置 | 由所属适配器解释，绑定原会话与有效读取基础；Host/UI 不解析 offset、ID 或游标内部格式 |
| 失败与现有内容 | 保留结构化主错误及来源范围，沿既有 handling_failed 追加次生错误；失败页不发布部分替换快照 |

Host 展示游标与 Provider 续读位置可以沿现有页面字段传递，但必须由 owner 区分和验证，不能互换。复用现有缓存代次，不另造持久游标登记表、快照数据库或租约服务。源端一致性由适配器证明；无法维持当前范围时明确失效并要求显式重试，不能声称 source snapshot 已冻结。

公共分页请求面向有序消息窗口；精确 Turn 的范围继续由可验证的业务/原生映射决定。调用方不要求 Agent 填写可推导的模式、游标封装或锚点。

## Provider Mapping and Delivery

| Provider | 本次目标读取模式 | 原生映射和验收 |
| --- | --- | --- |
| Codex | 分页 | 现有原生 Session/Turn/item 与真实工具回执保留在 Codex 适配器；转成公共消息窗口，保持现有精确 Turn 能力 |
| Claude Code | 优先分页；当前官方版本使用明确完整回放 | 官方连接器声明并验证分页后，使用 SDK 实际提供的会话和消息 UUID，真实工具身份按其内容结构映射。分页尚未交付时，当前官方 `session/load` 可作为独立完整回放模式；Turn 关联仅在有真实依据时提供，完整回放不自动启用精确 Turn 刷新 |
| OpenCode | 完整回放 | 按原 Session 的标准 load 接收 update，保留真实消息/工具边界；仅发布验证完成的内存快照 |
| Cursor | 完整回放 | 同一标准 load 生命周期；适配已有 Cursor 更新与真实消息边界，不从官方文档未声明的接口猜分页 |

这些是本 Change 的适配与验收目标，不是厂商名字授予的能力。Host 在读取开始时按分页、Provider 策略与实际 `loadSession` 声明选定模式：分页存在时 Claude Code 优先分页，否则只在该官方连接器明确声明 `loadSession` 时选择完整回放。读取失败后不会改用另一模式。完整回放中的 Agent 内部分页不改变 Host 所选模式。

CC 分页实施有前置交付依赖：先固定实际 SDK/客户端/上游连接器来源，验证 limit/offset 是否真的避免为一页聚合全会话、如何读取最新窗口、追加或压缩后的续读失效规则以及消息/工具锚点。官方 `claude-agent-acp` 0.100.0 与本机 0.79.0 的当前实现均先读取完整 SessionStore 再切片，因此只能作为 `FullReplay` 纳入，不通过分页验收。差距须在所属上游边界解决或明确保持分页未接通。

延用 [连接器独立交付 Change](../bind-codex-connector-to-sdable-release/proposal.md) 对 Claude 上游原包的约束：本方案以向该上游扩展 ACP 读取能力并消费实际发布版本为交付路径；不会复制为 SDable 派生包、增加包装运行时或改 Host 直连 SDK。上游能否接纳及何时交付尚未确认，是后续实施依赖；不能用本地补丁包冒充已交付。对外提交、包安装和发布不在本轮文档任务中执行。

现有 Codex 专用公共扩展仅服务旧结构。新契约须在所属协议 owner 显式修订版本，成批切换 Host 与实际连接器；删除旧公共契约的生产者、消费者和能力声明。新 Host 不兼容消费旧版范围响应，也不借旧配置、上游包名或分页失败恢复旧入口。原始历史与持久路由保留；删除运行旁路不等于删除用户材料。

## Lifecycle and Failure Semantics

1. 复用原会话身份与冷恢复权限，按当前连接结果选择已实现模式；历史入口不启动 Prompt 或业务 Turn。
2. 分页模式只读当前消息窗口；完整回放注册原 Session receiver 后调用标准 load。在途读取占用由既有 owner 管理，同会话冲突请求合并或串行，不持有阻塞其他 Session 的全局锁。
3. 回放期间拒绝 Permission/MCP 执行请求，不唤起审批、不登记自动许可、不执行治理 handler；工具目录只读发现仍按原契约处理。
4. 完整回放完成验证后原子发布；分页按真实边界合并。窗口/请求过期不能覆盖新状态，最新窗口未包含的旧页不被误删。共享 UI 和子会话读取继续消费同一 owner。
5. 读取失败保留已有有效内容与主错误，普通状态刷新不重新读取；显式重试仍用原模式、原 Provider 绑定。关闭页面不提前释放实际未结清读取的执行互斥。
6. Host 重启或缓存淘汰后回源读取；缓存不是持久历史权威。工作区回收后继续使用原路由，实际失败沿所属 Provider 报告，不创建替代会话。

OpenCode/Cursor 的完整回放会让冷读取时间与内存成本随历史增长，这是明确接受的模式成本；前端仍有界传输和渲染。此设计不承诺它们具备 Agent 侧按页 I/O。完整回放对 live 资源的初始化与绑定变化也必须按实际协议验证，不能因没有 Prompt 就忽略其生命周期。

## Scope and Validation

有限批次和文件 owner 见 [tasks](tasks.md)。本方案不预设数据库升级：普通正文不入库，优先复用已有治理锚点；如果真实 CC 映射确实需要改变持久 payload，须先补齐所属 storage-compatibility delta、版本和逐段测试，不能以 DTO 调整为由隐含改存储。

验收分开记录公共契约/适配器单元测试、Host 与 UI 入口测试、真实 Agent 路径、原生 App 展示和实际制品交付。成功、失败、恢复、旧入口零残留及四 Provider 范围均不可由 helper 测试、fixture 或其他 Provider 的通过代替。文档阶段只运行 Spec、coverage 映射和链接校验。
