## MODIFIED Requirements

### Requirement: 托管合入角标来自实际验收来源

Done 卡片右上角 SHALL 仅在原验收已完成且其持久验收来源为 Human 委托执行时显示“托管”角标，点击打开原验收记录。Running、Ready 卡片 SHALL 仅在当前 Project 已提交的托管摘要中存在该 Change 的非接管、非结算任务时显示“托管”状态角标，工作组和阻塞组均适用。看板 SHALL 复用托管侧栏的摘要和更新通知，不以 Change 阶段、托管开关、拖拽或未确认的提交推断任务归属。两类角标 SHALL 使用同一紧凑右上角样式：宽度随本地化文字与等量左右内边距变化，左下与右上使用相同圆角；卡片标题 SHALL 随角标实际宽度让位，并按既有截断规则省略。角标文案 SHALL 按界面语言本地化：zh-CN 显示“托管”，en-US 显示“Managed”。仅被托管启动、当前开启托管、Git 准备成功或已合入但收尾未完成 SHALL 不单独显示完成角标。人工接管后由新人工 Accept 完成的 Change SHALL 不显示 Done 的托管完成角标；Human 恢复原托管 Accept 计划完成时 SHALL 保留托管来源并可读取人工恢复记录。来源未知的历史数据 SHALL 不推测角标。

#### Scenario: 自动验收完成与重启回读
- **WHEN** 托管验收真实 Done，用户刷新、重启或关闭托管模式
- **THEN** 角标 SHALL 仍从同一持久验收来源显示“托管”，不因当前开关改变

#### Scenario: 人工完成与未完成收尾
- **WHEN** Change 由新人工验收完成，或托管仅完成 Git 集成而尚未 Done
- **THEN** 卡片 SHALL 不显示 Done 的托管完成角标；实际进度和来源可在原记录中读取

#### Scenario: 统一角标形态与标题避让
- **WHEN** Change 卡片显示 Done 的托管完成角标，或 Running、Ready 显示托管队列状态角标
- **THEN** 各角标 SHALL 贴齐卡片内侧的右上角，文字左右留白相同，左下与右上圆角相同
- **AND** 卡片标题 SHALL 只为当前语言的角标宽度与必要间距让位，长标题省略且不与角标重叠
- **AND** Done 角标 SHALL 保留读取原验收记录的独立操作；Running、Ready 的角标 SHALL 作为状态文字呈现

#### Scenario: Running 与 Ready 的角标跟随托管任务归属
- **WHEN** 看板读取或收到托管队列的已提交更新
- **THEN** 有工作组或阻塞组托管任务的 Running、Ready 卡片 SHALL 显示角标，包括项目暂停时仍在队列中的任务
- **AND** 未入队、被接管或已结算的任务 SHALL 不显示 Running、Ready 角标，未读到任务时 SHALL 不预先显示角标

### Requirement: Board Change 卡片可拖入托管模式并提供非拖拽入口

Board 的 Running、Ready Change 卡片（含已接管的卡片）SHALL 可从整张卡片拖到左侧托管模式卡片。角标 SHALL 只呈现状态，SHALL NOT 提供单独的托管拖拽手柄；Draft 与终态卡片 SHALL 不发起托管拖拽。拖动经过托管区域时，区域 SHALL 根据真实托管状态显示可放入或禁止状态；工作名额已满、背压、存在优先接续或已有活动托管任务时 SHALL 显示禁止。禁止状态 SHALL 同时使用非颜色单一信号和可访问文案说明原因；在禁止状态放下 SHALL NOT 改变任何状态或伪造失败结果。

自动执行暂停或尚未获得委托 SHALL NOT 禁止人工放入队列。允许放下 SHALL 提交该 Change 的精确身份与当前 revision；成功、失败或并发失效 SHALL 回读 Core 的真实结果并显示具体诊断，SHALL NOT 先在界面宣告已纳入。拖拽 SHALL NOT 触发卡片导航、生命周期动作、Draft“已准备好” checkbox 或 Chat Rail 排序。既有托管侧栏的两行紧凑结构 SHALL 保持不变，禁止状态只作为临时拖拽反馈出现。

系统 SHALL 在既有托管管理弹窗提供键盘可达的非拖拽托付入口，默认收起，用户展开「纳入托管」后才读取并列出候选，收起再展开 SHALL 重新读取。候选可操作时只显示标题和托付动作，受限时显示具体原因。托付 SHALL 使用与拖拽相同的命令、资格和结果。该入口 SHALL 使用既有有界 Change 查询，不加载全量详情，SHALL NOT 新增独立队列页面。列表为空、读取失败或托付失败 SHALL 显示简短真实状态与可重试入口。

#### Scenario: 从 Board 卡片拖入托管
- **WHEN** 用户从 Running 或 Ready Change 卡片表面开始拖动并放到托管模式卡片，且名额可用、无背压和优先接续，托管可处于暂停或运行状态
- **THEN** 区域 SHALL 显示可放入状态，放下后提交该 Change 的托付请求
- **AND** 成功或失败 SHALL 来自真实 Core 结果，区域计数和任务列表 SHALL 按回读结果更新

#### Scenario: 禁止状态不可放入
- **WHEN** 名额已满、背压、存在优先接续或已有活动任务
- **THEN** 托管区域 SHALL 显示禁止样式和可读原因，使用不只依赖颜色的信号
- **AND** 放下 SHALL 不提交请求、不改变任务或容量，也不显示伪造的成功

#### Scenario: 拖拽不影响卡片原有交互
- **WHEN** 用户点击、键盘激活或从整张卡片开始拖动 Running 或 Ready Change
- **THEN** 点击和键盘 SHALL 继续进入原 Change 导航，生命周期动作与 Draft 标记 SHALL 保持独立
- **AND** 拖拽 SHALL NOT 触发 Chat Rail 的排序或改变当前 Discussion

#### Scenario: 键盘使用非拖拽入口
- **WHEN** 用户无法使用指针拖拽，打开既有托管管理弹窗并展开「纳入托管」选择可托付 Change
- **THEN** 系统 SHALL 提供可聚焦、可读的托付动作，并调用与拖拽相同的资格与命令，包括托管暂停期间
- **AND** 成功、失败、忙碌和焦点返回 SHALL 使用真实结果，不要求用户重复拖拽

#### Scenario: 非拖拽入口读取与空态
- **WHEN** 托管管理弹窗读取可托付 Change 失败、列表为空或托付并发失效
- **THEN** 弹窗 SHALL 保留可读空态或具体诊断及重试入口
- **AND** SHALL NOT 加载全量 Change 历史，也 SHALL NOT 把读取失败解释为空列表
