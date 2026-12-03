## 后续 Human 裁决

Ready 目标偏移只触发检查提示。新编 Core 单测 `ready_with_playing_workflow_requires_explicit_rework` 已实跑通过，验证 Play 的 Ready 不在推进候选中，明确 Rework 使用原 Candidate 与已保存的意见。复用基线 Host 产物运行 `target_advancement_preserves_original_candidate_and_acceptance_token`，临时 Git 目标前进后仍保留原 Candidate 和验收 token（1 passed）。更新的原生探针尚未执行。下方是旧实现历史证据，不能用于本轮验收。

| Scenario | Evidence |
| --- | --- |
| 按钮操作发现旧材料失效 | Host `git_material_change_crosses_native_transports_unless_handling_fails` 检查原生响应的业务结果。桌面 `desktop.vitest.test.ts` 验证传输保留该结果、无全局故障通知。 |
| 已接纳操作在步骤中发现变化 | Host `git_material_change_preserves_completed_steps_and_affected_step` 验证旧步骤保留及变化定位。桌面定向用例验证按原命令读回 Action，以及 Accept Progress 保留独立步骤和未知效果。 |
| 刷新时材料变化 | 桌面传输测试覆盖原始观察结果及故障报告边界。Git History 和预览的原身份、上一份数据和迟到响应保护通过静态检查，尚未执行真实窗口中的交互。 |
| 材料变化与真实故障分别处理 | Host 原生传输契约覆盖次生处理错误保留，桌面定向用例覆盖真实故障经过既有报告路径。 |
| Ready 后目标材料超出 Candidate | Core `ready_destination_handoff_keeps_history_and_only_reopens_once` 验证真实 SQLite 持久提交、历史轮次与未提交草稿保留，以及重复观察幂等。原生 `definition-command-probe --ready-destination` 通过 Ready 卡片实际使用的资格命令观察隔离仓库的目标移动，验证新 Worker 收到一次 ACP 提示，旧轮次保留。 |
| 现有控制或写入 owner 优先 | Core 用例验证暂停、写入租约和当前 Candidate 的 Accept 回执优先，历史回执不阻塞新 Candidate。原生探针验证暂停时没有派发。 |

OpenSpec `validate --strict` 校验拟议差量及受影响的 Current Spec。仓库 `quality/run-test-plan.ts coverage` 生成 Current Scenario 覆盖矩阵，拟议差量由本表记录。Host 定向 5 项、Core 定向 6 项、桌面定向 30 项和桌面类型检查通过。

独立审查复核了 Accept 步骤、原回执读回、Ready 真实观察入口、历史 Accept 回执及人工 Review 草稿的材料归属。原生探针使用旧 Ready 与 Provider 绑定 fixture，实际走 Host 命令和受控 ACP；真实模型 Provider 和桌面窗口交互仍需单独验证。
