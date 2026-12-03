# 设计

Definition 和 WorkRound blocker 保留各自身份、内容、决定和恢复责任。统一读取在 Project SQLite 的一致快照内派生待决类型和适用范围；不持久化 waiting/resolved 副本，不把修订复制成 blocker，不改写用户 play/pause。

成熟方案对照：[Azure Architecture Center 的 CQRS 单库读写模型](https://learn.microsoft.com/en-us/azure/architecture/patterns/cqrs#separate-models-in-a-single-data-store) 将命令的事务、不变量归于写模型，查询只返回投影。本次沿用这一边界：原 Definition 和 blocker 命令处理决定与失败恢复，查询读取同一个 Project SQLite；重启直接重读原事实。无需另建消息流、物化表或独立状态机，也就没有新增投影同步失败与回放生命周期。最终自动准入在原写事务里重读同一等待规则，以处理查询后提交提案的竞争。

Coordinator 的自动准入、轮次摘要和运行页使用这一读取边界。当前轮次未决 blocker 与 Change 有效待确认提案阻止新的自动工作；历史及失效提案可读但不阻塞。已采纳材料的应用与失败恢复继续由 Definition owner 处理。

运行页复用原卡片、精确提案 Dialog、决定 handler 和 BlockerHistory。读失败保持错误，不用空列表声称可以继续。决定和重读均按原身份进行。

消息气泡排查范围为共享 UserMessageDisclosure、普通消息和同入口静态系统消息；以真实浏览器几何验证折叠正文是否影响宽度，再在共享布局边界修复。
