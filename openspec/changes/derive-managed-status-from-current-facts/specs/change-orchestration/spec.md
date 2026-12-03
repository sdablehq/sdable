## ADDED Requirements

### Requirement: 托管当前状态由领域事实投影

托管 SHALL 从已提交的 Change、Coordinator、验收和原操作事实推导当前状态、当前诊断及容量分配。历史等待与失败记录 SHALL NOT 单独决定当前阻塞。人工恢复和 Agent 正常推进 SHALL 使用相同观察路径，用户 SHALL 无需在托管中再次解除已经解决的问题。托管暂停 SHALL 仅停止新自动请求，当前状态仍 SHALL 更新。

#### Scenario: 启动失败后人工成功推进
- **WHEN** 托管启动已失败，随后原领域操作将 Change 成功推进到 Running 或 Ready
- **THEN** 托管 SHALL 按当前阶段和当前工作或验收事实显示状态，旧启动失败 SHALL 仅作历史保留
- **AND** SHALL NOT 再次派发该失败启动或要求单独解除托管阻塞

#### Scenario: 人工工作结束重新观察
- **WHEN** 阻塞任务的人工临时工作结束
- **THEN** 托管 SHALL 按当前 Ready、blocker、失败、停止或终态重新观察并计算分组
- **AND** 原等待原因 SHALL NOT 自动恢复，托管暂停与当前 Human-only blocker SHALL 仍约束自动验收

#### Scenario: 原操作失败仍适用
- **WHEN** 原操作已知失败且当前精确执行依据与恢复条件仍未改变
- **THEN** 托管 SHALL 保留当前可操作诊断并等待明确恢复，重复通知、读取或 play SHALL NOT 重发失败效果

#### Scenario: 未知操作保留原身份
- **WHEN** 原操作效果未知或仍由 worker 执行
- **THEN** 托管 SHALL 复用原 ID 和 worker 交接规则对账，保留所需容量，SHALL NOT 当作新操作再次执行

#### Scenario: 当前诊断与历史失败独立
- **WHEN** 当前问题已解除或新的问题已成立，而历史失败回执仍存在
- **THEN** 任务行 SHALL 优先显示当前领域等待原因，无等待时显示在途操作或当前阶段，并保留适用的原 owner 处理入口；详细失败由 Change 原界面负责，历史托管失败 SHALL 保留原结果、折叠标注为历史且不覆盖当前状态

#### Scenario: 原入口重试产生新结果
- **WHEN** 用户从 Change 原入口重试启动或验收，且新请求处于执行中或产生新的失败
- **THEN** 托管 SHALL 按原 owner 的活动事实更新当前状态，即使 Change revision 未变化也 SHALL NOT 用旧失败覆盖当前状态；详细失败和恢复由 Change 原界面负责
- **AND** 旧托管失败回执 SHALL 仅在明确标注的历史记录中可达，SHALL NOT 决定当前错误文案或覆盖新请求的活动状态

#### Scenario: 验收恢复只通过原 owner
- **WHEN** 用户需要恢复或重试仍适用的验收失败
- **THEN** 托管 SHALL 提供打开该 Change 原验收恢复界面的入口，由原 owner 受理恢复
- **AND** 托管 SHALL NOT 提供独立清除等待后重新派发的 retry 控制命令

#### Scenario: 最早等待项不阻挡后续健康任务
- **WHEN** 最早 Ready 的当前资格观察已完成且仍等待处理，而后续 Ready 尚需观察
- **THEN** 托管 SHALL 继续处理后续任务，SHALL NOT 让已观察等待项反复占据选择位置

#### Scenario: 慢资格检查期间新增人工事项
- **WHEN** 验收资格检查期间提交了 Human-only blocker 或更改了 Change 阶段或依据
- **THEN** 托管 SHALL 在实际受理边界重新核对当前事实并拒绝不适用请求，SHALL NOT 用较早观察清除当前阻塞

### Requirement: 托管以提交事件有界更新

托管 SHALL 复用所属 owner 的提交后通知和按 Project / Change 合并唤醒，观察期间的新变化 SHALL 留待下一轮回读。状态读取 SHALL 复用同一事实投影，旧回读 SHALL NOT 覆盖较新变化。系统 SHALL NOT 新增周期轮询、空闲全队列扫描或通过界面回读重复执行慢 Git / 验收检查。项目激活、重启恢复和现有前端重新可见回读 SHALL 核对当前事实；领域命令受理 SHALL 继续检查当前依据和原操作幂等性。

