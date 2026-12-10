## Context
ChangeVerification 当前将正式理由和绑定说明分别内联折叠，RequirementEvidenceTabs 在详情末尾提供原件入口。Current 要求保留说明展开状态。已有 refine-plan-with-direction 差量描述过「证据摘要」及默认折叠，simplify-desktop-interface-copy 记录未复核提示；对本次触及的表述以当前证据阅读 capability 的 delta 收口，延续未验证事实。

## Decisions
按需求选择冻结正文、Scenario 及正式 verdict。复核行消费现有 status、reviewSummary、reviewReason。行首从固定左边线开始放「查看复核理由」，随后是结论与可换行摘要。DocumentTabs 继续管理选中和键盘导航；类型来自 EvidenceRecord，来源标签沿用当前绑定的实际提交来源，详情保留可得的 Capture 来源差异。证据摘要来自 EvidenceRecord.summary，适用理由、限制来自所选 EvidenceBinding，复核反馈按当前 verdict 的 bindingId 匹配。用具体自然语言表达部分覆盖；需求沿用三态。无绑定观察仍在所属 Change 的未绑定材料区。

两个只读入口使用 ActionButton purpose="assist" 和项目主题。复核理由使用共用对话框模式、MarkdownView 和具名关闭；原件沿用现有按身份读取与重试的阅读器。旧请求晚到时保持当前对象，关闭恢复焦点、阅读位置及所选项。详情以普通标题与可换行正文呈现，支持多段 Markdown 和多条限制。

## 页面示例
```text
⌄ 需求内容
  保存后的标题在正常关闭和强制退出后都能恢复。
⌄ 复核与证据
  [查看复核理由]  未通过  正常重开已验证，强制退出后的恢复尚待验证。

  证据 1 [终端] [Agent 报告]    证据 2 [图片] [系统观察]
  [查看原始材料]
  摘要    保存标题 A 后正常关闭，重开读回 A。
  详情
    适用理由    写入与重开读回值一致，覆盖正常关闭场景。
    已知限制    本次只执行了正常关闭。
    复核反馈    强制退出后的恢复仍缺读回记录。
```

## 验收范围
一个人可在同一读路径完成交付。按需求和按证据拆开会遗漏同一证据跨需求复用、理由弹窗返回、长摘要及旧响应晚到时的选择一致性。真实 Agent 提交/复核材料的来源与桌面阅读交互分别取证。