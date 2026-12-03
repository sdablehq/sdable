# Attempt Tilt 编排边界设计

状态：Proposed，仅完成设计；产品约束见本 Change 的 delta 与引用的 Current Spec。下列接口为内部 Rust 目标合约，尚未实现，也不新增 Agent 参数或持久 Schema。

## 1. 结论与最小责任边界

收紧现有 workspace_tilt 为“Attempt 服务编排监督模块”。一个运行范围对应一个 Project 下的一个 Attempt、一份冻结 Service 图和一代 Tilt 运行材料。模块负责这一范围从启动、观察到确认释放的技术闭环。

不先拆独立 crate。先消除跨模块半成品输入、调用顺序和全局静态测试共享；只有依赖方向已清晰且出现独立构建消费者时才评估 crate。文件数量不是验收标准。

| 边界 | 拥有的事实与行为 | 继续由其他 owner 承担 |
| --- | --- | --- |
| Core / Preview Host 编排 | Change/Attempt 准入、冻结 Basis、Workspace preparation、操作围栏、Agent 静默等待、自动化租约、RuntimeStore 与 ActionExecution 持久投影 | 不拼 owner 路径、不直接组合 recover/disable/kill |
| Attempt Tilt 监督模块 | generation、私有运行材料、owner lease、Tilt 及 worker 编排归属、整组停止顺序、运行观察、技术恢复 | 不确认 Definition/Ready/Accept，不编辑 Service 配置，不删除项目数据 |
| Tilt | local_resource 调度、首次依赖就绪门禁、worker 进程运行和 disable | 不决定 Core 生命周期，不定义业务 Service readiness |
| workspace worker + Provider/Bundle | 冻结 Service 的执行内容、readiness 与专属观察；资源经 Host owner 登记和回收，worker 发布当前 generation 观察 | 不改 Core/Host 业务事实，不接管其他 Attempt，不独占最终回收实现 |
| UI / Agent | 通过现有 Preview 能力表达意图、读取 Host 投影 | 不调用底层 Tilt CLI，不自行维护第二份运行状态 |

监督模块按 [Preview 独立回收方案](../guard-preview-bundle-uninstall/design.md) 调用随 Host 交付、与 Bundle 配置形状无关的通用资源 owner，核验并关闭已登记执行单元及处理其私有目录。Bundle 保留专属配置、执行内容、readiness 和运行器内部的正常级联关闭；其协议或材料缺失不再是关闭已登记进程的前提，Host 不预装 Web 容器清理器。异常退出后未登记且脱离进程组的后代不属于该回收保证。本协调为 Proposed，不表明原生或真实 Agent 验收已经完成。

## 2. 已核实的代码依据与问题归组

| 证据 | 含义 | 状态 |
| --- | --- | --- |
| attempt_runtime_lifecycle 构造空 directory；workspace_tilt 原先先 claim 后分配目录 | 调用请求与完整运行材料混用，引出首次 owner Validation | 已用执行回归复现，并在相邻 Change 修复 |
| 旧 fixture 预填绝对 directory | 测试替模块补了必需步骤，无法覆盖真实首次调用 | 已修复 fixture 并执行普通及真实 Tilt 回归 |
| preview_lifecycle::stop_runtime_binding 与 preview_runtime::remove_runtime_binding_if_present 各自组合 recover、stop_resource、Provider stop/remove | 调用方必须理解内部技术顺序；停止闭环没有完整封装 | 静态边界事实；本提案拟收敛 |
| exit 使用 project_preview_runtime，project_execution_stop 的部分 owner inventory 使用全局 preview_runtime_root | 同一身份检查的 root 来源分散 | 静态一致性风险；尚未通过运行测试确认额外用户症状，不在本次缺陷修复中宣称已解决 |
| PreviewProviderRegistry::logs 反向调用 workspace_tilt::logs | Provider 执行边界兼任跨层日志汇总 | 拟将汇总归回 Host 投影入口 |
| workspace_tilt 的 SESSIONS 为全局静态表，observe 逐 binding 执行 | 单元与多实例恢复测试难以完整隔离上下文 | 拟由 Host 显式持有监督对象 |

检索边界包括 workspace_tilt/ownership/launch/progress、workspace_worker、preview_provider、PreviewController、Preview 启停、Run/Resume、项目/应用退出、删除及失败补偿。没有扫描或改写无关 Agent/Git 执行实现。

## 3. Tilt 的实际语义与取舍