#### Scenario: 连续提交与读取竞争
- **WHEN** 同一 Change 连续提交变化，或读取尚未返回时收到新提交通知
- **THEN** 系统 SHALL 合并身份并再次回读最新已提交事实，最终状态 SHALL 收敛且不重复派发操作

#### Scenario: 同 revision 解除人工事项
- **WHEN** 慢资格期间新建的人工事项阻止了受理，随后该事项解除且 Change revision 与分组未改变
- **THEN** 所属 Change 的提交通知 SHALL 使先前资格观察失效并允许再次观察
- **AND** 托管自身资格写回和 worker 结束 SHALL NOT 自行使观察失效或造成空转

#### Scenario: 空闲状态无周期读取
- **WHEN** 项目没有相关提交、用户操作或恢复入口触发
- **THEN** 托管 SHALL 等待现有通知或退出当前驱动，SHALL NOT 周期读取数据库或执行 Git

#### Scenario: 暂停和重启仍可核对状态
- **WHEN** 托管暂停期间发生人工推进，或 Host 在提交后通知前退出并恢复
- **THEN** 系统 SHALL 通过相关通知或项目激活回读当前事实，显示当前结果并对账未决请求
- **AND** SHALL NOT 因观察恢复而代替 Human 开启托管

## MODIFIED Requirements

### Requirement: 工作组与阻塞组共同约束托管在途任务

每个托管任务 SHALL 引用一个 Change，并在工作组或阻塞组中占一个名额。同一任务的多个 Session、审查或多个 blocker SHALL 不重复计数。工作组 SHALL 覆盖启动准备、实施、独立审查、等待验收、Git 准备、Accept 及必要收尾。真正等待人工且不存在仍活动或结果未知的实施、审查、启动或验收操作时，任务才 SHALL 转入阻塞组。

托管自动调度的工作组占用 SHALL NOT 超过配置的工作名额。Human 显式启动的临时工作名额 SHALL 与自动工作名额分开统计：它 SHALL NOT 让托管自动调度超过 workLimit，但 SHALL 允许实际运行数超过 workLimit；系统 SHALL 在界面同时显示自动占用和人工启动数。每个 Change SHALL 最多一个活动临时名额；同一启动命令重试 SHALL 返回同一事实。临时名额 SHALL 保留该任务的容量归属和托管身份；当前等待原因 SHALL 按已提交领域事实投影，也 SHALL NOT 被当作自动工作名额释放或用于接纳新 Draft。

阻塞组有空位时 SHALL 原子转组并释放一个工作名额。阻塞组满时，新阻塞项 SHALL 留占工作名额；系统 SHALL 暂停拉入新 Draft，并显示具体待处理项。已受理任务的进展、可验收结果和释放名额所需的收尾 SHALL 可以继续。B=0 SHALL 表示所有阻塞均留占工作名额并停止拉新。拥有活动临时名额的任务 SHALL NOT 被视为静止阻塞项参与分组交换、释放名额或补位；临时名额结束后 SHALL 按当前领域事实重新计算分组和等待原因。闲置的 Preview 不单独扩大工作组计数；其真实资源冲突仍由所属操作检查。

#### Scenario: 阻塞后补位
- **WHEN** 工作任务已停止实际工作且等待人工，阻塞组尚有空位
- **THEN** 系统 SHALL 将该任务移入阻塞组并释放工作名额，再按序补入一个符合条件的 Draft
- **AND** 拥有活动临时名额的任务 SHALL NOT 被当作已停止实际工作

#### Scenario: 阻塞组满后的背压
- **WHEN** 阻塞组已满，工作组又有任务停止工作并等待人工
- **THEN** 新阻塞任务 SHALL 保持工作组占用，系统 SHALL 停止拉新
- **AND** 其他已接纳任务 SHALL 仍能完成既有工作及适用的自动验收，不能因背压永久堵住完成路径

#### Scenario: 操作结果未知不能释放名额
- **WHEN** 一个 Agent、启动、审查、Git 或 Accept 操作尚未证明结算，或原请求结果未知
- **THEN** 任务 SHALL 继续占工作名额，并显示待核对的原操作，不能仅因超时、工具返回或界面关闭转入阻塞组

