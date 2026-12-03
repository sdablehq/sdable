# Scenario coverage

本表覆盖本版三份 delta 的全部 84 个 Scenario，仍是验证责任映射而非逐项通过证明。实现、独立审查与实际运行结果见 [verification.md](verification.md) 的最新记录；原生与 Provider 未闭环。上一版试作结果仅保留历史证明范围，未改 Current Scenario 保留原绑定。

Core / Host 单元测试默认邻近 owner，集成与浏览器测试沿用 quality/，完整套件与构建使用现有 Catalog。表中若多个 Scenario 由同一最小用例覆盖，应复用该用例，不为逐行覆盖重复验证同一事实。禁止以手写 DTO 代替真实生产者到数据库 / Host 的合约证明。

| Capability | Requirement / Scenario | 验证责任与方式 | 本版状态 |
| --- | --- | --- | --- |
| change-event-history | 历程由有界只读接口统一提供 / 分页与跨页关联 | Core 节点 / raw / 子页版本与归属测试；Host 错误透传；浏览器 Delete 后清页 | 已接线；分层证据见验证记录 |
| change-event-history | 历程由有界只读接口统一提供 / 纯读取与迟到响应 | Core 只读查询不写入；Host → UI 迟到 Change / version / generation 围栏 | 已接线；分层证据见验证记录 |
| change-event-history | 历程由有界只读接口统一提供 / 新旧历史入口切换 | 生产接口消费者回归；旧组合页、旧扫描、当前 Action 回填及兼容入口零残留 | 已接线；分层证据见验证记录 |
| change-event-history | 历程由有界只读接口统一提供 / 超大行动的主线与内部过程独立分页 | 真实 action_facts 生成 300+ 事件；SQL 节点列表和步骤 / 成员独立续页；浏览器展开 | 已接线；分层证据见验证记录 |
| change-event-history | 历程由有界只读接口统一提供 / 隐藏事件不消耗主线页容量 | 大量 hidden/detail 夹在两个 main 之间；查询轨迹只取节点索引，空主线保留 raw 入口 | 已接线；分层证据见验证记录 |
| change-event-history | 历程由有界只读接口统一提供 / 步骤成员和执行关联超过单页 | 同 node / execution 101+ 成员或步骤实际分页，页边界无重复、无截断；Host 传递 | 已接线；分层证据见验证记录 |
| change-event-history | 对象事件与回执原子提交 / 创建或修改成功 | 真实 Change / Action 事务提交后同时回读对象、事件、投影与原回执 | 已接线；分层证据见验证记录 |
| change-event-history | 对象事件与回执原子提交 / 任一写入失败 | 所属事务故障注入；对象、event、sequence、receipt 与三类投影均无部分提交 | 已接线；分层证据见验证记录 |
| change-event-history | 对象事件与回执原子提交 / 提交后通知失败 | 实际提交成功而通知失败后只读回读；不重复执行、无后台补写 | 已接线；分层证据见验证记录 |
| change-event-history | 对象事件与回执原子提交 / 本地跨对象提交 | 沿用现有跨对象事务用例，增加所触及历史投影的一致性断言 | 已接线；分层证据见验证记录 |
| change-event-history | 对象事件与回执原子提交 / 摘要维护失败回滚整个事实提交 | node / member / step 各写入失败点与幂等重试，重开只见最近完整事务 | 已接线；分层证据见验证记录 |
| change-event-history | 事件记录精确内容且保持不可覆盖 / Draft 保存后继续修改 | 基线后真实多次 Draft 保存，原历史正文 / revision 与投影可核验 | 已接线；分层证据见验证记录 |
| change-event-history | 事件记录精确内容且保持不可覆盖 / 材料或事件版本不可读 | 原事件版本 / 材料验证错误经 Host 返回；不读当前值替代、不改原件 | 已接线；分层证据见验证记录 |
| change-event-history | 事件记录精确内容且保持不可覆盖 / 决策被后续版本替代 | 原决定源与新展示事件共同回读，替代必须来自真实关系 | 已接线；分层证据见验证记录 |
| change-event-history | Delete 原子清理历史并保留终态事件 / 删除完成 | Delete 真实完成生产路径；raw 与三关系只留唯一 Deleted 节点，sequence 不归零 | 已接线；分层证据见验证记录 |
| change-event-history | Delete 原子清理历史并保留终态事件 / 清理或最终提交失败 | 沿用清理与并发材料用例，新增投影清除失败的原子性，不扩大材料规则 | 已接线；分层证据见验证记录 |
| change-event-history | Delete 原子清理历史并保留终态事件 / 重复删除与迟到结果 | 正常 Delete 重放 / 迟到结算，以及基线前 Deleted 已清理的业务回执重放 | 已接线；分层证据见验证记录 |
| change-event-history | Remove 清除内容并收窄完成回执 / 移除后读取或重放 | Remove 后新旧读取入口无正文或投影，原请求只返回无内容结果 | 已接线；分层证据见验证记录 |
| change-event-history | Remove 清除内容并收窄完成回执 / 移除后的迟到写入 | Remove 后真实晚到写入拒绝，不复活节点、stream 或原身份 | 已接线；分层证据见验证记录 |
| change-event-history | 显式转换保留事实并标识历史缺口 / 旧资料只有部分历史 | 保留既有转换绑定；本次基线缺口单独验证，不伪造可证明旧事实 | 已接线；分层证据见验证记录 |
| change-event-history | 显式转换保留事实并标识历史缺口 / 转换中断或未完成提交 | 现有维护 / pending 合约与本步提交中断，不丢请求、不重放业务 | 已接线；分层证据见验证记录 |
| change-event-history | 显式转换保留事实并标识历史缺口 / 转换成功后重新启动 | 目标业务对象与回执回读；旧路径拒绝；第二次启动无再清理 | 已接线；分层证据见验证记录 |
| change-event-history | 决策历史复用持久回执并保持不可覆盖 / 历史版本再次读取 | 基线后新决定多版本；原源及适用性保留；基线旧副本不读取回填 | 已接线；分层证据见验证记录 |
| change-event-history | 历史展示映射穷尽覆盖源事件与 Action 类型 / 新增源事件漏配 | 隔离副本修改真实 HistoryData 或删除必填时间政策，正常 Rust 构建必须失败 | 已接线；分层证据见验证记录 |
| change-event-history | 历史展示映射穷尽覆盖源事件与 Action 类型 / 新增 Action 漏配 | 隔离副本修改真实 ActionKey 或删除必填时间政策，正常 Rust 构建必须失败 | 已接线；分层证据见验证记录 |
| change-event-history | 历史展示映射穷尽覆盖源事件与 Action 类型 / 显式隐藏仍需登记且原件可读 | Core 正常 agentTurn hidden；raw 同版本分页 / 原件读取仍可达 | 已接线；分层证据见验证记录 |
| change-event-history | 历史展示映射穷尽覆盖源事件与 Action 类型 / 存量事件含未知类型或不支持的版本 | 新格式未知 kind / key / version 的实际解码错误；Host 与 UI 保留原原因 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / 瞬时类型统一展示结束时间 | 同一 instant 类型快慢及成功 / 失败 / 取消，经物化回读保持类型和真实结束 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / 长程类型额外展示实际耗时 | 同一 longRunning 类型快慢与结果矩阵，实际 SQL 回读与 UI；真实 Agent 独立验证 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / 未记录结束保持历史片段 | 无结算及基线缺起点，持久投影与 UI 不推测运行中或成功 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / Human 介入打断压缩 | 真实执行 → Human 请求 / 回答 → 后续结果；SQL / Host / 完整 Detail 顺序 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / 同类型重试或并行执行 | 不同 executionId、真实 supersedes 与交错序列；不按类型或时间合并 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / 缺失或不可比较的时间 | 缺起止、逆序、不可比较来源；真实字段保留、无补零或借用其他段时间 | 已接线；分层证据见验证记录 |
| change-event-history | 历史聚合保留执行身份与关键介入 / 同一步骤再次执行或缺少起点 | 真实周期 / 无起点片段的步骤索引、状态更新与独立分页 | 已接线；分层证据见验证记录 |
| change-event-history | 历史主线筛选保留决定与不利事实 / 正常明细行动不占据主线 | previewCapture / admitEvidence 及独立材料，生产到数据库读取的政策一致性 | 已接线；分层证据见验证记录 |
| change-event-history | 历史主线筛选保留决定与不利事实 / 隐藏行动出现失败或 Human 请求 | detail / hidden 提升、失败封存、后续成功；Agent 不利路径另记证据 | 已接线；分层证据见验证记录 |
| change-event-history | 历史主线筛选保留决定与不利事实 / 历史失败与原始决定再次阅读 | 原正文 / 适用性与只读重试，UI 不产生当前 attention 或恢复操作 | 已接线；分层证据见验证记录 |
| change-event-history | 历史来源投影保留真实操作责任 / Human 发起后由系统推进 | 原 actor 与操作侧别分离，真实决定不复制，Host / Detail 投影核对 | 已接线；分层证据见验证记录 |
| change-event-history | 历史来源投影保留真实操作责任 / 系统提出请求且 Human 回答 | 精确 execution 关联和单边事实；两侧顺序及独立关联分页 | 已接线；分层证据见验证记录 |
| change-event-history | 历史来源投影保留真实操作责任 / 创建编辑或旧记录缺少行为来源 | 真实未记录 actor 的新事实 / 基线后片段为中性，禁止当前对象回填 | 已接线；分层证据见验证记录 |
| change-event-history | 物化历史投影由原事件事务维护 / 原始事实和摘要同时可读 | 真实 append / import / action 生产路径，提交后 raw、node、steps、member 同时回读 | 已接线；分层证据见验证记录 |
| change-event-history | 物化历史投影由原事件事务维护 / 基线后的步骤只有类型没有历史起点 | 保留 Action 跨基线后执行真实 action_facts；key 来自新事件，actor / 起点仍未知 | 已接线；分层证据见验证记录 |
| change-event-history | 物化历史投影由原事件事务维护 / 步骤缺少类型或同执行类型冲突 | 生产者必填契约、真实解码和同执行冲突的事务拒绝；Host 结构化原因 | 已接线；分层证据见验证记录 |
| change-event-history | 物化历史投影由原事件事务维护 / 投影格式不可读 | 实际 owner 读取错误经 Host / UI 透传，SQL 轨迹证明没有 raw 扫描回退或写修复 | 已接线；分层证据见验证记录 |
| change-event-history | 节点顺序与分页游标不受原始批次影响 / 超过一百条进展后仍是同一节点 | 300+ 事件；raw / node / steps 页大小 1、30、100 最终相同 ID / 顺序 / 结果 | 已接线；分层证据见验证记录 |
| change-event-history | 节点顺序与分页游标不受原始批次影响 / 翻页期间新进展和新节点到达 | 读第一页后提交更新及新 main；旧游标续读无漏项、by-id 刷新不重读全部历史 | 已接线；分层证据见验证记录 |
| change-event-history | 节点顺序与分页游标不受原始批次影响 / 隐藏片段延迟提升 | 先产生长 hidden 片段且用户已经翻页，再提交失败 / Human；新 main 出现在提升位置 | 已接线；分层证据见验证记录 |
| change-event-history | 节点顺序与分页游标不受原始批次影响 / Human 同事件提升保持稳定先后 | 同 sequence slot 0 / 1，limit=1 翻页；Human 后结果为新段，前段不改 | 已接线；分层证据见验证记录 |
| change-event-history | 节点顺序与分页游标不受原始批次影响 / 交错执行与失败后成功不覆盖前段 | A / B 交错、失败后成功、已封存正文 / 时间不变，步骤不跨段错误配对 | 已接线；分层证据见验证记录 |
| change-event-history | 节点顺序与分页游标不受原始批次影响 / 读到末尾后新节点可被发现 | SQL + 完整 Detail：读完 40 节点后追加第 41 个独立节点，空主线后首节点及一次超限尾页；无重置、无跳读、无循环预取 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 工作空间共用内容边界与只读阶段层级 / 切换和窄窗口阅读 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | 工作空间共用内容边界与只读阶段层级 / 内容层级与阶段线 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | Description 原地编辑并沿用文档内容边界 / 描述原地编辑与文档一致边界 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | 运行阻塞与历史决定分区阅读 / 当前阻塞与历史执行记录分区 | 保留 Current 场景主体；2026-10-17 同步共享 Blocker 标题、内部留白与条目边界，复用现有回归及页面核对 | 本轮范围与既有测试失败见 [Blocker 标题与分隔层级验证](../align-evidence-review-contract/verification-blocker-hierarchy.md)；原历史结果不变 |
| change-workspace-presentation | 工作区按需统计占用并展示真实资源采样 / 运行时、日志与产物占用 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | 工作区按需统计占用并展示真实资源采样 / 首次运行前和服务停止后保持资源图表位置 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | 运行阻塞与历史决定分区阅读 / 历史决定的推进阅读 | 生产 Core DTO 到完整 Detail 外壳，中央轴 / 两侧 / 时间 / 正文；原生与 Provider 独立观察 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 预览工具栏按导航和操作分组 / 单排预览控制 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | 工作空间共用内容边界与只读阶段层级 / 讨论内容直达共享 Header | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| change-workspace-presentation | 记录卡片保留完整轮廓与稳定阅读状态 / 明暗主题下辨认四周边界 | 完整 Detail light / dark / 自定义主题计算样式与截图；原生观察另记 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录卡片保留完整轮廓与稳定阅读状态 / 展开步骤与重要正文 | 新子页接口到正文 / 步骤行，默认原因 / 决定、原件展开、键盘与可达性；浏览器几何核验展开 / 收起及单节点的卡片中心、起点前延伸与末端截止 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录卡片保留完整轮廓与稳定阅读状态 / 刷新和失败后继续阅读 | 真实有界刷新、各槽失败 / 版本失效；保持 focus、open、DOM 锚点，禁止业务恢复 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录卡片保留完整轮廓与稳定阅读状态 / 窄窗口及键盘阅读 | 完整 Detail 的容器宽窄、减少动态效果、键盘和无 hover；宽窄记录页几何核验节点居中与首尾连线；原生另记 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录读取随可见页签激活并保持局部续读 / 未选记录时不加载历史 | 完整父级导航下记录所有历史命令，隐藏状态调用为零；首激活仅当前视图一页 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录读取随可见页签激活并保持局部续读 / 页签往返保留缓存并有界刷新 | 隐藏通知 / 在途响应 / 返回刷新计数和 query 归属；不预取全量已加载页 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录读取随可见页签激活并保持局部续读 / 尾页失败只重试原续读 | 主线、raw、步骤及成员分别失败，保留原 cursor / 内容 / 展开；重试只对应页 | 已接线；分层证据见验证记录 |
| change-workspace-presentation | 记录读取随可见页签激活并保持局部续读 / 稳定节点更新时保留阅读锚点 | 实际 stage-book 滚动容器记录节点偏移，更新高度与续页后保持焦点和可见偏移 | 已接线；分层证据见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / 执行已确认的升级计划 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / 来源变化或暂存转换失败 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / Project 停写期间的新 Session 队列操作 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / Project 停写覆盖尚未派发的子代理 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / 已登记配置锁随原始集合保留 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / 已发布 Project 保留准备与导入元数据 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / 发布元数据损坏或来源含未知条目 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 数据升级显式准入并在备份副本上完成 / 首次运行与缺失旧数据分开判断 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 升级与恢复保持既有业务事实 / 迁移历史与完整对象 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 升级与恢复保持既有业务事实 / 旧程序打开新数据或恢复备份 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 升级与恢复保持既有业务事实 / 迁移包含未决 Agent 与子任务记录 | 完整 MODIFIED 保留的 Current Scenario；沿用现有 Catalog 绑定与受影响回归，不新增同义用例 | 未改 Scenario；回归结果见验证记录 |
| storage-compatibility | 未发布历史摘要切换使用明确的开发期基线 / 支持来源只清理旧展示历史 | 真实 layout 6 生产库到 7；清理白名单、stream 边界、全部非展示业务 payload 不变 | 已接线；分层证据见验证记录 |
| storage-compatibility | 未发布历史摘要切换使用明确的开发期基线 / 清理或新结构提交失败 | 新建表 / 清理 / 版本 / 验证 / 发布前故障与进程重启，最近完整来源保留 | 已接线；分层证据见验证记录 |
| storage-compatibility | 未发布历史摘要切换使用明确的开发期基线 / 已提交后响应丢失与二次启动 | 提交成功后丢响应，再创建新历史并重启；不重复清理或提升 version | 已接线；分层证据见验证记录 |
| storage-compatibility | 未发布历史摘要切换使用明确的开发期基线 / 基线之前的已完成删除重放 | 真实 Delete 成功 → 基线 → 原 command 重放，原业务结果一致且无新 event / effect | 已接线；分层证据见验证记录 |
| storage-compatibility | 未发布历史摘要切换使用明确的开发期基线 / 历史格式验证不随目标版本漂移 | 旧源 / 连续步骤 / completed backup 与原 validator；layout 6 仍 Session 18、旧 schema 不要求新表 | 已接线；分层证据见验证记录 |
| storage-compatibility | 未发布历史摘要切换使用明确的开发期基线 / 新建数据与清理后缺口读取 | 新库直接当前格式；清理后空 stream 有真实缺口；首个新事件续 sequence，旧游标拒绝 | 已接线；分层证据见验证记录 |

