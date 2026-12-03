# Change 记录的物化摘要与稳定时间线

状态：Proposed，完整方案修订于 2026-10-05。用户同意采用数据库摘要读模型，并明确现有未对外展示历史不要求保留。本轮先交付方案；物化投影、存储步骤及新的分页消费者尚未实施，既有工作树中的查询时聚合实现不能作为本版方案完成证据。Current 尚未推广，未发生 Definition 确认、Human Accept、合并或发布。

完整机制见 [design.md](design.md)，规范差量见 [历史事实与查询](specs/change-event-history/spec.md)、[记录呈现](specs/change-workspace-presentation/spec.md) 与 [存储基线](specs/storage-compatibility/spec.md)，分工顺序见 [tasks.md](tasks.md)，逐 Scenario 验收见 [coverage.md](coverage.md)，本轮检查与原有证据边界见 [verification.md](verification.md)。

## Why

原始事件分页与阅读节点分页的单位不同。当前试作在每次查询中读取本页最多 100 个事件及前面最多 100 个事件，再重新聚合；一个 Action 的动态服务步骤没有 100 条事件上限，跨过窗口后可能丢失开始、分组身份或 Human 边界。仅保留尾组会把等待完整过程和缓存增长转移到读取路径，不能解决首次打开及大节点的稳定分页。

记录组件还会随隐藏面板挂载启动读取，下一页失败会进入整页重置路径；仅有稳定 React key 也不足以保持内容高度变化时的实际阅读位置。这些问题应在 Core 的持久读模型、查询协议与可见页签消费者边界一起解决。

## What Changes

- Core 在原事件的同一业务事务中增量维护节点摘要、事件成员和步骤投影；原始事件仍是事实依据，投影不获得执行、准入或恢复权限。
- 主线直接按节点索引分页；原始事件、步骤、成员及执行关联分别有界读取。移除查询时原始窗口聚合、前端聚合和超出 100 条关联即报错的旧入口。
- 节点以真实组与片段首事件确定 ID，首次进入主线时固定排序；结算更新同一开放节点。Human、其他新主线和不利结果封存前段，后续事实进入后段，普通追加不使游标失效。
- 延续 32 种源事件与 13 种 Action 的穷尽政策及固定 instant / longRunning 类型。所有已结算节点展示真实结束时间，长程额外展示有依据的实际耗时，未知事实不回填。
- 新步骤事件从真实生产者记录必填 ActionKey。保留执行在新基线后的步骤可正确分类，同时明确缺少旧 actor、开始及过程事实。
- 仅在详情的记录 Tab 可见时加载；分别维护主线与内部页状态，局部失败只重试对应页，保留焦点、展开和实际滚动锚点。
- 保留中央主轴、系统左侧 / Human 右侧 / 未知中性、窄容器单轴，以及共享四边轮廓和 16px / 12px 内边距。
- 登记一次未对外展示历史基线步骤：Project layout 6→7，事件格式 1→2；清理旧展示事件及索引，保留业务对象、决策源、命令回执、恢复请求、材料及配置。旧展示历史不迁入、不回填、不兼容读取；新建数据直接使用目标格式。

## Capabilities

### New Capabilities

无。新增的是既有历史能力的派生数据库读模型，不增加业务实体、工作流或 Agent 参数。

### Modified Capabilities

- change-event-history：同事务物化投影、强类型事实、稳定分段、节点及内部过程分页、清理与原件责任。
- change-workspace-presentation：可见页签激活、局部续读与失败、稳定阅读，以及既有主轴和卡片规则。
- storage-compatibility：明确批准的未发布展示历史基线例外、精确来源版本、原子清理与重启不重复。

## Impact

触及 Core 历史生产者 / 存储 / 投影 / 查询、Project schema 与已登记升级链、Host 历史命令、前端历史类型与记录消费者，以及邻近测试和现有质量入口。`ActionKey` 的既有领域定义与命令准入继续复用；新事件格式和派生表必须提升其所属持久版本。

该步骤不是全产品 v1 重编号，也不是清空 Project。无后台投影工作者、消息队列、服务器分页会话、通用重建框架、MVCC 历史快照或读取失败的旧实现回退。必须明确承担同步投影失败使所属业务事务回滚的代价。

## Current 与 active Change 协调

- [Current 历史](../../specs/change-event-history/spec.md)、[Current 呈现](../../specs/change-workspace-presentation/spec.md)、[Current 存储](../../specs/storage-compatibility/spec.md) 与 [产品原则](../../../docs/refactor/product-principles.md) 保持基线；本轮不改 Current。
- 承接 unify-change-workspace 的「历史决定的推进阅读」与共享主题表面。聚合与历史阅读语义由本 Change 统一定义。
- [consolidate-storage-and-unify-upgrades](../consolidate-storage-and-unify-upgrades/proposal.md)：仅对两个重叠 Requirement 同步限定的开发期展示清理例外，保留其余升级及恢复规则；新增基线步骤由本 Change 拥有。
- [unify-domain-content-rendering](../unify-domain-content-rendering/proposal.md)、[unify-application-visual-system](../unify-application-visual-system/proposal.md) 与 flatten-reading-surfaces：沿用共享正文、卡片和折叠责任，不复制政策。

完整 MODIFIED 保留未改 Scenario。后续推广须按 Requirement / Scenario 合并相容差量，不覆盖其他 Change；计划 commit 与编码完成均不等于产品治理收口。
