# Proposed Scenario coverage

此表记录拟议 Scenario 的验收入口。实际通过的检查、入口覆盖和待验证项见 [验证记录](verification.md)。

Stop → 确认新版 → Resume 的真实 Agent 定向核查已完成，见[验证记录](verification.md)及[结果摘要](../../../quality/reports/worker-materials-stop-resume-live.json)。一次性探针已移除；持续回归复用下表的 `--work-round-definition-revisions`（受控 ACP）与 frozen coverage checker，不将历史真实 Agent 证据视为当前自动回归入口。

| Scenario | 验收入口 |
| --- | --- |
| WorkRound 运行中采纳独立 Session 的方案 | 隔离 Host 探针 `--work-round-definition-revisions` 使用受控 ACP worker 保持活动，证明独立 Session 连续采纳两版且只保存材料与响应。Core 验证回执重放和重开。完整桌面 UI 和真实 Agent 路径待验证。 |
| 执行侧消费已确认的工作区文档 / 常规推进与停止后恢复使用相同的材料准入 | `--work-round-definition-revisions`。覆盖无文档首次启动、正常推进、停止后 Resume，并在首个恢复 prompt 到达时核对实际文件与投影回执。Core 验证已改变的冻结版本不能提交 Turn。读取范围通过共享消费入口和提交 SQL 审查，不用查询次数断言固定私有调用写法。 |
| 确认后文件投影失败恢复 / 首次无文档基础与投影围栏 / 实际方案写入目标冲突拒绝覆盖 | 既有 `fixed_projection::tests` 与 `definition_projection_target::tests` 验证目标冲突保护和中断恢复；停止后 Resume 的冲突及重试组合需单独验证。 |
| Coverage 与本轮冻结材料版本一致 | `node quality/checks/check-frozen-change-coverage.ts <workspace> <OpenSpec change directory> <coverage directory> <source manifest> <Sdable change id> <expected frozen revision> <expected scoped catalog version>`。最后三个参数取自本轮 Sdable 读取，目录和 manifest 路径相对于工作区。用同一套原文分别验证匹配版本、错误 revision、错误 catalog 和不同文件内容；不重验来源传输或重复摘要。 |
| 当前发起的长操作进入同一进度界面 | 扩展现有 Action、Definition、App 启退、项目打开、更新、删除、Preview 和设置入口的浏览器用例。按入口表逐项记录来源、方向、原请求关联、首次快速终态、一次提交和一个活动模态。 |
| 收起后按原操作读取 | 运行中关闭、导航、重连、迟到更新和主动重开。确认旧请求不抢新模态，业务请求没有重放。用原生 App 及真实回执覆盖启动、打开自动交接和退出不可关闭。 |
| 方案采纳完成后显示保存结果 | Host 的核对与保存阶段，以及以确认结果读回完成态；历史恢复与接续回读保留。 |
| 子步骤和后台活动共享进度规则 | Preview 启停挂父操作、普通 Agent Turn、后台刷新、设置局部活动和历史回读不自动弹窗。验证同一执行已有入口及状态来源。 |
| 同一进度以横向或纵向布局呈现 | 生产组件分别观察 Approve & Run、Accept、App 生命周期。覆盖同一节点身份、窄窗口和字号、并行部分汇合及失败；旧图切换与重复说明无可达入口。 |
| 进度节点与标题默认同排 | `ProgressSteps.browser.vitest.test.tsx` 检查默认纵向、横向和窄窗口中的节点对齐、单行标题、Tab 聚焦时的无框下划线、Enter 选择及详情可达。 |
| 详情跟随进度时保持节点未选中 | `ProgressSteps.browser.vitest.test.tsx` 覆盖默认无选中、详情跟随运行节点、进度更新保留焦点与手动选择。 |
| 详情保持折叠且切换内容不改变高度 / 操作区体现已知状态和真实动作 | 共享浏览器覆盖空详情、非三角图标、键盘焦点、固定高度、内部滚动、双主题、原业务按钮、未知、失败和不可关闭例外。 |
| 应用启动时先聚焦进度标题 | `storage-preparation.vitest.test.ts` 在首次 Host 快照挂起时验证标题焦点、退出按钮默认及键盘焦点样式、Tab 可达及进度通知保留焦点。 |
| 所有子进度使用共同层级投影和展示逻辑（原七场景） | 保留现有关系、历史和执行验证。以节点详情中的直接前置替换图切换断言。 |

本轮 Change 修订决定改为按 Change 和精确 revision 回读与处理。聊天和页面共用进度身份，投影完成后刷新业务状态。定向运行结果与独立 CR 范围见[写入者展示记录与业务对象回读](../submit-project-plans-directly/coverage.md#写入者展示记录与业务对象回读)。

## Project 打开按钮复查

- 排查桌面生产源码中 45 个文件的 92 处原生 `<button>` 声明，并检查菜单/浮层触发器、`role="button"` 和操作区里的状态表面。打开 Project 的「进行中…」绕过了共享按钮，原因在共用 `ProgressDialog`。已在共同入口复用 `ActionButton` 忙碌配方，适用于同样传入进行中文案的应用启退、项目注册/移除、清理、启动项测试和 Definition 操作。
- 直接按钮声明由共享按钮本身、导航、标签页、折叠、状态详情、菜单、图表、图片查看器、Composer 与局部编辑组承担。服务编辑区的「正在保存」是独立的文本状态，保存操作本身已使用共享按钮。测试工作台、设计原型和独立原生 Preview 控件单独记录。
- 侧栏和详情页的「新建会话」核对为 `entry`，保留原 36px 规格、ChatAdd 图标及各自布局。该视觉约束继续由 Workspace Navigation Current「页面呈现操作按钮」及同名 active delta 管理。
- App 浏览器场景在 Host 准备挂起时验证「进行中…」使用共享忙碌样式、不能获得焦点、返回列表仍可操作，并验证成功后自动进入项目。该场景与共享按钮和 Action 进度相关用例共 26 项通过。OpenSpec 严格校验和 Current Scenario coverage 通过。
- 额外检查中，`projectOpeningProgress.vitest.test.ts:67` 直接渲染 `ProgressSteps` 时未显示默认折叠的移除失败技术详情，与本次变更的弹窗 footer 无调用关系。全工作区类型检查因既有测试侧 Vitest 浏览器类型未解析及两套 Vitest 类型不一致失败。未执行原生 App 或真实 Agent。
- 桌面生产代码类型检查 `tsc -p apps/desktop/tsconfig.app.json --noEmit` 通过。
