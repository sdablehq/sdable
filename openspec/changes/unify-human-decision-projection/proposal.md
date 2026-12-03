# 统一等待 Human 决策投影

## Why

待确认方案修订没有进入 WorkRound 的人工等待条件，worker 结束后会被按未提交结果推进；运行页又只展示当前提案，处理后不能原位回读。共享消息折叠正文可能继续参与气泡宽度计算。

## What Changes

- 从 WorkRound blocker 与 Definition 原 owner 派生统一只读决策投影；Coordinator、摘要与运行页消费相同适用性。
- 待确认有效修订阻止新的自动推进，决定后重新读取；保留手动暂停、材料应用与失败恢复边界。
- 运行页统一呈现事项及折叠历史，操作仍交回原 owner。
- 验证并修复共享折叠消息气泡的宽度，不修改正文或投递事实。

## Impact

替代 workround-blocker-coordinator-73cbc5969214 的待确认修订不暂停规则，以及 compact-definition-revision-review 的修订历史仅记录页规则。无新增持久状态、存储版本或 Human 确认事实。当前施工仍为外部开发工作流。
