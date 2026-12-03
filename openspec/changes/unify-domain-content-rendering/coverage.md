> 2026-10-17 推广审查：执行对象共享正文的五个 Scenario 暂不推广。现 History 已无执行记录入口，且既有 Current 依赖图合约与 active 执行入口承诺需另行收口；本轮不恢复入口或改旧图合约。精确边界见 [promotion-stability.md](../govern-execution-progress/promotion-stability.md)。

# Scenario coverage

> 2026-10-15 后续 Current 推广：复核与证据阅读的完整条款已局部移交 Current，准确范围、43 个场景、缺口和集成证据见统一推广记录。下文日期对应原阶段记录，其余差量继续 active，历史失败与未验证层级不改写。

状态：2026-09-26，首轮实现及仓库内验证完成。首轮 23 个 Proposed Scenario 分别记录可执行检查及证据边界；第 23 项真实 Provider 路径仍待验证。命令、分组结果与原生缺口见 [verification.md](verification.md)。Current coverage 不包含本 Proposed delta。

## Proposed scenarios

| Delta Scenario | 实际检查 / 可执行落点 | 状态 |
| --- | --- | --- |
| 同一事实从不同入口阅读 | execution-content 对照进度、聊天、记录；definition-content 对照 Review、详情、历史；Evidence 原文与历史测试 | 仓库验证通过 |
| 阅读与业务操作分离 | execution-workspace 四类记录关闭不发业务命令；definition-confirmation、readable-evidence-review 保持确认与接纳控制器 | 仓库验证通过 |
| 同一内容刷新保留阅读选择 | domain-content-appearance 的语言/主题/尺寸/revision 切换；definition-reference-links 中断页签；change-history 依据刷新保留展开与关联选择 | 仓库验证通过 |
| 同一次启动在进度与记录中查看 | execution-content 的同 executionId 三入口；execution-workspace 的四类执行目录 | 仓库验证通过 |
| 真实依赖分叉与损坏输入 | execution-startup-graph.test.ts 的分叉、汇合、重复 key、缺失和环；execution-content 的文字降级；execution-workspace 的实际步骤依赖详情（2026-09-29 修订并复验） | 仓库验证通过 |
| 旧事件与旧快照晚到 | execution-read-merge.test.ts 的归属/revision/删除；entity-read-projection.test.ts 的失效代际、新订阅和失败恢复；preview-lifecycle 的旧事件、未知 ID 准入、旧 status 拒绝 | 仓库验证通过 |
| 失败与终态重新打开 | preview-lifecycle 的精确命令回执、快速失败、关闭重开；session-execution-feedback 与 execution-content 的失败和固定终态耗时 | 仓库验证通过 |
| 执行输出与运行日志区分 | preview-lifecycle 的同 Attempt 二次执行、按 Service 日志、读取失败重试；execution-workspace 的日志暂停与恢复 | 仓库验证通过；不证明历史日志归档 |
| 完整文档跨入口一致 | definition-content、definition-reference-links、definition-revision、change-description-openspec；definition-review.test.ts | 仓库验证通过 |
| 流式乱序与中断材料 | definition-reference-links 的乱序、中断、保留选择；definition-review.test.ts 遍历流式 JSON 前缀与类型拒绝 | 仓库验证通过 |
| 没有文档与完整的空 Specs | definition-review.test.ts 与 chat-capability-views；change-description-openspec 的缺失文档入口 | 仓库验证通过 |
| 修订阅读不跨越确认边界 | definition-revision 的精确 revision/命令身份；definition-confirmation 的拒绝、重试和原文本保留；change-history 的只读调用 | 仓库验证通过 |
| 四种类型的摘要与完整阅读 | execution-workspace 四类材料；evidence-original 的 Markdown/Source、截取、code/terminal、图片放大；readable-evidence-review 原完整入口 | 仓库验证通过 |
| 切换材料时旧读取晚到 | evidence-original 切换 Project/Change/Evidence/contentHash 后拒绝旧成功与旧失败 | 仓库验证通过 |
| 原件失败与重试恢复 | evidence-original 的空内容、失败回读、图片解码失败/重试；execution-workspace 原件重试 | 仓库验证通过 |
| 阅读证据不改变证明结论 | readable-evidence-review 的 Running/attention/Ready 矩阵；execution-workspace 保留限制、理由与接纳动作 | 仓库验证通过；不推断 Human Accept |
| 历史材料在当前对象变化后阅读 | change-history 的历史 Definition 原文与依据刷新；Core history_contract 的连续编辑、重开和原件保留 | 仓库验证通过 |
| 历史阻塞与已记录决定 | change-history、chat-capability-views、execution-workspace 的 BlockerContent 和已记录决定；无写入表单 | 仓库验证通过 |
| Action 历史只有摘要或单步变化 | change-history 的 actionSettled、数字/null ErrorCode 与非法字符串；Core action_history_records_identity_and_status_without_raw_diagnostics | 仓库验证通过；不补造完整 DAG/错误正文 |
| 事件版本或历史材料不可读 | change-history 的版本拒绝、材料失败和恢复；Core digest mismatch/unreadable reference/unsupported schema | 仓库验证通过 |
| 窄窗口与不同视觉偏好阅读 | domain-content-appearance 9 项：2 语言 × 2 主题 × 12/18px、360px、减少动态、键盘和状态保留；8 张截图；真实生产样式依赖和资源 | 浏览器通过；安装版 Tauri 待观察 |
| 一个内容族完成迁移 | 消费者逐项检查；旧步骤正文、旧图、旧 Evidence 类型样式零命中；TypeScript、source-size、样式检查和原调用方回归 | 仓库验证通过 |
| 真实 Agent 产物贯穿阅读入口 | 现有 verify-change-history-native.mjs 仅覆盖真实 Agent 创建 Draft 后 changeCreated 原件重启回读，不覆盖本轮材料正文；本 worktree 缺 Preview Tauri runtime | 待真实 Provider 与原生验证 |

