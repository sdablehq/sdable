# Scenario coverage

| Scenario | Verification |
| --- | --- |
| WorkRound 观察已确认的材料修订 | 隔离 Host 探针 `--work-round-definition-revisions` 使用受控 ACP worker 证明两次采纳时仍为同一轮和同一 Turn，worker 释放后 Coordinator 消费两次确认并以最终材料开下一轮。Host 控制测试覆盖人工暂停保持。完整桌面 UI 和真实 Agent 路径待验证。 |
| A worker reports an actionable Human decision | Host `stage-tool-admission-probe --blocker-guidance` 检查 Agent 实际读取的工具描述、三个字段的职责和完整示例，通过现有 Core 输入校验，并确认示例包含分段背景、分行选项、各自后果和自然语言答复。既有真实 Codex worker 通过工具一次提交两项，原 tool call 和两条 WorkRound 持久记录已回读。 |
| Multiple independent Human actions are required / Invalid blocker submission | Core 验证独立记录、报告输入约束、稳定顺序和原轮次归属。 |
| Human resolves a structured blocker report / 决议保存与 Session 解耦 | Core 验证逐项决议、幂等重放与冲突拒绝。SQLite trace 首次决定 7 条、同命令重放 4 条，未读取 Session、Turn 或普通 interaction。该读数覆盖同步事务。 |
| 部分决定与全部决定 | Core 验证部分决议后仍阻塞、最后一项清空待决投影；浏览器验证保留原事项及已提交的答复。 |
| 停止暂停与重启后的决定恢复 / 人工答复后正常结算 / 重复 Ready 复核继续停止 | 保留 WorkRound 决议观察与普通 WorkRound 结算合约。旧 Session 误停恢复入口已删除。独立重启与漏通知仍须补充运行证据。 |
| 从 Change 摘要直接查看待处理事项 | Core 验证 Board、Rail 同源的待决数量、首项顺序和轮次隔离。`ChangeBoard.columnStatus.browser.vitest.test.tsx` 和 `ProjectSessionRail.workRound.browser.vitest.test.tsx` 覆盖长标题仅在悬停和辅助技术中提供、可见状态短文案、待决数量、并存活动和首项导航。 |
| 部分答复后摘要更新并保留原事项 / 当前 WorkRound 专用 blocker | 浏览器验证上下文展开、已保存答复和忽略状态，以及未处理事项继续可操作。 |
| 在运行页处理当前 WorkRound blocker / 来源 Session 只在报告位置展示阻塞 pill | 浏览器验证 Change 卡片的焦点和进入高亮，以及真实回执形状在消息片段后的插入。来源缺失或截断时省略 pill，聊天不保留旧卡片入口。 |
| 在运行页回读最近停止轮次的未处理事项 | Core 验证最近停止轮次的未决定位、已停止轮次拒绝决议、开放轮次优先和较新轮次排除旧事项。浏览器从定义页手动切换到运行页，验证原事项内容、已停止状态、已决事项过滤及只读卡片。真实 Codex 在隔离原生 App 保存两条事项。Stop 保存了轮次终态，但 ACP 连接关闭未获确认。重启隔离 App 后，从普通 Change 卡手动切到运行页，两条事项原样显示为已停止、只读。原报告和回读分别记录在 `blocker-agent-tool-call.json` 与 `stopped-work-round-blocker-live.json`。 |
| 旧 Session HumanBlocker 无实时入口 / 查看既有文本记录 | 删除旧工具交互、Session 状态投影和继续执行分支。普通 Questions、Form、URL 和 Definition Revision 保持各自 owner。 |
| 清理旧事项并保留正常业务 | v41→v42 直接丢弃旧事项。v48→v49 的 Core 用例验证旧记录、副本和占位的删除，普通交互和真实 WorkRound 决议回读，故障回滚与重启重试。 |

本次工具说明通过 Host 定向探针 `--blocker-guidance`、示例 Schema 与 Markdown 渲染检查、OpenSpec strict 和 Scenario coverage。完整 stage 探针在既有 `stage-probe` 模型目录 preflight 失败处停止，未到达 blocker 检查。此次未重跑真实 Agent。

原生 App 和真实 Agent 的运行证据独立于 Core、Host 和浏览器测试。验收仅使用隔离 AppData 和临时仓库。


上一版执行通过两份 OpenSpec strict 校验、Scenario coverage 检查、47 项定向浏览器、3 项定向 Playwright、21 项 Core WorkRound、15 项 Project 导入、19 项 Host 和 v48→v49 原子清理。真实 Agent 证据由 `blocker-agent-tool-call.json` 与 `blocker-persisted.json` 保存，随后在重建后的隔离原生 App 中回读同一 Project，`work-round-blocker-live.json` 保存 UI 操作结果和两个持久决定。

较大范围的旧迁移和 Definition 浏览器失败已在修改前基线复现。旧 Playwright 交互用例中本次保留且失败的 9 项也在该基线复现。独立的漏通知与推进恢复场景未实测。


本轮位置修正通过 OpenSpec strict、Scenario coverage、TypeScript、44 项定向测试和 2 项 Runtime Playwright。真实 Codex 在隔离原生 App 报告两项，验收验证看板直达 Change 卡、待处理样式、原工具片段的 pill、从 pill 返回事项、逐项决议和清空运行页。额外的 3 项会话测试失败在修正前的基线逐项复现。