| 官方语义 | 对 SDable 设计的约束 |
| --- | --- |
| local_resource 的 serve_cmd 管理长期进程；缺少 readiness probe 时进程启动即可被 Tilt 视为 ready [1] | 保留 worker readiness probe，只有 Provider 确认的服务观察可形成 Service Ready |
| resource_deps 在本次 Tilt 生命周期内等待依赖至少首次就绪，不持续保证最新版本或自动级联重启 [2] | 继续使用 Tilt 启动调度；监督模块保留既有分支失败投影，不另建持续依赖调度器 |
| disable 停止进程并移除资源对象；enable 会重建并启动；禁用依赖不会自动禁用消费者 [3] | 整组停止必须显式按冻结图逆序收束，disable 成功不等于 Provider 清理已确认 |
| manual trigger 控制是否自动更新 [4] | 不把它包装成服务挂起，也不按用户举例新增 pause |
| UIResource 是面向 Tilt UI 的过渡性结构 [5] | 本轮不改用它作为 SDable 的持久状态权威；既有 worker 观察仍是服务事实来源 |
| 仓库已经有 ManagedJson/WriterLease、PID gate 与 control_plane::process，且 active Change 规划统一进程执行 | 保留这些协议；只在现有进程边界接入监督，不自造通用 Actor、任务库或恢复框架 |

[1]: https://docs.tilt.dev/local_resource.html
[2]: https://docs.tilt.dev/resource_dependencies.html
[3]: https://docs.tilt.dev/disable_resources.html
[4]: https://docs.tilt.dev/manual_update_control.html
[5]: https://api.tilt.dev/interface/ui-resource-v1alpha1.html

## 4. 对外接口

Host 持有唯一 TiltSupervisor。Project 激活 owner 以已接纳的 Project 身份及 resources/runtime 建立项目绑定视图；这些视图共享同一个监督对象，不新建 Session 表。运行入口以 Project + Attempt 定位，不能在调用点选择全局或项目 root。

绑定上下文在项目关闭前由现有退出协调完成收束。测试用临时 Project 上下文构造独立监督对象；生产上下文只能经已有 ProjectData 边界生成。

    project_tilt.start(request, report) -> Result<service observations, ErrorInput>
    project_tilt.stop(request, report) -> Result<stopped observations, ErrorInput>
    project_tilt.inspect(basis, bindings) -> Result<AttemptObservation, ErrorInput>
    project_tilt.logs(attempt, cursors) -> Result<Vec<LogBatch>, ErrorInput>
    project_tilt.metrics(attempt) -> Result<Option<Metrics>, ErrorInput>

| 接口 | 输入 | 输出与完成条件 |
| --- | --- | --- |
| start | StartRequest：冻结 AttemptRuntimeBasis、Core 已构造并持久投影的 bindings、WorkspacePreparation、Host 解析的 tilt_binary 与 node；现有进度接收方 | 返回真实服务观察；同 Basis 的已就绪运行经核查后复用；其他情况内部核查及收束旧代再启动。返回观察不意味着所有服务 Ready，Host 按既有状态决定动作结论 |
| stop | StopRequest：同一 Attempt 的冻结 Basis、现有 bindings、Host 解析的 Node；既有进度接收方 | 一次收束整组图。正常运行、仅有 owner 的重启后情况和部分失败走同一入口；全部 worker/Provider/监督资源确认释放后才能返回整组 stopped |
| inspect | Core 的冻结 Basis 与当前 bindings 的只读快照 | AttemptObservation 仅含现有服务观察和可推导的 cleanup_required；不足以证明当前 ready 时返回 Unknown 或原类型诊断。owner 未解决或损坏不能变成无需清理 |
| logs | Attempt 身份和既有 LogCursor | 只读取所属 generation 的 Tilt stdout/stderr；复用 LogBatch 与游标，不开新订阅协议 |
| metrics | Attempt 身份 | 有界采样已有受管进程树；未运行或不可观测与零用量明确区分，保留 processTreeOnly 覆盖边界 |

StartRequest 不接收 directory、Tiltfile、owner 路径、generation、PID、端口或期望运行状态。
bindings 是 Core 已经产生的输入快照，不另传一套可覆盖冻结 Basis 的 services。项目身份、Attempt 与 Basis 的对应关系由既有 Core 构造边界保证；模块只校验它实际拥有的运行材料及 owner 不变量，不重做所有业务准入。

RunSpec 保持既有 worker 文件格式，在模块内部从完整请求一次构造。只有构造完成的 RunSpec 才可进入 claim、freeze 和 launch；运行记录没有“空 directory 待调用方补齐”的可用阶段。这里区分输入契约和运行材料，不增加业务实体或存储版本。

AttemptObservation 是可重建的返回值，没有新数据库、状态文件、计数器或独立终态。cleanup_required 的当前消费者是退出、项目停止和删除门禁；它来自 Session/owner/未收束资源事实。未知事实按需要清理或明确失败处理，不默认为 false。

