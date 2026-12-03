# 问题归集与统一边界

| 根因组 | 现象与触发 | 证据与 owner | 统一修法 |
| --- | --- | --- | --- |
| 状态同步重复工作 | 运行时即使没有状态变化仍重读并提交新对象 | useAgentSessionRuntime 的 100ms 定时读取及相同 revision 写入 | Session Store 成功提交后通知；前端订阅后取快照，按原 Turn revision 合并 |
| 内容更新粒度过大 | 新片段携带当前 Turn 全部正文和 parts | visible_turn_delta 克隆 AgentTurnSnapshot；HistoryCache 同样替换全部 parts | HistoryCache 是唯一 live 内容 owner，生成有版本的 Part 更新和追加文字，同时提供同版本快照 |
| 渲染影响扩散 | 无变化历史反复转换；折叠内容解析；计时更新整个 Thread | presentationByEventId 改变 convertMessage 身份；Activity/Commentary 常驻 children | 缓存逐消息投影与转换，隔离计时，按披露状态挂载详情 |

## 成熟方案与适用约束

参照 [Codex App Server](https://learn.chatgpt.com/docs/app-server) 的 server-initiated Turn/Item lifecycle、`item/agentMessage/delta` 和最终权威条目。SDable 已使用统一 ACP Host，不能为 Codex 再建一条原生协议旁路；在现有归一化与 Tauri 边界复制其执行语义。Core 决定 Turn 状态，Host 只发布已经提交的事实。

[assistant-ui ExternalStore](https://www.assistant-ui.com/docs/runtimes/custom/external-store) 以稳定消息对象和转换函数缓存转换；本仓库安装版本也确认转换函数变化会清空缓存。投影与转换保持同一消息所有权，不能用陈旧闭包获得表面稳定而丢失状态变化。

## 最小恢复模型

- Core 状态沿用 Turn revision。订阅完成后读取当前 Session，通知和迟到快照只向前合并。应用重新可见、切换 Session 和显式刷新读取当前事实，无后台高频轮询。
- 正文版本仅存在 Host 历史缓存及其输出；消息增量带 Session、事件、快照代次、前后版本、顺序、变化 Part 和最终 Part 数量。文字前缀延续发送追加内容，替换/截短与状态变化保留精确信息。
- 历史页面在同一缓存锁下返回消息及版本。客户端先接收通知再读取页面，暂存读取期间的更新，按页面版本重放尚未包含的增量；重复/旧数据不回退，缺口补读，错误沿既有历史诊断呈现。
- Provider Turn 最终输出与 Part 的完成状态先进入 Host 缓存，再提交 Core terminal 事实。前端收到 terminal 后读取最终页面；末次文字增量不承担完成判定，也不推断 Part 的最终状态。
- 本地展示缓存不是权威：切换路由/代次时清理；最终内容来自 Host 缓存/Agent 历史，Turn 完成来自 Core，禁止通过正文结束推断。

## 施工顺序与验证

先收敛提交通知和内容投影合约，再适配前端消费与恢复，最后收敛消息/Part 渲染。测试覆盖成功、失败提交、取消/异常收尾、增量重复/缺口、读取竞态、会话隔离、长历史工作量与披露恢复。OpenSpec、Scenario coverage、相称的 Host/前端检查及真实 Agent 路径分别记录，fixture 不冒称原生 App 或真实 Provider 证据。

## 2026-11-25 流式输出触发原生事实回读

Host 的 `update_stream` 使用累计 Turn 快照中是否存在具备原生身份的活动来决定是否访问 Session 存储。首个活动之后，每段正文都可能重读 SQLite、复制会话状态并重新比较原生事实。现场 5 秒调用栈在输出线程命中 `update_stream`、Session 读取和 SQLite，主进程单次 CPU 采样为 98.5%。

T3 Code 的 ACP adapter 按本次通知类型推进配置与模式计数，Zed 按 SessionUpdate 变体将文本交给消息、将工具更新交给原工具。Sdable 采用同一条约束：ACP 归一化同时产出本次内容变化和持久事实变化，两者可以随同一通知抵达。只有事实变化才在发布前进入 Session owner 的既有事务。首次获得可验证的活动分类、晚到身份、已绑定的 Provider Turn 时间和新工具归属均沿原路径提交。终态仍按完整的最终事实结算。没有引入节流时间窗或新的持久字段。[T3 Code ACP adapter](https://github.com/pingdotgg/t3code/blob/283de2e4d486fe560e230fa1def7697f39d455ee/packages/provider-acp/src/server/AcpSessionRuntime.ts#L1783-L1793) · [Zed ACP thread](https://github.com/zed-industries/zed/blob/main/crates/acp_thread/src/acp_thread.rs#L4875-L4906)
