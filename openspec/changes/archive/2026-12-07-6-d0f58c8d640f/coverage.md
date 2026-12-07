# Scenario coverage

| 冻结场景 | 验证入口与边界 |
| --- | --- |
| Human 选择多个关联 Change | Core 的 `context_change_projection_is_bounded_and_does_not_copy_nested_links` 核对摘要上限、缺失数量和直接关联。 |
| 关联 Change 被删除 | 保留现有删除与 Session 引用提交路径。当前轮没有补跑生产入口的删除用例。 |
| 施工轮次消费专项来源 | `initiative_construction_context_follows_the_current_direct_member_links` 核对专项目标、只取直接前序、移出成员后的回读。Host 合并手选和专项来源并暴露证据原件入口。真实 Agent 的同轮去重、证据入口和下一轮材料仍待验收。 |
| 从全项目选取准备好的 Draft | `initiative_preparation_admits_only_after_all_members_are_ready_and_isolates_plan_failure` 核对仅勾 B 时无任务、启动前准备状态失效、恢复后重新接纳和同次结算重放。 |
| 显式托付或人工接管 | 同一 Core 用例核对 Ready 专项成员从独立托付候选中排除，直接调用也被拒绝。独立 Change 的接管继续走原入口。 |
| 先勾选准备好再补齐方案 | 独立候选保留已保存、标记和首次启动资格。专项也只有候选满足首次启动资格才会申请操作。 |
| 正式策略切换后恢复托管 | 沿用主分支的 Project 激活实例和暂停开关。本轮没有重新验证策略切换及重新打开。 |
| 专项放弃后处理既有授权 | 同一 Core 用例核对原准备标记保留、其独立授权退出、原启动操作可结算，且原任务无法获准新验收操作。 |
| 整项勾选、单独反选与整项反选 | `initiative_preparation_updates_only_current_editable_drafts_and_replays_original_result` 核对空专项、Ready 成员、批量标记、单项反选、整项反选和同请求重放。画布浏览器用例使用 IPC fixture 回读 Core 投影。 |
| 从只勾选 B 到专项就绪后启动 B | Core A、B、C 用例模拟实际启动边界返回的 C 方案冲突，观察其只结算一次、不占工作或阻塞名额、B 可获准启动。独立的受管 OpenSpec 样例复现 strict 成功、试归档返回 `archive_spec_update_failed`。Host 启动检查按该错误码区分方案冲突和处理失败。组合场景仍待原生验收。 |
| 汇合成员按当时生效的直接前序准入 | `a_joining_member_waits_for_all_current_direct_predecessors` 核对标记与 Draft 状态保留、直接前序完成后候选可用、未完成的间接祖先不参与准入、Cancelled 成员解绑后按生效图回读。Git 提交变化仍待原生流程验证。 |

## 实现与交接

- 工作区已快进到含专项 5 的 `1555be29d`。专项从当前成员与各自准备标记推导就绪，整项操作复用同一 Project 写事务与标记回执。已确认的取值为空专项未就绪，生命周期 Ready 计为已准备。
- 托管沿用原有授权、容量与操作结算。专项候选携带直接前序的实际合入提交。Host 在该成员的实际目标提交执行启动检查，在提交 Running 前重新读取生效成员关系和准备状态。
- 冻结 Attempt 的 Preview 服务列表为空。本轮浏览器用例使用 IPC fixture，原生 App 观察和真实 Agent 端到端证据仍待补齐。
- 专项 6 的冻结托管 delta 保留原确认文本。主分支的 Current 已明确每次 Project 激活默认暂停。推广 Current 时须合并专项的新增语义与已有激活语义，并保留相应场景。

## 执行结果

- OpenSpec strict 通过。仓库 Current Scenario coverage 投影成功。冻结 delta 中的 11 个场景均已在本报告逐项记录，表中保留尚未取得的证据。
- Core 定向执行通过 4 项专项用例和 26 项托管、会话上下文回归。首轮调度用例发现候选联接使 `description` 列产生歧义，改用专项创建顺序子查询后原失败路径通过。
- 画布浏览器文件通过 4 项用例，桌面 TypeScript 检查通过。浏览器默认沙箱禁止监听本机回环地址，获准以该单文件范围重跑后通过。
- 小型 OpenSpec 复现中 strict 退出码为 0，试归档退出码为 1，并返回 `archive_spec_update_failed`。Host 定向执行通过 2 项用例，覆盖方案冲突分类、清理失败传播和施工会话工作区范围。