不对调用方暴露 recover_orphan、prepare_owner、record_pid、disable_resource 等操作，也不要求调用方传“先恢复后停止”的步骤列表。内部可以保留这些职责函数。
重试是再次调用既有 start/stop，由事实决定处理路径；无需 restart、retry 或 pause 枚举。
本轮调用方均以 Attempt 为目标；单个资源 disable 留在内部。将来只有真实产品场景要求独立 Service 控制时才新增外部接口。

## 5. 一次启动、停止与读取的完整语义

### 启动

1. Host 完成现有业务准入、工具解析、Workspace preparation、Basis 冻结及初始投影。
2. 模块从请求确定 Project/Attempt、绝对 generation 与完整 RunSpec；尚不发布材料。
3. 在稳定 writer lease 内打开或创建 owner，按既有协议核查旧 Host 与进程身份，确认旧代 Provider 和进程组清理。
4. 发布不可变 run.json 与 Tiltfile，再持久化 Prepared；创建 gated child，持久化 Spawned 与实际 PID 后放行。
5. 读取同代 worker 观察。Tilt 存活仅证明监督进程存活，Service Ready 仍来自 Provider readiness；依赖失败不覆盖独立分支的真实状态。
6. Host 从同一结果和进度更新 RuntimeStore、ActionExecution 与投影。Capture 合并留在所属 Host 投影边界，不能被 worker 快照覆盖。

保留现有无 Service 的 Run/Resume 语义；独立 Preview 空目标拒绝仍在 Host 准入。模块不通过虚构空服务把两种入口变成相同产品语义。

### 停止

1. Host 完成 Agent/自动化准入及租约收束；这些业务前提不搬入 Tilt 模块。
2. 模块按冻结 Basis 的依赖逆序停止。当前 Session 与重启后 owner 使用同一停止入口，恢复步骤为内部实现。
3. disable 请求、worker 退出、Provider 停止、Tilt 退出与进程组为空分别观察；收到命令成功或直接子进程退出都不能单独宣布清理完成。
4. 最终资源清理调用 Host 资源 owner 的公开接口，不加载 Bundle 配置或私有记录。正常 worker 已请求清理时核验同代结果；遗留运行复用同一资源边界。Bundle 可选的业务退出通知不替代最终回收。
5. 任一失败保留 owner、实际资源和原诊断；下一次 stop 从现存事实继续。成功后保留 stopped tombstone 和审计材料，释放技术占用。
6. 删除操作由 Host 在资源 owner 确认完成、业务条件满足后按既有授权清理对应运行材料并更新 Core，不依赖 Bundle remove 入口；stop 自身不删除 Workspace、Capture、Bundle 或业务记录。

### 读取及并发

inspect/logs/metrics 不执行恢复、终止或重放；状态查询不能隐式消耗启动动作。
状态观察复用 PreviewController::with_runtime_observation，不能以迟到 worker 结果覆盖 Starting/Stopping 操作投影。
同一 Attempt 的动作复用现有 begin_lifecycle 与 owner lease，不另建排队体系；不同 Attempt 可并行。Session 表锁仅用于选取所属对象，不跨外部进程等待或 Provider 调用。
已接纳执行由 Host 监督拥有，页面关闭或调用方等待丢弃不使 owner 消失；退出仍通过既有领域收束边界。

内部错误保留现有 ErrorInput 与原生/存储 cause；新增路径在所属工厂使用既有错误目录封装，不把字符串重新分类。主错误与清理次生错误使用 handling_failed 保留，命令返回和持久投影消费同一诊断。

## 6. 内部职责与依赖方向

保留 workspace_tilt 名称，按实际责任整理；不是按行数拆文件。

| 内部责任 | 生产者 / 消费者 | 状态和失败语义 |
| --- | --- | --- |
| facade / lifecycle | Host 请求 → 启动/停止编排 | 持有每个 Attempt 的 Session；协调复用、终态与失败收束 |
| run_material | 请求 → owner/launch/worker | 一次生成完整 RunSpec 与 Tiltfile；材料不可变，保留当前序列化格式 |
| ownership | lifecycle → ManagedJson、进程身份与资源 owner 清理 | 稳定 lease、Prepared/Spawned/Stopped 回执和核查恢复；未知身份拒绝操作 |
| launch / process adapter | 完整材料 → Tilt 子进程 | gated launch、PID 持久化、输出排空及进程组确认；沿用统一进程方向 |
| observation | worker 材料、进程事实 → Host | 同代服务观察、日志和指标；不拥有 Core 状态 |
| workspace_worker | 冻结材料 → Provider/Bundle → 同代观察 | 保留独立进程及实际服务执行职责，不操作 Session 表 |

