## 决策
现有 Git 列表的前 8 位作为阅读格式。由桌面渲染提交字段的位置复用展示逻辑；来源标签及历史元数据按字段语义处理。既有占位符、内容摘要、分支名与诊断原文保留各自语义。复制提交号使用原始字段；复制整份观察仍使用原始观察数据。

恢复确认使用原始 OID 验证，接受恰好 40 或 64 个十六进制字符且非全零，失败沿用当前恢复材料不完整状态，重新读取有效材料后可确认。批准启动继续回传所见的完整 expectedCommit，恢复沿用已有 confirmationBasis。

## Spec 归属
在 reading-controls 增加跨页面展示承诺，统一各处格式。保留 attempt-workspace 的既有精确恢复与 change-lifecycle/commands 的精确批准要求。既有证据阅读与 Accept 场景无需删除或重述。

## 已核实的桌面落点

扫描基线为 dev 的 8a2416592。下表路径相对 apps/desktop/src，行号用于定位当前实现。

| 入口与文件 | 当前取值 | 施工及验收 |
|---|---|---|
| Change 最近读取，features/projects/ChangeDetailWorkspace.tsx:90、98 | observed.currentCommit 直接显示，列表 commit.commit 已取前 8 位 | 最近读取与列表复用相同展示规则，列表 key、当前项判定及复制取原值。 |
| 批准启动与恢复确认，features/projects/ApproveAndRunDialog.tsx:58、70、74 | graph.currentCommit 与 basis.observation.recovery.commit 全长；漂移比较已短显 | 两个确认位置短显；漂移的前后提交比较继续用原值。 |
| 专项固定基线，features/chat/InitiativePlanView.tsx:160 | proposal.baseCommit 全长 | 基线标签显示前 8 位，复制取得该版本的完整 baseCommit。 |
| Accept 检查观察，features/projects/AcceptanceObservations.tsx:12 | GitFacts 在目标仓库和 worktree 两处渲染 observation.head | 两处 HEAD 短显，未知状态沿用原提示；copyObservations 复制的 facts JSON 含完整值。 |
| Accept 基线变更，features/projects/AcceptBasisChangeDialog.tsx:37 | 展示 preparation.destinationHead，缺省取 preflight.destinationObservation.head | 对实际选中的 HEAD 短显；目标分支单独展示。 |
| 代码证据详情，features/evidence/evidenceReading.ts:17、features/evidence/EvidenceContent.tsx:31 | evidenceOriginLabel 拼接 origin.commit；copy() 复制证据原文 | commitFile 来源标签短显并可复制完整提交号；已有复制原文操作继续复制原文。 |
| 历史证据，features/projects/history/HistoryEventContent.tsx:108、163 | evidenceRecorded 同时经 Metadata/OtherField 与 EvidenceContent 展示来源 | 覆盖两条渲染路径；按来源字段处理 commitFile.commit、历史元数据中存在的 worktreeFile.head。contentHash、fileHash 和其他诊断文本保留各自含义。 |
| 恢复资格，features/projects/useApproveAndRunConfirmation.tsx:85 | recovery.commit 用 40 至 64 位的连续区间判断，含 41–63 位及全零值 | 直接校验原字段，恰好 40 或 64 位、十六进制、非全零。非法进入现有 incomplete，重读有效材料后可继续。 |

### 操作回传与复制核对

- features/projects/useProjectEntryLifecycleActions.tsx:449 → lib/desktop.ts:412 → apps/desktop/host/src/commands/change/lifecycle/change_execution/mod.rs:497（最后一个路径相对仓库根）：批准继续传 basis.graph.currentCommit 的完整 expectedCommit。
- lib/executionRecovery.ts 的 recoverChangeExecution 继续回传 confirmationBasis。Accept 的 expectedAcceptanceBasis 由 crates/sdable-core/src/acceptance.rs 的 acceptance_basis 计算。二者都是操作依据，按原值核对。
- 使用 lib/clipboard.ts 的 copyText 复制完整提交值。格式化只发生于展示层；选择、提交、原件和观察复制从原始对象取值。