## 执行与证据分层

- 方案：三个相关 Change strict、Scenario 计划逐项覆盖、完整 MODIFIED 的 Current Scenario 保留、32 / 13 源政策、内部链接和精确暂存审查。
- 存储：真实来源 layout 6 的相邻 6→7 生产步骤、业务 payload 保留、失败原子性、响应丢失、二次启动及 completed backup；旧转换结果不能随新目标漂移。
- Core：真实事件生产、同事务投影、SQL 节点查询、各自分页、身份 / 时间 / 失败语义与结构化错误；读取量检查针对实际查询，不冻结源码字节或调用写法。
- Host / UI：生产者返回的 DTO 和错误到真实消费者；browser fixtures 只证明界面，不证明存储或 Provider。隐藏查询、独立错误及 DOM 阅读锚点必须实际观察。
- 原生 / Agent：打包、原生 UI、真实 Provider、新历史与重启回读分别记录。使用既有验收路径及已授权的数据范围，不伪造 Human 确认或 Accept。

Current Catalog 只承接 Current Scenario；本版 Proposed-only Scenario 使用该表追踪并复用相关执行入口，不提前伪装成已推广 Current 增加绑定。后续正式推广时再合并相容差量与 Catalog 关系。

已知旁路 Catalog 失败保留原结果，不修改断言、跳过或移出检查。方案 / 编译 / fixture / Agent 声明 / commit 均不代表 Current 成立、Ready、Human Accept、合并或发布。


