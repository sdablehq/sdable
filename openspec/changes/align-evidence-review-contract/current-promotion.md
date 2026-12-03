# 共享复核视图推广 Current

2026-10-09，用户要求推广已合入 init 的紧凑会话呈现。本 Change 的完整 Requirement「证明复核结果使用共享只读视图」及全部 10 个 Scenario 已进入 [agent-activity-presentation Current](../../specs/agent-activity-presentation/spec.md)，并移除该 capability 的本次展示 delta；父流结果入口继续受同一 Current 中「正式复核结论附着对应复核子会话入口」约束。

复核领域提交、Ready、Accept、存储、执行、运行材料及其他界面 Requirement 继续 active。本次不对这些差量整体推广。历史 coverage 与执行结果不改写；实际合并和验证见统一推广记录。真实 Agent／原生验收仍未完成，Current 采用不替代产品内 Human Accept。

## 2026-10-15 阅读条款局部推广

复核与证据阅读相关的完整条款、旧批量确认条款退役及编号边界已按本轮授权移交 Current；其余领域差量继续 active。准确范围与验证见本次推广，逐场景关联见 coverage。不改写此前日期的状态或将工程结果推断为原生／真实 Agent／Human Accept。

## 2026-10-28 Ready 请求条款局部推广

「Ready 请求提交与结果查询分离」完整 Requirement 及 13 个 Scenario 已移交 [Current](../../specs/ready-acceptance/spec.md)；来源 delta 与本次边界见推广记录。其余复核、验收及存储领域差量继续 active；历史记录与原有限制不变。
