# 升级与退出的责任边界

## 根因及顺序

1. 注册 Project 的 Git discovery 在准备前调用当前格式验证与 AuthorityReader。v30 被拒绝并留在全局 discovery 门禁中，而 30→31 的 Definition retirement 需要同一 Git 写入门禁。先修复发现，不能跳过版本所有权或将未知来源判空。
2. 退出观察超时消费等待通道；后台 owner 仍运行，外层汇总无法收到原结果。AwaitingDecision watcher 使用 idle 快照调用 retry 并重新运行整轮；其 Preview reconciliation 枚举所有 Project/Attempt 后再次请求停止，不是原实例观察，必须删除。原 10 月修订移除了这条重发路径。11 月裁决要求 Host 在等待决定期间继续接收同一有效轮次的最终结果。
3. Project stop 遍历全部历史 Session 的 family、reconcile 与 transport，即使没有尚存工作。止于相同 Project stop 链，保留所有真实 owner 与持久未完成事实。
4. 无 Turn child 的启动失败存于既有 last_error，关闭连接的观察写入 None 会清除此业务事实；重复取消又重新写失败。现有 managed child result 仅适用于可证明的受管来源，不能假定所有旧 child 都有它。

## 方案与复用

### 准备前 Git discovery

在 storage-compatibility 拥有的 v30 精确来源验证入口完成验证，提供仅用于 Git recovery 的窄读取；原 Authority 恢复查询与 pending 判定仍是唯一规则，读取必须同时包含 receipt 和所属 Change 的业务状态。确认 v30 的 Change 投影使用相同结构后复用此查询；若不相同则使用明确的历史投影适配到同一 pending 判定，不通过当前类型默认值猜测。保持原 publication/owner 验证，不允许普通业务读取旧库。保留原有全局 discovery 和 workspace fence；错误和未知来源不能绕过。先覆盖有 Prepared、已结算但业务未决、失败、无冲突与多项目的情况。

### 退出等待

沿用 init 的 Shutdown、ExitCoordinator 和资源 owner API，删除 AwaitingDecision 的自动 watcher、其 idle 快照判断及专属 Preview 全量重扫。观察到期后提供 Human 选择。同一有效请求与轮次若收到确认全部结清的原回执，记录成功并完成退出；部分回执或实际失败保留原诊断，显式 retry 继续使用现有路径。现有 retry 可能重扫仍在途资源和重复请求关闭，原结果继承与 Current 更广的剩余资源要求未在本次解决，必须在验证及交付中明确。无需新状态或第二关闭控制面。

### Project 停止集合

在停止准入围栏成立后，复用 Session index 和现有 owner registry，批量确定：活动 Turn/transport 的真实 owner；持久未完成 Turn、队列或其 receipt；终态展示待处理 receipt 不算退出工作，保留原事实供既有恢复路径使用；以及关闭 parent admission 后仍有已接纳未派发 child/followup 的 family。先通知已接纳工作，再等待已有 start 栏位排空，之后读取权威未完成集合；不能由 disconnected 或 Change stage 推断无工作。对 transport 只关闭已注册 owner，并对确需更新的 durable Session 一次结算；对未完成 family 沿现有取消路径处理。保持停止失败和恢复语义，未知范围不能静默忽略。

### 子任务失败事实

继续使用现有 last_error 作为无 Turn 子任务的启动失败事实，不新增持久字段、状态或数据版本；连接关闭时对该场景保留原失败，取消先检查该业务事实并保持幂等。受管结果仍按既有事实处理。此前已被清空且缺少可证明结果的历史记录不能凭阶段猜测或伪造，应如实保留未知并由真实事实决定；验证包含这类来源与有事实的来源。此设计仅调整现有字段写入规则，若施工发现需要新增持久语义，先重新评审与登记相邻版本转换。

## 文件所有权与验证

当前执行者独占 Spec、实现、测试和证据；父 Agent 审核，独立 CR 只读。project_execution_stop.rs 当前 800 物理行；修改使行为文件达到 900 时先按停止资源选择与执行收束的职责拆分，保留依赖方向和恢复行为。使用 targeted tests：v30 原状态/未决恢复/未知来源、等待决定与自动重跑入口移除、queue/pre-dispatch/receipt/真实 transport、历史批量、无 Turn child 失败及重启。执行 OpenSpec 校验和 Scenario coverage 及必要编译，不运行全量套件；真实数据升级、原生退出和真实 Agent 分层记录，不以 fixture 代替。真实数据与 GUI 由父 Agent 协调。参考 Tokio graceful shutdown：通知停止与等待原任务完成分离；不用平行退出控制面。


### Session 启动恢复的工作集

`load_project` 复用已有 `read_project_snapshot` 完整装载 Session、Definition plan、关联及 preparation reservation，再执行原重启收束与提交校验。避免为空投影猜测默认或绕过并发校验；无需数据版本变更。此前只读快照和 scoped reader 已采用该装载顺序。
