## 1. Board 与 Session Rail

- [x] 拆分项目准备门槛、Board 与 Rail 请求和分区错误恢复。
- [x] 浏览器验证 Change 详情和已建立 Session 按身份恢复，不先挂载 Board，也不等待 Rail。
- [x] Board 使用可见 Stage 的索引查询和串行游标；移除隐藏项目预热与快照重建。
- [x] 在仓库层实测终态历史增长下的 SQL 和组装量，在浏览器验证独立首屏与失败重试。
- [x] 用真实 SQLite 验证 Session 历史增长，收窄单卡、详情 Session 子集与 Running Stop 查询。
- [ ] 实机测量原生页面耗时并体验真实 Agent 与恢复。

## 2. 普通 Change 与 Board 单点更新

- [x] 常规 Change 摘要事件直接更新单卡，并对在途读合并；验证零额外卡片和整列查询。
- [x] 有 Change 身份的通知定向唤醒 Coordinator；项目级恢复只枚举 Running。
- [x] 验证普通活动的有界 SQLite 读集、单卡更新、重复通知及已发布事件的传输漏通知恢复；完成独立 CR。
- [x] 用所属领域的活动投影和精确 Change 事件更新 Board。移除普通 Session 的直接刷新，联合 blocker 改走 Coordinator 的待决事实。

决议保存、迁移和自动推进由 [WorkRound 决议 delta](../workround-blocker-coordinator-73cbc5969214/tasks.md) 单独交付。

## 3. 验收

- [x] 运行 OpenSpec strict、Scenario coverage、受影响的定向实现检查和独立 CR，记录查询量和待实机验证范围。

初始批次查询基线（SQLite 夹具，终态 Change 历史从 80 增至 800）。后续读量见 [验证记录](coverage.md) 的各批实测。

| 路径 | SQL 语句数（80 / 800） | SQLite VM 步数（80 / 800） |
| --- | ---: | ---: |
| Board 首列旧快照路径 | 42 / 42 | 16,191 / 98,271 |
| Board 首列新路径 | 43 / 43 | 9,406 / 9,406 |
| Board 同列续页 | 45 / 45 | 9,459 / 9,459 |
| Board 独立计数 | 4 / 4 | 508 / 4,828 |
| Rail 当前窗口 | 72 / 72 | 14,074 / 14,074 |
| 普通 Change 单条摘要发布 | 42 / 42 | 7,082 / 7,082 |

这些是仓库层工作量，不能替代原生桌面耗时或 Session 历史增长证据。计数仍随匹配范围增长，已从首列卡片读取移出。

## 4. Board 后续读面

- [x] 项目变更列表首次展开才读取，显示加载反馈并在收起后复用当前页。
- [x] Board 首窗、续页与单卡摘要不读取 Definition 关联或传输 workspace 路径，精确操作保持真实定义依据。
- [x] 卡片点击后检查实际准入，按结构化原因显示阻碍弹窗，覆盖未执行的路径。
- [x] Project SQLite v43→v44 完成 Change 主表 owner 恒等列与索引迁移。
- [x] Project SQLite v45→v46 迁移 Session 行归属，并收口 Session 读连接校验。
- [x] Project SQLite v46→v47 迁移 WorkRound、提交、交接、播放控制和 blocker 表的行归属。
- [x] Project SQLite v47→v48 迁移其余 Work 表和门禁序号，并用源命令索引精确读取长操作。

## 5. 退役旧聚合与操作读取归属

- [x] 移除通用 Control 命令、客户端缓存、Core 快照和旧项目总览入口。
- [x] Draft 启动、返工、托管、历史 Action 与 Accept 只对账各自拥有的操作事实。
- [x] 证明区按可见性与当前 Change 依据读取。详情运行反馈消费 Coordinator 摘要，聊天 Ready 结果消费原操作来源。
- [x] 独立 CR 验证方向，并记录定向用例与 SQLite 读集。

## 6. Board 与整组读取退役复核

| 验收项 | 生产边界 | 状态 |
| --- | --- | --- |
| 项目库归属 | Project 连接打开时验证版本、归属和结构，热租用增加零 SQL，替换沿用关闭排空与文件身份保护 | SQLite 实测及独立 CR 通过 |
| 整组业务读取 | Action、WorkRound、Evidence、Candidate 与 Gate 独立读取，原子写事务只装入所需 owner，已登记历史导入按原格式验证并按 owner 写入 | 生产代码与可执行夹具零旧入口 |
| Coordinator | SessionController 提供提交后的活动事实，Coordinator 向外只提供当前轮次卡片状态，历史角色通知不读取卡片 | SQLite 与独立复核 |
| 卡片 | 身份、标题、阶段、revision、创建时间、当前阶段时间和 Draft 内容存在性；Running 另有播放、执行和等待状态 | SQLite 和前端类型检查 |
| 隔离 | 卡片无 Session、Turn、Rail、Action、Attempt 或恢复回执。正式轮次变化的 Rail 摘要独立组装，普通活动仅推状态差量 | SQLite 和定向前端检查 |
| 托管 | Done 与 Draft 标记由托管按可见身份批读，按提交事实推送；点击 Done 角标仅查询原 Accept 执行 | SQLite 和定向浏览器 |
| 工作区 | 常规 Board 打开不启动旧工作区请求，专门工作区消费者按需读取；卡片命令返回后使用定向通知 | 独立 CR 与定向前端检查 |

保留原启动恢复、工作区恢复与验收的精确操作入口。卡片按钮使用阶段文案，恢复分流在点击后由相应 owner 决定。工作区投影不再接受 Board 窗口。没有变化到正式持久数据格式。

## 后续批次

- [x] 补齐 Coordinator 控制发布并移除 Board 和 Header 的周期读。验证闲置请求、重复和迟到通知，并独立 CR。
- [x] 建立托管专用候选和单身份观察，拆开首屏摘要与队列，复核全部生产路径无 Session 穿透，验证启动竞态与实际查询量并独立 CR。
- [x] 按工作区及操作后回读退役旧 Project surface，验证各页面功能、查询量、旧入口零残留并独立 CR。

- [x] 托管定向修改按任务读取和保存，跨任务容量重排仍由托管调度器执行。
- [x] Session 队列仅读取消息、当前 Turn 和相关锚点。普通 Agent 讨论不再解码无关的历史 Action。
- [x] 可见讨论首开加载已显示的轮次历史，后续按提交的轮次 ID 更新。合并重复事件，恢复时重读适用范围。