#### Scenario: 任务完成后释放
- **WHEN** Core 已确认 Done，或明确取消、删除、交还人工已经完成，并且该任务的托管在途操作均已结算
- **THEN** 编排 SHALL 结算原任务并释放名额，保留实际原因与原操作关联
- **AND** Git 已合入但关闭或清理未完成 SHALL 不单独被记为任务完成

#### Scenario: 人工启动超过自动工作名额
- **WHEN** 阻塞组中的托管 Change 获得 Human 显式启动的临时名额，自动工作名额已满
- **THEN** 实际运行 SHALL 允许超过 workLimit，界面 SHALL 显示自动占用和人工启动数
- **AND** 托管自动调度 SHALL NOT 因此超过 workLimit，SHALL NOT 用该临时名额接纳新 Draft
- **AND** 该任务 SHALL 保持临时名额的容量归属和托管身份，当前等待原因 SHALL 按领域事实更新

#### Scenario: 临时名额结束恢复原事实
- **WHEN** 临时名额因 Ready、blocker、失败、Human 停止或终态结束
- **THEN** 任务 SHALL 按当前领域事实重新计算分组和等待原因
- **AND** 托管 SHALL 按当前授权、暂停和领域资格决定后续验收，SHALL NOT 因名额结束创建 Turn

### Requirement: 人工启动使用临时工作名额

当 Human 在 Change 范围显式启动一个属于阻塞组的托管 Change 的工作时，系统 SHALL 为该次启动建立一个可恢复的临时工作名额，记录来源命令、Change、开始时间和原因。该名额 SHALL 保留托管任务身份和容量归属，当前阻塞原因 SHALL 从领域事实投影；启动请求本身 SHALL NOT 被解释为问题已解决。临时名额 SHALL 在本次启动的自动推进循环结束（Ready、blocker、导致循环停止的失败、Human 停止 WorkRound 或 Change 终态）时结束，并按当前领域事实重新计算分组和等待原因。每个 Change SHALL 最多一个活动临时名额；同一启动命令重试 SHALL 返回同一事实。临时名额 SHALL 与托管自动工作组占用分开统计和展示；托管自动调度 SHALL NOT 因临时名额超过 workLimit，Human 显式启动 MAY 使实际运行数超过 workLimit。托管暂停、接管或重启 SHALL NOT 静默取消已成立的临时名额；只有用户明确停止或循环结束才 SHALL 结算。

#### Scenario: 阻塞任务获得人工启动名额
- **WHEN** Human 显式启动一个阻塞组中的托管 Change 的工作
- **THEN** 系统 SHALL 建立临时工作名额并启动或继续 WorkRound 自动推进循环
- **AND** 该任务 SHALL 保持容量归属和托管身份；当前等待原因 SHALL 由领域事实决定

#### Scenario: 临时名额与自动名额分开统计
- **WHEN** 自动工作组已满，而 Human 启动一个阻塞组托管任务
- **THEN** 实际运行数 SHALL 允许超过 workLimit，界面 SHALL 显示自动占用和人工启动数
- **AND** 托管自动调度 SHALL NOT 因该名额超过 workLimit，SHALL NOT 用该名额接纳新 Draft

#### Scenario: 重复启动幂等
- **WHEN** 同一 Human 启动命令被重试，或同一 Change 已存在活动临时名额
- **THEN** 系统 SHALL 返回同一临时名额事实，不重复计数或创建第二个名额

#### Scenario: 循环结束恢复原事实
- **WHEN** 临时名额因 Ready、blocker、失败、Human 停止 WorkRound 或 Change 终态结束
- **THEN** 任务 SHALL 按当前领域事实重新计算分组和等待原因
- **AND** 托管 SHALL 按当前授权、暂停和领域资格决定后续验收，SHALL NOT 因名额结束创建 Turn

#### Scenario: 托管暂停或接管不取消人工启动
- **WHEN** 托管暂停或接管发生在人工启动循环期间
- **THEN** 临时名额 SHALL 保留，WorkRound SHALL 继续按 Change 范围事实推进
- **AND** 托管 SHALL 只停止自身新的自动请求

#### Scenario: 重启保留待继续名额
- **WHEN** Host 重启时存在活动临时名额
- **THEN** 系统 SHALL 保留该事实并显示为暂停待继续，SHALL NOT 重复创建名额或自动创建 Turn
- **AND** 用户明确 play 后 SHALL 继续同一操作

