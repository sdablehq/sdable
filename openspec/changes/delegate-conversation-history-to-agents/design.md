# 数据所有权与恢复边界

状态：Proposed；实现与验证见 tasks.md、coverage.md，代码提交不代表 Human Accept。

## 责任与成熟方案
沿用已核查的 Zed 外部 Agent 模式。Zed 的外部会话目录保留 Agent/session/workspace 身份，正文由 Agent 持有；load 前注册 receiver，支持仅 resume 时明确缺失历史。参考固定修订 [933d8d9](https://github.com/zed-industries/zed/tree/933d8d93819c749a607e561883855a9b95c79cea)：`crates/agent_servers/src/acp.rs`、`crates/agent_ui/src/thread_metadata_store.rs`、`crates/acp_thread/src/acp_thread.rs`。该比较是源码证据，不是运行时兼容认证。SDable 的执行权限继续由现有 Core/Host 治理，不能照搬编辑器执行权限。

当前可控问题位于两个边界：SessionStore.events 混合正文与治理依据；AcpHost 在 open/load 完成后才注册更新通道。只取消 SQL 写入会破坏 Definition 原文确认和幂等判据，只增加 UI 空态则不能补回丢失的 ACP replay。

## Core
Core 不保留第二份普通正文内存数组或持久快照。SessionEvent 可作为展示 DTO。
- SessionAnchor 保存真实 Host 身份/顺序/Turn/source/Provider Turn/中断与替换关系，不含正文和 Parts。沿用 Session、Turn、scope、读取位置与命令回执。
- DefinitionProposal 的独立持久 Review 条款及两个 Scenario 已转交完整方案识别与原位确认 Change。正文所有权保持本 Change 的边界；归档仅作为历史转交来源；首次确认及待确认资格以 [agent-conversation Current](../../specs/agent-conversation/spec.md) 和 [change-definition Current](../../specs/change-definition/spec.md) 为准，不再保留按普通 Human 输入顺序失效或保存用 Turn 的旧规则。此前实现与测试记录仅代表原语义。
- InteractionResponse 保存已验证请求/回答、来源 Turn、展示锚点；提交成功后才向 Provider 交付。旧格式化响应只作为只读历史事实，不能重放为许可。
- Delegation 保存创建/消息/停止/结果的稳定身份与投递依据。消息与结果正文只作为尚未结清的目标交付内容存在；只有实际进入目标 Turn 输入（已协商运行输入交付或合法后续 Turn 接纳）才绑定该 Turn，目录列举、正文读取与等待返回均不领取。已知结清后清理，结果未知保持原绑定且禁止自动重放。子正文按 Agent 历史读取。
- 子任务的原始任务定义与实际选择、SDable IntentPromptSnapshot 的生效指令/版本属于执行治理依据，继续独立保存；普通后续聊天、已结清消息或结果不得转塞到这些字段。它们不是供 Agent 恢复使用的 Transcript 副本。
- 队列以原始提交摘要判重；仅未决输入保留精确正文与图片，明确结清或移除后清理。摘要计算保持原请求语义，不受 Host 后注入材料影响。
现有同项目 Action/Session 回执共同事务保持；不扩大为通用事件框架。

## Host
Host 按 SDable Session 持有唯一普通正文缓存，绑定 Provider Session ID、可信工作区和连接代次。2026-11-05 起，重叠读取设计与 [公共读取契约 Change](../unify-agent-history-read-contract/design.md) 的 Proposed 方案同步：分页按实际原生范围验证并发布窗口，明确完整回放在 load 成功且完整验证后原子发布；不从分页失败切换 load。同 Session 同范围读取合并，其余冲突串行，失败不能污染另一会话或创建替代会话。在 load 前注册通知接收，响应与通知按同一路径有序结清；既有 parser 复用 assistant/tool/plan 与 replay 用户分段。各 Provider 身份由所属适配器映射，无可靠关联时不得按位置猜测本地 Turn。

浏览已有绑定会话可准备已配置 Agent 并只读恢复，允许 Archived/terminal 的历史读取；浏览 Draft 不创建 Provider Session。Session 历史读取独立于所属 Change 的当前阶段与执行工作区存续，继续传入原 Provider Session ID 与原工作区地址；Host 移除目录存在性前置检查，沿用现有 ACP 恢复、错误处理和重试链路。load 期间禁用执行 handler/自动许可登记，Permission/MCP 请求不能启动业务。成功获得 Provider ID 后、prompt 发出前持久化路由；失败阻止派发。页面切换取消本次投影，连接继续由现有终止/容量生命周期管理。

ACP new/load/resume 继续传入当前 MCP 服务配置。工具发现与执行准入分离：恢复期间的 `tools/list` 读取所属 Session 已注册目录，但 `tools/call` 仍受历史 guard 拒绝。stdio MCP 服务不保存初始化目录副本，每次查询读取 Host 当前目录，工具面变化沿用标准 `tools/list_changed` 通知。问题清单、协议来源与实际验证见 [MCP 恢复修复记录](mcp-recovery-fix.md)。

保持一个 UI 读取入口 `list_agent_events`，改为异步，返回：
```ts
type AgentEventPage = {
  messages: SessionEvent[]; // sequence 仅为 Host 投影中的显示顺序
  beforeCursor: string | null; hasMore: boolean;
  historySnapshotGeneration: number; // 既有历史读取窗口/快照的代次
  history: {kind:"loaded"|"notStarted"|"resumeOnly"}
    | {kind:"unavailable"; reason:string; retryable:boolean};
  governanceEvents: SessionEvent[];
  governanceReadThroughSequence: number | null;
  currentDefinitionProposalEventId: string | null;
  recoverableDefinitionTurnIds: string[];
};
```
历史游标绑定缓存代次；同代分页合并，新代快照替换旧 replay，仅保留读取期间真实到达且 Provider/工作区相符的 live delta。只有治理读取位置可交给 Core mark_read。失败重试通过 retryHistory=true 显式触发，后台刷新不循环启动连接。当前真实流/已知本轮结果保留于同一缓存；不因 load 失败把已观测流伪装成完整恢复。

### 冷恢复权限来源

本节记录实现方式；行为权威已转交 [agent-conversation Current](../../specs/agent-conversation/spec.md) 的「Session 历史冷恢复沿用最后一个持久 Turn 的权限」。本 Change 的其余历史治理差量继续 Proposed。

SessionController 在既有历史读取与 Turn 互斥边界内，从 Core Store 读取该 Session 最后一个已持久化 Turn 的 permission_mode，按 started_at_ms、Turn ID 排序，不筛选结果状态。复用 AgentPermissionMode 的既有序列化解析，将该值传给 runtime/ACP Host；ACP Host 仅在没有进程内 Session 记录时使用它。缺少 Turn 或最后一个 Turn 没有权限字段时保留 requestApproval。Core 锁在启动 Provider 之前释放，不新增缓存、数据库字段或迁移。

历史与续聊权限一致时复用原连接；新 Turn 的权限快照仍控制真实权限切换。原 Provider ID、原工作区、被动回放、失败与显式重试继续走现有路径。此修复不改变 normal close、进程所有权或 Claude 关闭语义。

## 界面
复用现有时间线、工具、问答和 compaction 组件；明确加载中、无历史可继续、不可用与重试。必要业务材料在 Agent 历史缺失时仍可读，操作继续受原授权约束；无可靠 anchor 时保留独立读取入口，不猜位置。后续展示按 compact-conversation-governance 分类：隐藏纯协调封装，保留所属对象的必要诊断，子会话使用紧凑入口。Provider 回放的 Definition 文本不直接变成可确认权威。分页和 Session 切换拒绝旧代次结果。子详情仍只读。

## 数据演进
新 Project 布局和 Session 语义版本显式递增，保留已冻结旧步骤/checksum。维护执行器提取旧治理事实、未决输入和目录，生成当前库并核对身份/摘要/约束；普通正文只留原备份，不转入新库。未知格式、无法配对的治理事实或丢失确认依据拒绝发布。不存在普通运行兼容读取或 Transcript fallback。

旧 Project layout 1 的执行器原字节与95个 schema object 来源冻结于集成提交；新增 layout 2 与 Session 17 步骤。已完成旧计划继续可验；未完成且目标仍为旧布局的计划拒绝由新执行器冒充完成，保留原现场供原版本收束。

兼容性清单将已退役的布局 v1 转换放入 historicalSteps，保留其原身份及校验值供完成回执验证；steps 只列当前执行器可执行的确定路径。新 split→2 与 1→2 转换均有独立身份，发布门禁仍拒绝当前执行链歧义、缺失、循环以及历史步骤改写。

Session 17 新步骤的校验覆盖来源准入、旧快照解码、治理归属证明、目标事实写入及 SQL，不只覆盖入口文件。该步骤尚未发布；首次发布前须冻结此闭包及其格式依赖。以后读取/转换行为若需改变，应发布新步骤，不能在相同 step/checksum 身份下就地修改。

## 原生纠正能力的实际边界

删除本地 Transcript recovery 与 session/new 替换恢复后，原有 Codex durable correction 声明缺少原生实现：热连接会拒绝重建，冷连接原分支却可能把 fork 请求当作普通续聊。当前先关闭该能力投影，并在 ACP 接纳入口统一拒绝未实现的纠正请求；不以本地展示缓存的工具缺失证明可安全改写历史，不新增 Session 字段。只有今后接通并验证真实原生纠正协议，才可重新声明该能力。

恢复编辑还必须提供可证明的工具副作用判定。Core 轻量锚点本身不声称保存普通工具输出，也不能仅由 action_execution_id 为空推断没有工具副作用；在该证明闭环建立前保持入口关闭。

## 历史治理载荷的来源语义核对（2026-09-27）

本次缺陷表明，精确 schema 准入不能代替持久 payload 语义清点。旧 Session 升级链保留了不同 Host 版本写入的合法交互形态；到达 Session 16 不代表所有记录都有最新版展示字段。

| 已核对的原生产者 | 持久化形态 | 转换依据 |
| --- | --- | --- |
| `6e120fbbf^` 的 `capabilities/interaction.rs` | `payload.history` 直接成为 content，Parts 为空，没有保存类型 | 保留完整原文为 LegacyRendered；类型使用中性的交互标记 |
| `6e120fbbf` 的同一写入入口 | content 保存预定义标题，回答位于 Part | 按已知标题和原 Part 保存历史事实 |
| `f37283613` 的同一写入入口 | 有 Assistant Part 时才写 assistantEventId/afterPartId | 可选展示位置保持可选，不能充当必填业务身份 |
| `5d03abd82` 至所有权转换前的同一入口 | 可附带 questionAnswers 配对 | 保留已有配对，不从历史文本重新解析问题类型 |

以上生产者均以 `input:<完整 Turn ID>:<计数器>` 生成请求身份。离线转换在该协议边界证明已有 Turn 与 Session 归属，并交叉核验已有展示锚点。无法证明或依据冲突时拒绝。历史正文不重放为 Provider 输入或许可；正常业务不增加旧格式读取路径。

修复扩展当前尚未冻结发布的转换步骤，checksum 随真实转换闭包变化。已存在的未完成计划仍绑定旧 checksum；不能改写旧回执、固定旧 checksum 或放宽校验使其续做。既有现场的恢复需单独确定和验证，转换代码通过不等于该计划已恢复。

Review 历史还跨越了 `f314b2f3b` 的 `contract` → `description` 替换，两种载荷均写为 version 1；当年的 Authority 转换没有改写 Session 内的历史 Review。当前离线解码器显式接纳两种严格字段结构，在目标校验前映射旧意图字段；运行时只保留当前结构。两者复用同一围栏提取和严格文档解析，未知字段、重复/冲突字段、未来版本均拒绝。不会递归替换文档中的文字，也不从 Agent 文本补造 Human 确认。

## 当前阻塞与过程活动的展示边界（2026-09-30）

用户确定的分类准则：显著反馈应说明当前工作为何停住，以及接下来可以做什么。单次工具失败、Agent 自行处理中的失败、历史缺少活动终态不自动产生用户需要处理的事项。

有界排查归集为同一展示根因：

| 现象与触发 | 证据与原因 | 责任边界与关联路径 |
| --- | --- | --- |
| 实时或重载出现大量未完成标签 | ACP failed 与回放未闭合 Part 都是 incomplete；Activity 将其直接渲染为异常 | 共享活动行、分组、压缩与自动审批标题 |
| 工具成功但整组仍异常或不折叠 | 分组与 SDK message 用任意 Part incomplete 推导错误 | projectEvent、AssistantThread、Provider 封面策略 |
| 空思考占位及失败详情抢占正文 | incomplete 强制保留空 Reasoning、Plan 默认展开失败 | 共享可见性、AssistantPlanActivity |
| 真实阻塞必须独立保留 | Core Turn error、Host pending interaction、Core queue pause 和关联执行 blocker 已有生产者与表面 | 复用 ProjectEntry / SubagentDetail、AgentInteraction、SessionMessageQueue、ActionExecutionCard |

成熟方案比较：2026-09-30 核对 [Zed 工具行实现](https://github.com/zed-industries/zed/blob/main/crates/agent_ui/src/conversation_view/thread_view.rs)。其 Failed / Rejected / Canceled 分支绘制小型异常图标，没有先判定是否仍阻塞任务。SDable 采用用户确认的当前阻塞准则，复用自身已有 Core/Host 投影；不将该准则宣称为 Zed 的既有行为。此比较仅为源码证据。

最小实现只改变展示分类：保留 Provider Part 身份、状态、内容和诊断，移除仅由 incomplete 派生的活动异常标签、默认展开与 SDK 消息失败语义。SDK 合成活动结果仅表示展示记录结算并携带原始 group status；同组仍有当前 running Part 时不产生结果，不能由旧失败提前结束 SDK 流式投影。共用已有活动可见性判断；有诊断的空正文思考仍可展开，无任何材料的非当前占位不创建条目。压缩未确认完成时使用中性类别标题，不能补造成功。过程折叠仍要求已观察的 finalAnswer 与匹配 Turn；明确失败、中断、未知 Turn 及独立治理内容的现有保护不变。

不新增阻塞枚举、恢复关系、数据库字段、重试机制或 Agent 必填参数；不以继续输出证明旧错误已经恢复。当前阻塞仍由现有 Turn 终态、错误、交互、队列和执行入口承担，按原有身份与恢复方式消费。明确中断仅投影当前 Session 最新持久 Turn 的 terminal / interrupted outcome；结果未知继续显示其原始诊断，不能混同于明确中断。实现先收敛共享展示，再适配 Plan/SDK 与测试；文件按 Spec、前端、契约及浏览器测试、真实 Agent 测试划分所有权，集成时独立复核。

验证须覆盖失败后继续、成功对照、重载无终态、空思考有无诊断、Plan 和压缩、当前运行反馈，以及真实 Turn 失败/未知、交互、队列与执行 blocker 的可达性。源码及浏览器 fixture 不替代真实 Provider 或安装版 Tauri；实际执行与未验证边界在 verification.md 单独记录。

## 展示规则部分推广（2026-09-30）

用户确认标签展示后，本节的活动标记、封面、Plan 和过程折叠规则已独立推广到 Current；见推广核对。该局部成立不推广本 Change 的正文所有权、历史执行边界或存储转换。剩余混合 Requirement 保留完整继承 Scenario，以免后续 MODIFIED 覆盖本次已成立的展示行为。
