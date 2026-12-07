# Scenario coverage

| 冻结场景 | 验证入口与观察 |
| --- | --- |
| user-interface/change-board · 筛选或阶段分散 | `ChangeBoard.columnStatus.browser.vitest.test.tsx` 构造不同 rail、卡片间隔和两页可见结果。断言各段保留同一短号、原卡序和各自的查看入口。在窄容器内用 Enter 打开，按专项 ID 读取含其他阶段成员的完整视图。Core `canvas_save_rejects_a_concurrent_graph_change_and_replays_the_original_save` 通过正式卡片读取验证移出成员失去专项关联、其他成员仍共享原短号。 |
| user-interface/initiative-canvas · 编辑和保存 | `initiativeWorkspace.browser.vitest.test.tsx` 移出 B，用输出端和输入端改为 E → D。确认预览显示前序 B → E，保存前没有写命令，确认后只调用一次。模拟另一个编辑先保存，验证候选连线保留且冲突可见。上述 Core 定向用例通过实际写事务验证拒绝旧图、保存结果和同请求重放。 |
| user-interface/initiative-canvas · 检查未保存的连线 | 同一浏览器文件在请求尚未结束时关闭并重开，验证原请求及进度继续，只发出一次实际检查请求。完成后查看通过、冲突、未执行三类节点提示，未保存连线仍可操作。Host `canvas_check_reads_the_exact_unpublished_graph_without_replacing_plan_checks` 验证按候选图重读原 Check，另一张图无法命中该结果，正式图和预先登记的 Plan 检查仍可回读。 |
| user-interface/initiative-canvas · 确认期间成员已开工 | 同一浏览器文件核对三个确认按钮、候选编号及真实回执形状，模拟 B 在确认期间开工，验证只发送已展示的 B 和 D，回执逐项呈现。Core `abandonment_cleanup_reports_eligibility_and_resumes_the_original_request` 从真实专项投影取得候选名单，启动其中一项，核对最新投影排除该成员、原名单提交返回保留以及同请求重放。Host `cleanup_retry_settles_a_committed_delete_from_the_cancelled_stage` 覆盖未开工、首次启动已受理和已提交删除的结算。 |

## 实现依据

- 工作区按已保存的 Human 决定快进到包含专项 4 的 `9075f423d`。看板在原卡片投影中携带专项 ID 与 Core 的创建序号，在各列原有页内分段。成员变化通过既有摘要通路更新可见卡片。
- 看板和聊天共用专项视图。候选图由弹窗持有，写事务用编辑起点判断并发冲突。Host 用现有整图评估器检查候选依赖并记录结果，绑定成员材料、前序、工作流和目标提交。独立候选检查沿用检查存储，保留独立的结果查找范围。
- 确认弹窗固定本次清理候选。专项投影、Core 放弃事务和 Host 删除结算共用 Core 的清理资格规则，仅仍为 Draft 且首次启动未受理的成员可清理。Host 复用既有 Change Delete，已提交删除的重试从 Cancelled 结算，弹窗显示后端逐项回执。

## 验证范围

- OpenSpec strict 校验 `5-36c6046003aa` 通过。Scenario coverage 投影命令运行成功，仓库投影覆盖 Current Spec，本表对应冻结 delta。
- 定向 Chromium 运行的 3 个文件共通过 19 个用例。界面测试使用 IPC fixture。桌面 TypeScript 检查通过。
- Core 专项定向 31 项通过。首次运行暴露看板连表引入 `description` 歧义。限制专项联接投影后，重跑原失败路径通过。
- Host 专项定向 13 项通过，包含需显式 Node 的四个整图用例。首次失败的三个既有整图用例使用了指向资源根目录外的 OpenSpec 符号链接。复跑时将同一受管资源复制到实体资源目录，使用同一测试产物执行。
- 当前 Attempt 的 Preview 服务列表为空，原生 App 窗口观察未执行。
