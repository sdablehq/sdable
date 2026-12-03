> 2026-10-17 后续局部 Current 推广：仅本次验收顺序与子步骤摘要的两个完整 Requirement／10 个 Scenario 已移交 Current；执行内容五个 Scenario 暂缓推广；其余差量继续 active，历史日期记录与验证缺口不改写。准确范围与 Catalog／集成证据见 [promotion-stability.md](promotion-stability.md)。

# Scenario coverage

状态：代码与独立 CR 已收束；下列 20 个 Scenario 保留逐项映射。定向验证只证明其实际执行层；用户已取消后续 Catalog，未执行的门禁、原生 App、真实 Agent 和端到端范围继续标记未验证。实际命令、原始失败与 CR 闭环见 verification.md。

M 的既有受管生成／结算／刷新 Requirement 仍见 [managed-execution delta](specs/managed-execution/spec.md)，活动摘要 Requirement 现见 [managed-execution Current](../../specs/managed-execution/spec.md#requirement-子步骤活动摘要稳定且可按需阅读)；A 的验收进度 Requirement 现见 [验收入口按原执行步骤展示进度与最终结算](../../specs/ready-acceptance/spec.md#requirement-验收入口按原执行步骤展示进度与最终结算)，验收读取 Requirement 仍见 [ready-acceptance delta](specs/ready-acceptance/spec.md)。每行对应一个精确 Scenario。已有 Current 的 Catalog 绑定保持不变；本表不将 Proposed 场景提前登记为 Current scenarioBasis。

| Capability | Requirement | Scenario | 计划验证边界与必要观察 | 本轮状态 |
| --- | --- | --- | --- | --- |
| M | 受管操作以同一执行定义生成进度 | 所属入口执行实际步骤 | Core Action／Host control_plane 邻近契约测试：实际函数调用次数、真实开始边界、步骤身份与展示一致；Accept 生产入口贯通 | Host 受管执行／补偿定向通过；13 项接入已独立审查，未全部端到端执行 |
| M | 受管操作以同一执行定义生成进度 | 条件分支与复用保留实际含义 | startup／Preview 领域邻近测试：条件跳过、复用理由、动态依赖与原有并行执行；同一计划投影 | 未执行 |
| M | 受管操作以同一执行定义生成进度 | 领域执行交接保留原身份与结果来源 | task_supervisor、Turn／目标交接及 Service 入口：先接收后交接，受理不冒充目标完成，离开调用方仍接收结果 | 持久 Turn 交接、迟到失败与重开定向通过；实际 Provider／Agent 未验证 |
| M | 进度状态由所属执行边界结算 | 步骤失败阻断依赖并保留原诊断 | 真实失败生产者→回执→命令／快照／消费者契约：依赖未执行，原 errorId 与 handling_failed 保留 | Host 补偿与 Accept 原 errorId／handlingErrors 持久化定向通过；各领域未全部执行 |
| M | 进度状态由所属执行边界结算 | 外部效果完成但回执提交失败 | owner 附近的隔离 Git／SQLite 故障注入：效果发生、提交失败、重启核对与不盲目重放；另证实提交后投影失败保留成功 | ProjectFiles 必需提交故障／pending 保留、已提交结果发布异常定向通过；真实 Git 未知效果未验证 |
| M | 进度状态由所属执行边界结算 | 停止请求与实际退出分别呈现 | 现有 process／execution owner 真实子进程 fixture：停止等待与实际退出、完成竞争、资源责任保留 | StopAll failure／pending 定向与可关闭消费者通过；真实资源退出未验证 |
| M | 进度状态由所属执行边界结算 | 中断恢复沿用领域回执 | 各已登记调用族的既有恢复入口：重开持久记录、真实后置条件、显式恢复与迟到结果围栏 | Accept／Capture 精确关联重建、旧失败保护、Turn 重开定向通过；原生中断恢复未验证 |
| M | 操作结果与展示刷新消费同一权威事实 | 写入成功后刷新失败 | 命令真实结果消费者：提交成功后注入读取失败，结果保留、单独刷新诊断、原命令调用次数不增加 | 生产命令消费者通过（accept-results）；真实提交与原生未验证 |
| M | 操作结果与展示刷新消费同一权威事实 | 响应或事件丢失后按原身份回读 | Host 回执／事件与前端读取契约：已接纳后丢失响应、同身份回读、首次即终态、不自动重发 | 精确 commandId 消费者、恢复拒绝关联及提交后发布异常定向通过；真实丢包未验证 |
| M | 操作结果与展示刷新消费同一权威事实 | 旧快照与其他执行不得覆盖当前结果 | 事件／快照合并邻近测试：旧成功、旧失败、目标切换及不可比较依据；保留当前结果 | 弹窗精确关联及停止迟到围栏通过；Host快照合并未验证 |
| M | 操作结果与展示刷新消费同一权威事实 | 过程输出不能决定步骤完成 | Turn／日志消费者与 owner 契约：伪“完成”输出不结算，真实失败仍到达实际 UI | 未执行 |
| A | 验收入口按原执行步骤展示进度与最终结算 | Accept 入口展示真实检查 | acceptance_and_worktree／受管入口与实际弹窗：检查未完成时不提前推进，原检查失败可读 | 实际弹窗消费者通过；Host真实检查生产者未验证 |
| A | 验收入口按原执行步骤展示进度与最终结算 | 普通验收逐步显示同源结果 | 隔离真实 Git＋回执生产者；ActionExecutionDialog／验收详情消费同一结果；五步、跳过、输出及部分失败 | 实际弹窗五步／部分失败消费者通过；真实Git／回执未验证 |
| A | 验收入口按原执行步骤展示进度与最终结算 | 基础变化准备与验收明确衔接 | preparation／prepared execution 与 Human 入口：准备成功不执行目标写入，明确接受后关联精确材料 | 资格／准备交互通过；真实prepared执行未验证 |
| A | 验收入口按原执行步骤展示进度与最终结算 | 效果完成后等待 Done 结算 | Core accept_finalization 邻近测试＋弹窗消费者：五步满足但最终提交未完成／失败，不能显示成功 | 实际弹窗不提前成功、真实 Authority 最终 Done 提交与最新 Action revision 结算定向通过 |
| A | 验收入口按原执行步骤展示进度与最终结算 | 停止失败和原地恢复保持同一进度 | acceptance_execution／recovery＋真实弹窗：停止可达、未确认退出、历史结果保留、显式恢复和关闭不重发 | 停止／恢复消费者和旧失败不被后续 Done 改写通过；真实资源退出与 Git 恢复未验证 |
| A | 验收入口按原执行步骤展示进度与最终结算 | 首次观察即终态仍可查看验收结果 | 实际弹窗消费者：首次返回 completed／failed，重连、关闭、重新查看；不要求先看见 active | 直接终态回执弹窗与关闭不重发通过；原生未验证 |
| A | 验收读取按执行阶段观察且不改写结果 | 执行期间不再套用首次材料资格 | preflight／execution／AcceptInteraction：归档、提交、清理各阶段触发读取，只观察当前事实且不丢真实失败 | 阶段读取源码已独立审查，执行期间抑制及返回资格重读消费者通过；完整 Host 路径未验证 |
| A | 验收读取按执行阶段观察且不改写结果 | 执行前资格响应晚到被淘汰 | 前端共享交互 owner 与 Host 资格契约：开始／结束／切换后旧成功和旧失败均退休，适用错误仍可读 | 迟到成功／失败与同 revision 资格重入消费者通过；完整 Host 资格契约未验证 |
| A | 验收读取按执行阶段观察且不改写结果 | 已清理工作区不妨碍终态回读 | Host 真实已清理 workspace fixture＋命令消费者：Done 回读不读取原路径，刷新失败保留已确认成功 | 刷新失败保留结果及Done详情隐藏通过；真实已清理workspace未验证 |

## Engineering gates

工程检查不单独伪装成产品 Scenario，复用已有 Catalog 与编译边界：

- 受管入口可调用的正例；私有底层执行、私有进度写能力、旧 setter 及别名绕过等反例。编译验证 API 边界，不冻结合法内部调用写法。
- 生产者接入审查：从当前 ActionKey／ActionDefinition 枚举全部登记项，对照 design.md 批次 A—D，检查共享合约、旧入口零残留和真实结果消费者。该清单不替代实际执行证据。
- Rust 邻近测试按原生模块发现，集成及端到端用例保留 quality；Core／Host 套件和前端基础检查使用既有单一 Catalog。
- 持久结构若变更，按真实注册的相邻迁移链验证来源、目标、不变量、原子性和重启重试；本轮已新增真实 Project layout 10→11 转换，shared owner 定向 3 项测试通过；最终同材料 Catalog、原生升级及真实 Agent 回读范围分别记录，不用目录登记替代执行证据。

## Native and real Agent evidence

后续使用隔离项目与受支持真实运行时。原生 App 必须观察用户实际看到的 Accept 弹窗、同源详情、停止／恢复和刷新错误；截图或浏览器 fixture 不能单独证明 Host 效果。真实 Agent 经既有可用工具发起和查询适用的已登记操作，证明不需要同步第二套状态或重复填写可推导身份。真实业务的 Human Accept 只由 Human 明确触发，不由 Agent 推断。隔离自动化测试可以点击实际 Human 入口来验证按钮行为，但该测试点击不构成用户真实 Change 的 Human Accept 事实。

本轮已运行上述定向 owner 与浏览器消费者检查；按用户最新指示取消后续 Catalog，原生和真实 Agent 未执行，不以 fixture 替代。具体执行记录与限制见 verification.md（内部记录未随公开源码发布）。

## 2026-10-16 验收摘要与按需分区

本轮展示 Requirement 的五个 Scenario 已按 Human 后续指令完整推广到 [验收摘要投影当次执行状态](../../specs/change-workspace-presentation/spec.md#requirement-验收摘要投影当次执行状态)、[验收详情复用同一弹窗并隔离查看目标](../../specs/change-workspace-presentation/spec.md#requirement-验收详情复用同一弹窗并隔离查看目标)，并移除对应 active delta。五项均精确绑定到既有 `accept-interaction` Catalog；其 scenarioBasis 使用当前完整文本更新，其他历史维护项保持不变。实际执行记录见 [verification-summary.md](verification-summary.md)。

| Requirement | Scenario | 验证位置 | 状态 |
| --- | --- | --- | --- |
| 验收摘要投影当次执行状态 | 按真实执行展示最小状态 | acceptance-stop.spec.ts：生产组件消费 Host fixture，覆盖运行、停止、失败和恢复 | 浏览器通过 |
| 验收摘要投影当次执行状态 | 分隔线随摘要按需显隐 | acceptance-stop.spec.ts：明暗主题、窄屏与 DOM 显隐、键盘入口 | 浏览器通过；已查看两种主题截图 |
| 验收详情复用同一弹窗并隔离查看目标 | 关闭后重开同一验收详情 | acceptance-stop.spec.ts 与 accept-progress-dialog.spec.ts：共享弹窗、原步骤与停止恢复、重开和命令次数 | 浏览器通过 |
| 验收详情复用同一弹窗并隔离查看目标 | 完成后保留已打开结果 | acceptance-stop.spec.ts：Done 移除摘要、保留打开弹窗结果；accept-progress-dialog.spec.ts：最终结算 | 浏览器通过 |
| 验收详情复用同一弹窗并隔离查看目标 | 查看目标按作用域隔离 | acceptance-stop.spec.ts 与 accept-progress-dialog.spec.ts：切换目标、其他命令及迟到回执；ProjectEntry 清除与同步作用域过滤 | 浏览器消费者通过；ProjectEntry 接线经源码审查，完整原生切换未验证 |

这两份测试在实现与推广两次 Catalog 中均为 13 项通过。实现阶段 `accept-interaction` 整组 63/66；推广后整组 62/66，保留 3 项既有 basis/revision 点击失败，并新增一次既有浮层布局失败，相同源码单项复测 1/1 通过。旧 Catalog 中 4 项 Current scenarioBasis 过期警告保留；本轮新增五项没有 missing/stale，不据此冒称整组或全量 coverage 已通过。

该变更只调整 Human 阅读入口，不新增 Agent 模型或工具。原生 App 与真实 Agent 未执行，不将浏览器 fixture 当作 Host 效果或 Human Accept 证据。

## 2026-10-17 验收顺序与稳定子步骤摘要（实际验证）

| Requirement | Scenario | 验证边界 | 状态 |
| --- | --- | --- | --- |
| 验收入口按原执行步骤展示进度与最终结算 | 新验收计划稳定先关闭使用者再清理工作区 | Core 新计划与 Action 各阶段依赖；Host 普通／恢复登记复用 ALL，prepared 复用同一清理后置条件；浏览器关闭→清理 | Core 新增测试与 Action 投影 5/5、浏览器通过；Host 测试编译受基线 fixture 阻塞，未执行 |
| 验收入口按原执行步骤展示进度与最终结算 | 历史验收保持原计划与已完成效果 | Core 历史原序投影、序列化回读与已完成效果；Host 已清理恢复不重放 | Core 通过；Host 恢复测试未执行，保留缺口 |
| 子步骤活动摘要稳定且可按需阅读 | 连续与并行活动保持摘要几何 | Accept 与 Preview 浏览器：快切、空隙、并行、长路径、窄容器，测量行高与焦点 | 17/17 浏览器通过；21px 摘要行高；300/320px等待／恢复／父完成时摘要和后继位置保持，220px 提示无截断 |
| 子步骤活动摘要稳定且可按需阅读 | 活动更新保留问题与阅读现场 | 共享消费者：失败＋等待＋活动，展开选择滚动，旧 revision 晚到与 execution 切换 | 浏览器通过；Accept observation hook 拒绝旧 revision，Preview 只覆盖展示身份切换及 scrollTop=120，不证明 Preview 真实合并 owner；前端单元 6/6，类型检查通过 |

浏览器组件与隔离 owner 测试不替代原生 App、真实 Agent、Human Accept 或发布证明；本轮不执行真实用户工作区清理。

本轮命令、已知失败、截图与证据限制见 [verification-stability.md](verification-stability.md)。

## 长操作提交后通知

| Requirement | Scenario | 定向验证 |
| --- | --- | --- |
| 长操作通过提交后的进度更新被观察 | 匹配命令的第一条进度直接可用 | actionPresentation Vitest 断言首条事件零回读、终态及不匹配事件与迟到快照处理 |
| 长操作通过提交后的进度更新被观察 | 进度回读只读取原操作 | actionPresentation 和弹窗既有用例覆盖未知结果、空回读、失败后读取和原身份 |
| 长操作通过提交后的进度更新被观察 | 提交结果直接供给共享进度入口 | Host 受管执行边界、Accept／Capture 领域回执及进度消费者定向检查 |
| 长操作通过提交后的进度更新被观察 | 空闲窗口不定时查询操作诊断 | applicationErrorReporting Vitest 验证持续可见空闲一分钟零次补读，既有发布、首次订阅和前台恢复用例保留 |

本批覆盖旧 Action 登记的同一执行边界。首次接纳、已修改步骤和完成结算直接携带提交返回的记录。Host 删除发布阶段的同 ID 快照回读，步骤和终态依赖检查并入原回执事务。中间步骤的诊断 JSONL 写入为 0，SQLite 回执仍持久化真实步骤。收到首个匹配事件的前端用例录到 0 次命令进度读取。结果未知时按原命令精确回读，进行中快照不会关闭终态回读入口。

Host action_dispatch 11 项通过，涵盖关闭时写入失败、原身份重试、重复步骤、诊断文件和 Turn 交接。前端单元 43 项、共享弹窗和 Preview 集成浏览器 10 项通过。诊断空闲一分钟零次 IPC。独立复核发现的首条回执重复读取、进行中快照误结算、过期读取错误和项目就绪后未恢复精确读取均已修复。原生 App 和真实 Agent 本批未执行。

## Preview 可见范围与精确回执

「隐藏 Preview 不读取运行状态」由现有 Preview 消费者的定向 Vitest 覆盖。首次可见状态读取 1 次，切换后保留快照，持续隐藏一分钟新增 0 次，重新打开新增 1 次。进度事件已使在途样本过期、随后隐藏的竞态也只发出原请求，重新打开后才发起下一次。Preview 状态组共 31 项通过，桌面 TypeScript 通过。

指定执行身份时，Host 使用原 Action 主键读取执行记录，复用 Change 归属及操作类型验证，跳过通用回执集合和 Accept 投影。可见 Preview 仍采样运行时以发现外部 Tilt 进程退出并完成资源状态观察。共享长操作进度继续由提交后事件推动。此项无原生运行时耗时数据。

复跑整个 Preview 浏览器文件为 20 项通过、8 项失败。在本轮开始前的 `a09aa9b4a` 临时副本中，完全相同的 8 项失败，包含旧进度明细 DOM、错误展示与 Approve & Run 对话框断言。保留失败原样。Host 定向复验中的 Preview 生命周期 6 项、长操作 11 项、项目关闭计划 1 项通过。
