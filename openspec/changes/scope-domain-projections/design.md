## Context

Board、Rail、Header 是消费端。数据共用 Project SQLite 不授予跨领域读取。只在拥有事实的模块生成其投影；同一个事实只有一个写入 owner。借鉴 [List/Watch](https://kubernetes.io/docs/reference/using-api/api-concepts/#efficient-detection-of-changes) 的快照及缺口恢复语义，不引入 API server 或事件存储。桌面通知复用 [Tauri Events](https://v2.tauri.app/develop/calling-frontend/#event-system)；正文和历史保留已有按需读取。

## Decisions

| 数据域 | Owner 及权威 | 发布粒度和订阅者 |
| --- | --- | --- |
| Project | Project Registry：登记、准备、激活、关闭和可用性 | ProjectId；项目列表和外壳 |
| Session | SessionController：Session、Turn、消息、队列、普通交互及命令回执 | Rail 收单 Session 导航摘要；对话收当前 Session 增量；Coordinator 的推进只收绑定 WorkRound 的事实；Session 活动通知原样携带归属，Change 展示由订阅入口按归属筛选 |
| Change | Change Authority：标题、阶段、Definition、Attempt 归属及引用 | ChangeId；Board 收可观察卡片摘要或删除，打开的详情仅更新对应分区 |
| WorkRound | Coordinator：轮次、播放意图、等待原因和 blocker 决议 | ChangeId + AttemptId + WorkRoundId；Change 消费轮次状态，Coordinator 消费有意义的调度触发 |
| Evidence / Review | 证据和评审原 owner：证据、绑定、评审结果及其适用性 | ChangeId + AttemptId + 实体身份；验证区按需观察，历史结果与当前适用性区分 |
| Managed Execution | 各操作 owner：Start、Stop、Accept 等步骤、结果和错误 | ExecutionId 或原 CommandId；操作区和进度视图消费同一结算 |
| Runtime / Preview | 工作区、服务、进程与预览原 owner | Workspace / Attempt / Service 等实际身份；仅对应消费者 |
| 治理目录 | OpenSpec 与 Principles 原 owner，独立目录、版本及按需读取 | OpenSpec 按项目和条目；Principles 按适用范围和条目；只在相关导航、详情或显式操作读取 |

Host 使用类型化、带身份的进程内通知和现有 TaskSupervisor；同一轮次的可合并唤醒只保留一次待观察。写入提交并释放守卫后通知；不让命令等待订阅者完成。桌面使用既有 Tauri 小增量事件与有界命令快照，业务 revision 与投影同步游标分开。先订阅再读快照并暂存并发通知；旧结果不回退。界面漏通知只补读当前范围。执行漏通知使用已提交事实重新核对当前轮次，仍受原推进许可、重启暂停和去重约束。普通通知不可触发项目全扫描。需要读取跨域事实时调用 owner 的窄接口，不读取原始 Store 或透传整块数据。

Board 按可见 Stage 读取索引支持的分页；Rail 独立读取 Session 导航和实际消费的 Change 分组。每个游标链最多一页在途；后续页保留明确的加载更多动作。卡片、计数和分区各自展示读取结果。若既有索引和窄投影足够，不引入额外持久表。冷读取不预热项目基线或建立项目完整摘要；正常事件直接用单卡片摘要，跨列只校正受影响窗口。

## 分段施工与审查

以一条可运行的链路验证各领域如何接入，再扩到其他数据源。每段在独立代码审查后处理发现，确认责任方向与查询证据后才进入下一段。细节见 [分段推进](rollout.md)。

## Verification

批次一记录：从项目准备就绪到首列卡片，以及 Rail 独立首屏；对比少量与大量无关历史、单列第二页、隐藏列、部分读取失败和路由切换。记录实际 IPC 读取、SQL 语句及扫描量（或 VM steps）、组装身份与表类别；验证零全项目摘要重建或预热、零 Session 回执和零 Git/OpenSpec 检查。计数聚合的范围独立记录。

批次二独立记录：普通 Change 状态变动的读取身份、SQLite 工作量与 Board 更新数；分别覆盖正常发布、重复通知和漏通知后的有界恢复。

决议链路由 [WorkRound blocker delta](../workround-blocker-coordinator-73cbc5969214/proposal.md) 单独记录：相同决定在少量与大量无关 Change 下的 Session 查询数、读取 Change / WorkRound 身份、Board 通知与刷新数；用真实持久事实验证重复提交、全部与部分决定、在途 Turn、暂停、丢通知及重启。浏览器 IPC 夹具只证明调用与显示，不代替真实 SQLite 和 Agent / Host 证据。

Project SQLite 的行级项目身份单列为存储迁移。单项目库里与 owner 恒等的 ProjectId 不再逐行持久化。下一批以同一依赖组为单位盘点列、外键、唯一约束、索引、查询和持久 JSON，按实际过滤与排序重建索引，通过库的 owner 投影对外 ProjectId。跨项目的应用级记录与真正的跨项目引用按原语义处理。迁移使用相邻 Project SQLite 版本，在验证旧行归属后原子更新数据与版本，按实际旧库验证失败、重启和业务回读。

## 托管与工作区收口

项目激活让托管先恢复配置、活动关系和待结算操作。托管自己的队列 revision 变化时再换该快照，已提交的单 Change 通知只观察对应任务。Ready 排序复用已观察的身份，项目内同一时间只派发一个托管验收 worker，实际受理仍在原 owner 复核。准备标记保存只唤醒候选选择，Board 按可见身份读取角标。Board 及 Rail 不等待托管恢复。Coordinator 对上提供工作是否在途、是否等待人工及控制状态，Session 读取留在 Coordinator 和 SessionController 之间。项目打开保存重启暂停时解除退役 Advance、Continue 的活动关联，保留原记录与结果。现行操作结果未知时继续保留原身份和名额。

保留实际窗口重新可见、订阅建立和已观察序号缺口的有界恢复。移除 Board、Header 与共享投影的固定周期读。工作区按当前页面和操作身份读取，项目设置和治理导航使用明确 Session 空间，Preview 使用当前 Attempt，打开既有讨论使用 Change 会话家族，进入已知会话使用 Session 身份。原项目通用聚合集合和 IPC 注册退役。