## 2026-10-07 节点居中与首尾主轴

本次仅调整记录页现有 Grid 与连线伪元素：节点随卡片垂直居中；连线按条目连接，第一个已显示节点前保留向上延伸，最后一个节点处截止。未增加历史事实、状态或查询入口。

- 浏览器几何观察 16 / 16 通过：1200px、600px 下的多节点展开 / 收起、单节点、首屏 30 节点、续页 60 节点和空主线；卡片与节点中心偏差均为 0，连线连续，末端停在节点中心，无横向溢出。复用现有 `change-history.spec.ts` 的 fixture 正文并从 `apps/desktop` 解析实际组件；观察数据与两张已检查截图位于 `.test-results/history-axis/geometry.json`、`1200-collapsed.png`、`600-collapsed.png`。
- 现有记录页浏览器回归在隔离副本中 34 / 34 通过（28.9s）；仅适配源码与依赖解析位置，原断言不变，报告位于 `.test-results/history-axis/regression/results.json`。未新增产品测试或修改原有测试入口。
- 原始入口聚焦回归实际为 1 failed：fixture 仍从仓库根目录解析 `react`、`react-dom/client` 与旧 `./src/features/projects/ExecutionDecisions`，在构建 fixture 时失败，未进入布局断言。失败 trace 保留于 `.test-results/history-axis/fixture-attempt/`；未修复此范围外入口问题。隔离副本组装时的 CJS / ESM 导入失败亦不计作已执行测试。
- `openspec validate refine-change-history-projection --strict --no-interactive --json` 通过；逐条对照 delta 与 coverage 为 84 / 84；源码尺寸检查通过，样式文件 207 物理行。
- `frontend-build` Catalog run `2026-10-07T07-15-38-916Z-079d9ee4` 为 2 steps passed / 1 failed：TypeScript（13 projects / 742 sources）、生产构建和质量产物边界通过；最后的 JS chunk 门禁失败，`desktop-CFxl9dWy.js` 为 510.44 kB，超过 500 kB。修改前 run `2026-10-07T07-02-09-191Z-a1fb5e5e` 已有相同的 510.44 kB 超限。未改门禁、拆包或其他工作区改动；不将该 Catalog 结果记为通过。
- 以上证明浏览器中的记录页布局与既有交互；未执行原生 App 或真实 Provider 验收，也未推广 Current、推断 Human Accept 或发布。

「当前阻塞与历史执行记录分区」及「无当前 attention 不展示阻塞分区或高亮」的 WorkRound 历史改动由 `WorkRoundBlockerPanel.browser.vitest.test.tsx` 覆盖。最后一项决策后历史仍可展开，进入高亮退出。

普通持久 blocker 运行页回归由 `ChangeRuntimeRevision.browser.vitest.test.tsx` 验证：实际点击处理后同一 DOM 条目折叠、倒序、重新进入时回读答复、普通 Modal 排除，以及接续重试成功后保留历史。`durable_interaction_tests.rs` 验证同一 Change 从持久记录读取原阻塞、结果、来源 Turn 时间及原顺序。
