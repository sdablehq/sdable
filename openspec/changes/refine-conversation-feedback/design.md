# 根因清单与责任边界

## 有界排查

| 问题组 | 现象与触发 | 原因或待验证假设 | 责任边界与关联路径 |
| --- | --- | --- | --- |
| 重复进度 | 灰色步骤图与确认清单重复，完成文字额外显示 | ExecutionContent 同时绘制 StepGraph 和步骤 ol；完成文案在步骤及卡片标题重复 | actions 共享内容；保留 executionGraph 的验证与 blocked 投影 |
| 面板轮廓 | 待回答面板无完整外框 | questions 变体和输入区容器分别将 border/radius 清零 | UserInputPanel / InteractionPanel |
| 回答标题 | 独立治理流额外显示“你的决定” | AgentHistoryStatus 无条件为每个事件显示标题，配对事实本身正确 | 复用用户气泡与 UserMessageQuestionAnswers，继续说明顺序未知 |
| 恢复治理记录错位置顶 | 正常正文被整块治理记录推到后方，视觉上像首轮缺失 | Host 重编号恢复助手身份，使已存问答锚点失配；UI 将全部独立治理记录置于正文之前 | input_replay → HistoryCache → 治理展示分流 → interactionTimeline |
| 独立的历史读取竞态 | 受控交错中先到回执使 pending 完整历史失效 | 幂等 stored_turn_result 可返回未回放缓存，旧 applyPage 使完整读取失效；不再将它归因为原现场 | useAgentHistory 请求接纳边界 |

## 已观察事实

Human 最终确认原现场是额外治理内容出现在顶端，视觉上像首轮正文缺失。原生完整滚动核验也显示顶端问答、Definition 与确认之后，两轮普通正文均在。只读 Session/Turn 核验显示两轮 completed，Provider 绑定存在；精确 Provider 文件及实际 app-server 读取保留首轮 7 条 commentary 和 1 条 final、次轮 1 条 commentary 和 1 条 final。原 Part 身份与首轮两次问答锚点精确匹配；被 Host 重编号的助手事件身份与 UI 顶部独立治理布局共同导致位置失真。

独立治理事实不能通过正文相似性推断 Provider 顺序或 Human 授权。问答摆放修正不等于原始输出持久化修复；未命中的 ACP 分页假说不得作为原因。

## 最小修法与复用

进度保留唯一共享列表、真实状态图标、辅助技术状态、实际依赖详情、失败、等待、输出与耗时。问题面板使用现有主题 token、圆角和键盘语义；选项编号仅为视觉标记，radio 继续承担选择语义。回答按已验证配对事实显示弱化单行问题与完整答案，取消与缺失 metadata 仍逐字可读。业务操作沿用 Host/Core。

Human 的 Codex 截图作为已回答、未回答两态的参考，不复制没有生产能力的语音按钮。根因未证实时只增加可执行复现，不加入猜测性生产兜底或长期日志。

## 文件所有权与证据

进度组拥有共享执行内容及测试；交互组拥有问题面板、历史回答外观及测试；历史组拥有经证实的读取边界及独立异步回归。协调者负责 OpenSpec、统一验证和 Git commit。共享规则先协调。

浏览器夹具证明组件与样式在受控输入下的行为；Provider 只读证明目标历史存在；原生修复前观察只证明现象。不得从这些结果推断修复后安装版 Tauri、真实 Agent 新 Turn 或 Human Accept。

## 已确认的刷新竞态

useAgentHistory.applyPage 每次接纳命令回执都增加请求 generation，导致尚在等待的 readLatest 在返回时无条件丢弃。幂等 stored_turn_result 可从当前进程的未回放缓存投影治理记录；当该结果先于完整 Provider 回放被界面接纳，普通正文无法出现，直到切换 Session 重新加载。修复在共同的前端历史结果接纳边界收敛：区分请求归属、Provider 路由、snapshot 代次与同代次内容更新，不用 UI 文案或普通文本猜测历史完整性。这是受控交错确认的独立缺陷；用户已经澄清原现场是治理记录错位置顶，不能再将此竞态写成原现场根因。

## 恢复定位的成熟方案比较与边界

2026-09-29 核对 Zed 官方提交 `bd747337d7be138834e20972b9e203c7b239cc47`：`agent_servers/acp.rs` 的 `open_or_create_session` 在发起 load 前登记线程、复用并发读取；`acp_thread.rs` 依回放顺序维护记录，工具授权通过 toolCallId 关联。其 `MessageIdentity` 明确区分 v1 Legacy 分片身份与 v2 Keyed 全局更新身份，因此不能把任意旧消息 ID 宣称为全局恢复关联，也不能推断 Provider Turn。

来源：
- https://agentclientprotocol.com/protocol/v1/session-setup
- https://agentclientprotocol.com/protocol/v1/tool-calls
- https://github.com/zed-industries/zed/blob/bd747337d7be138834e20972b9e203c7b239cc47/crates/acp_thread/src/acp_thread.rs#L310
- https://github.com/zed-industries/zed/blob/bd747337d7be138834e20972b9e203c7b239cc47/crates/agent_servers/src/acp.rs#L1085

SDable 的持久治理事实与 Provider 正文分属不同权威，Zed 的工具授权关联不能直接等价为 Core Definition 确认。最小适配复用现有 InteractionResponseFact 中生产时保存的 assistantEventId/afterPartId、Core Turn/anchor 和 ProjectedHistory 验证集合，不新增持久字段、正文副本或 bindings 协议。默认生成的 Part ID、重复和冲突匹配不能证明位置；framed 用户输入不能证明随后助手属于同一 Core Turn。验证集合应在完整快照中形成，然后再分页。

展示分流复用 interactionTimeline：已验证身份的回答在原 Part 后出现；同身份且完整材料精确相同的 Definition 和已验证确认不再复制。Review 缺失或不同、位置未知和尚未到达的早页记录在末尾默认折叠的独立入口保持可读。普通工具真实返回的材料不参与治理副本删除。失败、retry、跨 Session 与分页必须一起验证。

本批文件所有权：历史 Agent 负责 input_replay、HistoryCache 及邻近 Rust 测试；交互 Agent 负责共享治理展示投影、历史状态/独立入口、主会话及子详情接线和 UI 验证；协调者负责 Spec、coverage、真实历史核验、统一验证与 commit。