测试文件的 browser 路径为 `tests/preview/*.spec.ts`，contract 路径为 `tests/contracts/*.test.ts`；准确命令见 verification。

## Evidence boundaries

- 源码、contract 和 Core 测试证明内容适配、归属、版本、材料校验与错误规则；browser 证明实际组件在夹具数据及相应样式下的行为。
- 当前原件通过既有受控接口读取，历史 Evidence 直接使用 Host 已校验的事件正文；测试分别覆盖两种来源。
- 原件内容不扩展 Evidence 准入，历史适用性不由前端推断；Action 摘要不强转成完整 ActionExecution。
- 第 23 个 Scenario 未以真实 Provider 产物完成，原生界面亦未观察。不得将 146 项去重浏览器场景、工程 commit 或 Current coverage 用作其替代证据。
- 首轮实施基线的 Current coverage 为 14 个 capability、229 个 Scenario、46 个 Test Definition、0 未绑定；execution-read-merge contract 已接入既有测试目录。init 后续推广的 Current 基线及合并复验单独记录于 verification，不改写首轮结果或放宽门禁。

## init 合并衔接

init 8fd1147c6 已将 redesign-execution-workspace 推广并归档。本 Change 保留归档快照，并通过已迁至 change-workspace-presentation 的 MODIFIED delta 完整承接原 Requirement；本节增加一个原有 Scenario 的差量绑定，首轮 23 项与本项合计 24 项。它没有新增产品语义或扩大验收声明。

| Delta Scenario | 实际检查 / 可执行落点 | 状态 |
| --- | --- | --- |
| change-workspace-presentation / 并行步骤汇合 | execution-startup-graph.test.ts 的真实依赖分叉/汇合与损坏输入；execution-content、execution-workspace 的共享步骤列表、实际依赖详情与四类记录（2026-09-29 修订并复验） | 合并态验证通过 |


## 2026-09-29 共享进度简化

- execution-content 的同 executionId 三入口、完成态无重复文案且绿钩可访问、失败与 Human 后续动作保留均通过。
- execution-workspace 的实际分叉/汇合依赖详情、preview-lifecycle 的损坏依赖与选择保持通过；execution-startup-graph 合约 2 项和读取投影合约 16 项通过。
- domain-content-appearance 的主题、字号、360px 窄窗、对比度和焦点检查在 67 项组中通过；该组共 65 通过、2 项修改前存量失败，不能标为全组通过。
- 旧 StepGraph、图形样式入口和折叠入口的重复完成文案零残留；依赖验证仍归属既有 executionGraph。
- 准确命令、基线对照与原生证据限制见 [本轮统一验证](../refine-conversation-feedback/verification.md)。原未完成的真实 Agent / 原生验收不因本轮测试而勾销。

## Evidence 作者摘要衔接（2026-10-13，Proposed）

Evidence 共享内容条款已区分领域 summary 与显式展开后的原文预览，避免将机械截取作为主摘要。提交、缺失历史摘要及 admission 退役由 [align-evidence-review-contract](../align-evidence-review-contract/design-evidence-reading.md) 负责；本 Change 继续拥有共享类型渲染和原件读取。该 Requirement 的四个 Scenario 本轮均待实施复验，见 [逐场景映射](../align-evidence-review-contract/coverage-evidence-reading.md)；此前“仓库验证通过”只适用于旧契约。

## 2026-10-17 共享子步骤阅读稳定性

执行对象 Requirement 本轮引用 govern-execution-progress 的固定一行摘要规则，不新增重复 Scenario。复用“同一内容刷新保留阅读选择”“旧事件与旧快照晚到”“窄窗口与不同视觉偏好阅读”：Accept/Preview 实际共享消费者浏览器 17/17，通过固定行高、折叠后续步骤位置、焦点、scrollTop、失败与待处理同时可见、Preview 展示 execution 切换、Accept observation hook 的旧 revision 拒绝测试（Preview 夹具直接更新，不覆盖其真实事件／快照合并 owner）。共享前端单元 6/6、desktop 类型检查通过。此证据只覆盖浏览器夹具及组件，不证明原生或真实 Agent。详见 [verification-stability.md](../govern-execution-progress/verification-stability.md)。
