# Scenario coverage

| Requirement / Scenario | 验证入口 |
| --- | --- |
| 共享时间栏按 Turn 身份定位 | `NativeTurnTime.browser.vitest.test.tsx` 覆盖普通输入、手动命令、自动推进与委派共享同一间距，以及仅有输出的历史窗口、运行状态与原生时间优先；`AssistantThreadWindow.browser.vitest.test.tsx` 覆盖普通输入与 Steering |
| 乐观输入在写入会话记录后原位变色 | `AssistantThread.browser.vitest.test.tsx` 在明暗主题覆盖队列接纳与 Transcript 序号，`AssistantThreadWindow.browser.vitest.test.tsx` 覆盖同轮 Steering 分别写入，`ProjectEntryChatContent.idle.browser.vitest.test.tsx` 覆盖 Draft 普通及预设首条跨建会接管、保留展开状态和正式历史到达。 |
| 原生时间缺失时按接纳与结算展示（时间 block 与底部操作栏省略品牌前缀）；保留可验证原生时间 | `NativeTurnTime.browser.vitest.test.tsx`、`nativeTurnTime.vitest.test.ts`、`AssistantThreadWindow.browser.vitest.test.tsx` |
| 复制等待关联 Turn 终态 | `AssistantThreadWindow.browser.vitest.test.tsx` 验证同轮分段在结算前隐藏复制、结算后每段显示、后续输出不撤下旧入口，并读取所属完整正文 |
| 起始输入与输出分隔线保持阅读间距 | `AssistantThreadWindow.browser.vitest.test.tsx` |
| 正常执行尚未到达正文；不提供轮次刷新 | `ProjectEntryChatContent.idle.browser.vitest.test.tsx`、`AssistantThread.browser.vitest.test.tsx` |
| 空闲发送与 Draft 首条立即进入时间线；发布时在时间线末尾建立一次 | `AssistantThread.browser.vitest.test.tsx`、`ProjectEntryChatContent.idle.browser.vitest.test.tsx` |
| A normal or governed Turn is sent；Framed input survives restart and chunked replay；A claimed frame is damaged or cannot be verified | Rust `split_text_round_trips_the_observed_provider_boundaries`、`split_text_preserves_literals_and_fails_closed_at_an_incomplete_body`、`confirmed_running_operation_assembles_input_without_old_discussion_body` 及既有 v1 回放测试 |
| A Provider has no verified native context channel | OpenCode 已有兼容补充块和正文的原生发送及冷读探针，见 `verification.md`。待核对图片同批发送、Sdable Host 重开的 Core 锚点投影及派发失败与恢复。 |
| 受支持的原生时间进入共享投影；当前 ACP 连接不提供原生时间 | `claude_native_observation`、`codex_native_facts`、`AssistantThreadWindow.browser.vitest.test.tsx` 与真实协议探测 |
| 运行中空输入与非空输入互斥 | `ProjectEntryChatContent.idle.browser.vitest.test.tsx` |

新增的原生映射 Scenario 覆盖计划如下，尚无完整实现覆盖。

| Scenario | 所需验证 |
| --- | --- |
| 原生映射分离指令、上下文和正文 | 对计划切换的连接观察主回答请求的指令和上下文、原生用户正文、纯图片和预设输入。 |
| 同一会话的下一轮需要更新指令 | 保持会话意图固定，保存同一意图的 Prompt 或切换语言后，在同一原生会话发送新输入。观察新提交的主回答请求使用最新值，已入队的输入保留原快照，Codex 建会和恢复的固定指令相同。Claude Code 0.79.0 的合成模型探针已观察到同一会话的第二轮收到更新值，并仍能读到第一轮补充内容。 |
| 已启用的原生上下文入口无法交付 | 注入入口缺失、身份不符和交付结果未知，验证现有失败语义与显式恢复，确认未静默再次派发。 |
| 受管连接验收同步指令 Hook | `turn-instructions.vitest.test.ts` 覆盖兼容帧字段保留、合并 Hook 输入的身份匹配、重复回调、取消和输出上限。另用原生验收构建核对 Codex 2.6.0 和 Claude Code 0.106.0 建会、重开和 Hook 缺失，确认指令进入首答，身份和数据继续经兼容帧重开，普通构建仍走现有映射。 |
| 原生输入跨重开恢复 | 真实 Provider 发送后重启 Host、重新读取相同会话，验证两条相同正文和外部输入不会冒认 Core 锚点；同时检查预设、图片和旧文本帧。 |
| 普通原生输入按 Sdable 结构展示 | 用真实连接发送并重开，核对原生用户块与 Sdable `SessionEvent`；验证中文界面的 `continue`、英文界面的 `继续`、形似标记的用户原文、纯图片及同名预设。实时与历史使用同一结构展示；重开只返回正文和附件时仍能阅读，未关联的外部普通消息不获得 Sdable 来源。 |