## 运行页保留已决历史

- 「在运行页处理当前 WorkRound blocker」和「跨轮次按时间回读阻塞历史」沿用 `WorkRoundBlockerPanel.browser.vitest.test.tsx`，检查待答与历史标题字号、原说明和人工动作的分区、没有可见分区标签、答复回读与忽略不显示答复。

- 「跨轮次按时间回读阻塞历史」「部分答复后摘要更新并保留原事项」「在运行页处理当前 WorkRound blocker」由 `WorkRoundBlockerPanel.browser.vitest.test.tsx` 验证五条记录、一条展开、四条折叠、已决答复回读、失败后保留输入和最后一项的折叠；`work_round_blockers/tests.rs` 覆盖实际决策持久化、停止轮次只读与下一轮回读。
- `quality/checks/work-round-blocker-agent-live.ts` 保留真实 Agent 报告、运行页处理、持久回读和折叠的原生验收路径。

本版 WorkRound Core 定向测试 2 项通过，实际保存并回读来源 Turn 时间、已决答案和跨轮次可操作性。桌面 Chromium 定向回归 21 项通过，覆盖本 Change 及共享修订阅读。三份 OpenSpec strict、Current Scenario coverage 生成、桌面应用 TypeScript、test 配置的桌面 Host 编译和两条 WorkRound 阻塞 IPC 合约均通过。全仓原生命令一致性另报告 7 个既有无调用注册。隔离原生验收在启动前停于 `quality/typecheck.ts`，ACP sidecar 类型错误和并发的未迁移 JavaScript 检查文件仍存在。真实 Codex 的本版报告与回读未执行。

普通持久 blocker 运行页回归由 `ChangeRuntimeRevision.browser.vitest.test.tsx` 验证：实际点击处理后同一 DOM 条目折叠、倒序、重新进入时回读答复、普通 Modal 排除，以及接续重试成功后保留历史。`durable_interaction_tests.rs` 验证同一 Change 从持久记录读取原阻塞、结果、来源 Turn 时间及原顺序。

本版将旧的只读停止轮次场景改为可继续答复。Core 通过生产 Stop 命令关闭轮次，验证旧报告被拒绝、原未决事项和答复保留、换轮后仍可答复、范围和版本校验、幂等，以及当前轮次的待办与推进资格。桌面浏览器覆盖旧轮次仍可操作、提交后原位折叠、时间紧随标题以及区块标题复用。原生验收使用真实 worker 报告，Stop 后通过运行页保存原决定并回读轮次状态。

本版 2 项 Core 定向、17 项 Chromium、两份 OpenSpec strict、Scenario coverage 和全仓 TypeScript 通过。隔离 macOS App 中真实 Codex 报告两项阻塞，答复首项后执行 Stop，再从运行页忽略剩余项。两项决定均持久化并折叠，原 WorkRound 保持关闭。Stop 返回 90806，ACP Session 关闭未确认；已独立回读 WorkRound 关闭和决策事实。运行证据为本版原生验收输出的 definition-confirmation-native.json。

## 运行页共享外框和事项标题

- 「进入运行页签查看当前阻塞」「跨轮次按时间回读阻塞历史」的窄宽度回归由 `WorkRoundBlockerPanel.browser.vitest.test.tsx` 验证。待答和已决行的长标题单行省略，悬停保留完整标题，时间和状态留在卡片宽度内。

「进入运行页签查看当前阻塞」由 `ChangeRuntimeRevision.browser.vitest.test.tsx` 验证 WorkRound 事项、普通交互和修订 pill 同时存在时只显示一个外框；验证接续失败原位可读，重试成功回到折叠历史。「跨轮次按时间回读阻塞历史」继续由 `WorkRoundBlockerPanel.browser.vitest.test.tsx` 验证标题、时间、状态、排序、焦点和原位决议。

- 独立 CR 回归：`ChangeRuntimeRevision.browser.vitest.test.tsx` 验证「查看多个当前阻塞与历史决策」的来源 Session 及仅重试接续。`WorkRoundBlockerPanel.browser.vitest.test.tsx` 验证「进入运行页签查看当前阻塞」在外部处理及延迟回读期间不应用旧高亮、读取已处理历史后保持折叠，且真正待处理时仍有进入高亮。

- 「方案修订完成后由 WorkRound 决定推进」由 `definition_decision_releases_workround_wait_without_changing_playback` 覆盖等待、过期拒绝、应用成功及人工暂停。桌面 `ChangeRuntimeRevision.browser.vitest.test.tsx` 覆盖「直接处理与业务决定保持精确」与「Draft 采纳与继续讨论不启动实施」的只保存请求。原生 IPC 与真实 Agent 验证另行记录实际结果。

本次 WorkRound Host 定向 4 项、Vitest 33 项、三项 Playwright 修订回归、桌面 TypeScript、两份 strict delta 校验及 Current Scenario coverage 通过。扩大范围时，ProjectEntry Chromium 的「省略标题的文档修订和历史修订使用各自准备标题」在默认页查找文档正文失败。隔离原生验收在 preflight 因可用磁盘未达到 8 GiB 停止，未启动 App 或真实 Agent。旧接续决定和队列保留原持久记录。