Provider 不反向读取 Tilt 日志；Host 日志入口汇总 Provider 日志与监督日志。
preserve_captures 的语义归 Host Runtime 投影，迁至最近的既有投影边界并让当前调用方共享。
run_material 被 worker 消费只是文件协议读取依赖，不允许 worker 创建监督 owner。

## 7. 测试模型与发现本次缺陷的机制

| 层次 | 场景与断言 | 能证明什么 |
| --- | --- | --- |
| 单元 / 材料 | 由真实 StartRequest 构造完整材料，所有路径同代且为绝对路径；非法配置在所属边界拒绝 | 调用方不可能通过预填目录掩盖生成顺序 |
| 模块集成 / 真实文件 | fresh root → start → 失败进程 → stop → retry；复用 ManagedJson、文件发布和 gate，不预建 owner | 会在第一次 start 上直接发现本次 Invalid Tilt ownership receipt |
| 模块集成 / 故障注入 | 材料发布失败、PID 持久失败、主操作与 cleanup 同时失败；原件、lease、主次错误和重试结果 | 失败与恢复合约，不能只测成功排序 |
| 模块集成 / Host 中断 | Prepared 时断开 gate；Spawned 后 Host 退出；另一个 live Host；PID/作用域不匹配 | 不误杀、不自动重放，按事实恢复或拒绝 |
| 模块集成 / 多范围 | 相同文本 Attempt id 分属不同 Project；同根 writer 竞争；两个 Attempt 并行停止其一 | Project 路径绑定、Session 隔离和共享 lease 的实际效果 |
| 模块集成 / 只读 | 无 Session、有旧 owner、查询失败、Starting/Stopping 期间观测；统计 process 调用 | 查询不产生进程/清理，旧 ready 不冒充当前事实，退出仍发现未释放 owner |
| 真实 Tilt / 本地服务 | 正式装配函数准备测试 Bundle，启动与 probe、依赖失败及独立分支、停止、再次启动、端口关闭 | 实际 Tilt 与 worker/Provider 交互；不能由 fake 进程替代 |
| 原生 Host / Agent | Human 与 Agent 走同一 Preview 工具边界；状态同源；退出、删除及失败补偿 | 原生及真实 Agent 合约，不由 fixture 或代码审查替代 |

测试对象使用生产同一个 facade，只有外部进程/时钟/故障点使用窄测试适配；不得用假对象替模块完成 generation、owner 或状态推进。
普通单元靠 Rust 原生发现；真实 Tilt 测试在现有 Catalog 中显式登记执行和 Scenario 覆盖，不能因有 ignore 测试源码就认定 full 已执行。
为每次测试记录实际命令、结果及隔离产物目录；重用成熟 Bundle 装配，避免手工复制遗漏运行依赖。

## 8. 有限实施批次与文件所有权

1. 输入与材料：workspace_tilt、其邻近测试、attempt_runtime_lifecycle；引入不含目录的 StartRequest 和内部完整材料构造，保留 JSON 字节语义。
2. 监督拥有者与观察：PreviewController/Host 装配、workspace_tilt、worker 协议读取；替换静态 Session 表并贯通按 Project 的上下文和 inspect。
3. 完整停止：preview_lifecycle、project_execution_stop、app_exit、preview_runtime 删除、implement_change_execution、projections_and_capture 补偿；按 Attempt 分组调用 stop，删除旧 recover/stop_resource 跨模块组合。
4. 日志/指标与验证：preview_provider、attempt_runtime_lifecycle 观察入口、质量 Catalog 与集成测试；Host 汇总日志，完成失败、重启、隔离、原生及 Agent 验收。

共同接口先收敛，再按调用链迁移；同一 Session 表、owner 协议和停止规则不得由并行实现同时拥有。
每批保留现有 Current 语义。若需要改变持久字段、取消策略或新用户动作，先修改 delta 与数据版本计划，不借模块化顺带加入。
最后检查旧 RunSpec 启动入口、外部 recover/disable 组合、全局 root 选择及 Provider→Tilt 日志依赖零残留；全部验证后才考虑 Current 推广。

## 9. 权威与验收范围

引用 Current：workspace-runtime 的 Tilt 依赖图、资源终态、显式重试与回收；preview-runtime 的统一启停、状态实时观察；managed-json-persistence 的 Tilt 中断记录。
兼容 active consolidate-storage-and-unify-upgrades、unify-managed-process-execution 与 deliver-managed-components；不把后者尚未完成的统一执行器写成已存在能力。
本次已交付的是设计与本 Change 的 Proposed 场景。相邻缺陷修复的 16 项普通回归和 1 项真实 Tilt smoke 只作为现有基础，不证明本方案已实现或 Human 已验收。
