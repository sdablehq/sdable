## MODIFIED Requirements

### Requirement: Ready 与交互独立且 Accept 绑定精确基础

本 Requirement 的领域资格对人工与托管一致。change-orchestration 对适用 Human-only blocker 的等待属于调用方编排决策，SHALL 不加入通用 Accept capability 或改变人工入口；编排尚未发出请求，不等于 Core 拒绝 Ready 或 Accept。

Ready SHALL 可与多个 blocker、待确认 proposal 和审阅草稿共存；Accept SHALL 不要求问题清空。新问题、普通答复、ignore、withdraw 和未采纳 proposal SHALL 不撤销 Ready。正式 Rework 或 Human 采纳改变当前 Definition SHALL 使原 Ready 失效进入 Running；普通答复后若要修改交付材料 SHALL 先正式 Rework。Accept SHALL 绑定精确 Candidate/Definition/revision，与 Rework/apply 竞争 SHALL 复用既有 CAS/排他，不自动接受新 basis。实际 Git、资源 busy 和恢复条件 SHALL 保留。

#### Scenario: Ready 有问题或草稿时 Accept

- **WHEN** Human 明确 Accept 旧已确认 Definition 的精确 Candidate，尚有问题、待确认 proposal 或未提交草稿
- **THEN** 各入口 SHALL 不因上述事实拒绝；Accept SHALL 保留问题、草稿和历史，不自动回答或提交 Rework

#### Scenario: 普通答复保持 Ready

- **WHEN** Human 在 Ready 回答、ignore 或 Agent 撤回问题
- **THEN** Ready 和 Candidate SHALL 保持；若后续需要改交付材料 SHALL 先正式 Rework

#### Scenario: Accept 与 Rework 或采纳竞争

- **WHEN** Accept 与正式 Rework 或 proposal apply 在相同 revision 上并发
- **THEN** 同一 Core 一致性边界 SHALL 仅接纳一个适用变更；Accept SHALL 不静默改为新 Candidate/Definition，已 Done SHALL 不被旧交互变回 Running

#### Scenario: 业务返工与 Agent 调度分离

- **WHEN** Human 明确正式 Rework 或仅处理 Definition apply
- **THEN** Core SHALL 先提交 Running 和旧 Ready 失效；Agent 调度 SHALL 独立记录，正常 Rework 组合入口可接续，单纯处理 SHALL 不隐式启动
- **AND** 当前 Running 阶段由 Rework 提交时，即使首次 Resume 未能启动，后续 Play 的首个已接纳执行 Turn SHALL 仍展示本次提交的返工及实际意见；同一 Running 阶段内已接纳执行 Turn 后的继续推进、以及由其他操作进入 Running 时，SHALL NOT 重新显示旧返工意见。
