# Scenario coverage

状态：实施中。下表逐一对应本 Change 的 25 个 Proposed Scenario；owner 是实施位置或验证边界。真实执行结果另记于 [verification](verification.md)。

| Capability | Requirement | Scenario | 验证 owner / 入口 | 最小证明与状态 |
| --- | --- | --- | --- | --- |
| agent-conversation | 公共历史分页契约从共同语义提炼 | Codex 与 Claude Code 映射各自原生锚点 | 共享契约 + Codex/CC 连接器邻近测试 | 部分实现：公共 v2 契约与 Codex 原生锚点测试通过；Claude 当前完整回放保留 message/tool identity；两家真实 Agent 重启回读待执行。 |
| agent-conversation | 公共历史分页契约从共同语义提炼 | 分页消息缺少可选精确关联 | Provider 映射 + input_replay 邻近测试 | 部分实现：公共页允许 update 缺少 Codex Turn/item sidecar；真实 Claude 分页映射待上游交付。 |
| agent-conversation | 公共历史分页契约从共同语义提炼 | 原生续读位置与展示游标保持责任边界 | HistoryCache/page/native_pages 邻近测试 | 受控实现通过：不透明原生 cursor、本地展示 cursor、跨绑定和代次拒绝均有邻近测试；四家真实 Provider 待执行。 |
| agent-conversation | 公共历史分页契约从共同语义提炼 | 数据追加或压缩使续读范围失效 | 各分页连接器 + HistoryCache 邻近测试 | 待实施/执行：真实追加/压缩导致范围失效时保留内容并显式重试；无重复、遗漏假成功。 |
| agent-conversation | 公共历史分页契约从共同语义提炼 | 重启后重新向原 Agent 读取 | session_controller/history + 四 Provider native/live | 待实施/执行：重启清理内存后从原绑定读取；无本地 Transcript 与替代会话。 |
| agent-conversation | 原生对话事实沿同一身份传递 | 实时输出后重新读取历史 | 实时 Provider 生产者 + 历史消费测试 | 待实施/执行：同一原生消息、工具及真实关联实时/回读一致，部分页不冒称完整。 |
| agent-conversation | 原生对话事实沿同一身份传递 | 重载包含同轮追加输入的对话 | input_replay、HistoryCache、AssistantThread 浏览器验证 | 对照实时与冷读的输入和正文顺序、Part 与 Core Turn 身份、状态、用时和末段操作；真实 Agent 证据单独记录。 |
| agent-conversation | 原生对话事实沿同一身份传递 | 原生数据缺少必要关联 | native_facts/input_replay + 治理展示调用方 | 待实施/执行：缺失身份保持未知，合法发送与治理可读；不执行正文扫描定位。 |
| agent-conversation | 原生对话事实沿同一身份传递 | 消息分页不授予精确 Turn 刷新 | history/exact_turn + 子会话/轮次刷新调用方 | 受控实现通过：精确 Turn 只在独立能力与终端原生绑定时开放，失败不触发整会话 load；真实子会话/页面调用待执行。 |
| agent-conversation | 原生历史按请求范围读取 | Codex 原生分页与精确 Turn 阅读 | Codex 连接器 + history/exact_turn + native/live | 受控实现通过：连接器单页/精确 Turn、Host 窗口和 in-flight 合并测试通过；真实 Codex native/live 待执行。 |
| agent-conversation | 原生历史按请求范围读取 | Codex 原包明确完整回放 | ACP 回放及 HistoryCache 受控测试 | 检查成功后发布及失败保留；声明支持完整回放的真实原包仍需独立验证。 |
| agent-conversation | 原生历史按请求范围读取 | 未接通的 Provider 不建立兼容回退 | Host 历史命令 + Provider 能力测试 | 受控实现通过：模式由声明与适配策略选择，分页失败无 load 回退；真实 Provider 失败路径待执行。 |
| agent-conversation | 原生历史按请求范围读取 | Claude Code 分页取得有界消息窗口 | CC 上游接口 + 实际 SDK/客户端/制品 + native/live | 待实施/执行：证明真实有界 I/O、最新窗口和连续分页、稳定消息/工具身份；未交付保持未完成。 |
| agent-conversation | 原生历史按请求范围读取 | Claude Code 当前官方完整回放 | 共享 Host 回放 + Claude 官方连接器邻近测试 + native/live | 已实现受控测试：`loadSession` 在响应前收集 update，成功后投影发布，失败保留原绑定；真实 Claude Agent 初读/重试/长历史仍待执行。 |
| agent-conversation | 原生历史按请求范围读取 | OpenCode 与 Cursor 明确完整回放 | OpenCode/Cursor 真实 ACP + 命令/页面调用方 | 待实施/执行：两家分别完整回放、成功后发布、有界展示；Prompt/Turn/许可/工具执行计数无增加。 |
| agent-conversation | 原生历史按请求范围读取 | 分页失败不降级完整回放 | Host 命令 + 连接器错误契约测试 | 待实施/执行：分页缺能力/失败/失效均无 load 或其他旁路；主错误身份跨边界保持。 |
| agent-conversation | 原生历史按请求范围读取 | 完整回放中断后显式重试 | acp_history/request_lifecycle + HistoryReadLease + native/live | 待实施/执行：失败/中断无部分发布，真实读取未结清仍互斥；显式原身份重试，普通刷新不重读。 |
| agent-conversation | 原生历史按请求范围读取 | 分页与完整回放共享实时及代次隔离 | HistoryCache + 前端历史/子会话浏览器测试 | 待实施/执行：live 与旧页交错、切换、重试、同会话并发及跨会话隔离；治理状态不受正文影响。 |
| agent-conversation | 对话替换不保留旧运行旁路 | 旧配置或缺失数据不能重新激活旧实现 | 实际 Host/连接器装配 + 旧入口零残留检查 | 受控实现通过：旧 v1 只保留负向测试，不再授权生产读取；正式装配与真实材料保留待执行。 |
| agent-conversation | 对话替换不保留旧运行旁路 | 已登记持久来源转换失败 | storage-compatibility 既有所属步骤证据 | 待实施/执行：本轮无持久变更，继承原行为；如实施触及持久 payload，先补 delta/版本与实际逐段测试。 |
| agent-connection | 历史读取模式按当前能力协商并隔离授权 | 声明与已实现契约共同决定读取模式 | ACP 初始化真实生产者 + 模式选择消费测试 | 受控实现通过：Codex Host 宣告完整 v2 契约，连接器拒绝旧版/残缺少项，Claude 模式由 `loadSession` 与 Provider 策略共同选择；Codex 构建须通过制品 ACP 标准输入输出测试 `quality/checks/verify-codex-history-wire.ts`：初始化声明的方法必须实际路由到原生分页处理器并返回带续读边界的正文；真实四 Provider 全链路另行验证。 |
| agent-connection | 历史读取模式按当前能力协商并隔离授权 | 分页能力缺失不影响独立会话能力 | Host 命令 + 共享会话/治理调用方 | 待实施/执行：分页未接通不关闭独立成立的消息、恢复和治理；错误指明真正缺失能力。 |
| agent-connection | 历史读取模式按当前能力协商并隔离授权 | 仅 resume 不冒称历史可读 | 标准 ACP resume-only peer + 实际页面 | 待实施/执行：只可续聊无历史明确呈现，不伪造完整空会话与替代恢复。 |
| agent-connection | 历史读取模式按当前能力协商并隔离授权 | 连接或后端替换使旧续读位置失效 | ACP transport/session owner 邻近测试 | 固定能力沿 Agent 初始化清单读取；关闭、重连、后端替换不得沿用旧游标或重放输入。 |
| agent-connection | 历史读取模式按当前能力协商并隔离授权 | 连接器交付未完成不宣称分页支持 | 既有 Connector 安装/目录与 release 验证 owner | 待实施/执行：实际原包版本、来源、完整性与 ACP 握手分别留证；文档、fixture、本地补丁不算交付。 |

## Baseline and Evidence

- 三个 MODIFIED Requirement 继承全部 6 个 Current Scenario，修改部分按新语义重新证明；其余新增范围仅为 Proposed，不改 Current Catalog 绑定，也不刷新已发布摘要。
- 共享 Host 契约和四家连接器分别留证；一家的通过不能替代另一家。真实 Agent、原生 App 展示和精确制品交付独立记录，fixture/源码核对不代替它们。
- 单元测试贴近被测 owner，Rust 独立文件首行使用 `#![cfg(test)]` 并由 owner 的 `#[cfg(test)] mod tests` 发现；集成/native/live 与共享 fixtures/reports 留在 quality，复用现有 Catalog/Runner。
- 产品测试只保留证明上述 Scenario 的最小集合；类型检查、构建、OpenSpec 和 Catalog 结构检查是基础证据，不冒充产品行为通过。
- Scenario 表与 delta 精确一一对应；MODIFIED Scenario 无丢失。实现、真实 Agent、原生 App 和正式交付分别留证。