#### Scenario: 非托管或已在工作组的任务不创建临时名额
- **WHEN** Human 启动的 Change 未纳入托管，或已在托管工作组
- **THEN** 系统 SHALL NOT 创建临时名额
- **AND** 实际执行仍按该 Change 与 Session 的原准入规则处理

### Requirement: 居中弹窗管理容量和具名托管任务
编辑入口 SHALL 打开公共居中 Dialog。第一块 SHALL 提供工作与阻塞名额编辑及保存，第二块 SHALL 呈现当前托管任务。任务 SHALL 采用扁平的标题、状态、操作三列布局，标题左对齐且展示对应 Change 的真实标题，状态置于中列，按钮组右对齐。系统 SHALL 按任务实际 Change 身份读取标题，不依赖当前 Board 筛选或分页，不以原始 ID 作为正常主标题；长标题 SHALL 可阅读完整内容。标题读取失败 SHALL 显示明确的读取失败及恢复入口，SHALL 不隐藏任务或编造标题。

任务行 SHALL 沿用项目共享按钮语义、图标、字号和表面规则，通过对齐、留白和必要的弱分隔区分，不逐行套卡片或添加装饰性表格外框。原任务导航、接管、适用的原验收恢复入口、失败详情与验收观察 SHALL 保持可达；任务列表 SHALL 仅显示当前活动托管关系，按已提交事件回读；每行仅显示标题、具体状态和适用操作。表头、常驻刷新、重复的归属标签 SHALL 省略。历史失败和验收观察 SHALL 收在该任务的同一个默认折叠详情内，仅在有内容时提供详情操作。读取失败 SHALL 保留就地重试。动作 SHALL 按真实资格显示，SHALL 不对 Running 项显示不适用的原验收恢复入口。仅保留必要标签、状态和诊断，不显示授权说明等大段描述。

#### Scenario: 查看和操作任务
- **WHEN** 用户打开管理弹窗
- **THEN** 容量编辑 SHALL 位于任务列表之前，每项 SHALL 显示真实标题、独立状态列及右对齐操作
- **AND** 点击标题 SHALL 打开对应 Change；接管 SHALL 到达托管 owner，验收处理 SHALL 打开该 Change 原验收恢复界面，不由展示状态推断成功

#### Scenario: 当前队列与按需详情
- **WHEN** 用户浏览当前托管队列，或任务因接管、结算退出活动托管
- **THEN** 列表 SHALL 只展示活动 Change 的可打开标题、具体状态和可用操作，等待原因直接作为状态；当前队列 SHALL 随托管或 Change 更新而回读
- **AND** 有历史失败或验收观察时 SHALL 可展开每项的详情查看，再次收起后仅保留当前状态；成功读到空列表和读取失败 SHALL 可区分，失败可重试

#### Scenario: 按设置行编辑容量
- **WHEN** 用户打开容量编辑或调整工作名额、阻塞名额
- **THEN** 两项 SHALL 逐行展示，名称在左、数字输入在右；仅当输入与已保存容量有差异时，容量标题行右端 SHALL 显示共享的取消与确认图标操作
- **AND** 改回原值或取消 SHALL 收起操作且不提交；确认 SHALL 提交当前两项容量，保存成功后 SHALL 收起操作

#### Scenario: 容量保存失败
- **WHEN** 用户输入非法容量、低于占用的容量或保存失败
- **THEN** 弹窗 SHALL 保留输入与明确失败，实际容量及任务 SHALL 不被错误改写
- **AND** 修正并保存成功后 SHALL 回读实际配置与计数

#### Scenario: 弹窗内容和标题可恢复读取
- **WHEN** 任务不在当前 Board 页、标题发生修改、标题读取失败或任务列表为空
- **THEN** 弹窗 SHALL 仍按实际任务读取并更新标题，读取失败 SHALL 保留任务与可重试提示，空列表 SHALL 呈现简短空态
- **AND** 删除与终态变化 SHALL 沿原结算事实更新，不制造永久空白任务行

#### Scenario: 窄窗口与键盘操作
- **WHEN** 用户收窄窗口、增大字号、用键盘打开和关闭弹窗或阅读长列表
- **THEN** 标题、状态、操作 SHALL 保持关联且可达，弹窗内容 SHALL 在窗口内滚动，焦点 SHALL 可见并在关闭后返回编辑入口
- **AND** 关闭管理弹窗 SHALL 不暂停托管、接管任务或执行未保存的容量修改
