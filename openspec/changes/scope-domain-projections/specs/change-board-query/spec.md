## MODIFIED Requirements

### Requirement: 看板时间筛选入口及搜索范围明确区分

Board 和 Cancelled SHALL 在内容可视区域右侧提供固定的 filter icon；关闭时该图标 SHALL 不占据独立内容行，也 SHALL 不遮挡 Stage 栏和卡片。点击图标 SHALL 展开独立配置浮层，并在浮层中显示当前生效的相对时间表达式或固定起止日期时间。时间 SHALL 无全部选项；打开视图时默认最近七天，今天、最近七天、最近三十天 SHALL 横排紧凑展示，下一行 SHALL 展示开始至结束日期时间。

UI SHALL 将 now 显示为可识别的特殊时间值，并允许通过日历切换为固定时间或将结束恢复为 now。

日期 SHALL 可用现成日历选择。Board 和 Cancelled 的时间浮层 SHALL NOT 提供搜索；搜索入口 SHALL 统一位于项目全量列表。Authority 的字面子串搜索语义 SHALL 由共享查询边界持有。展示计数的 Stage SHALL 为匹配/全部，全部不受时间或搜索影响。Done 列 SHALL 不展示、请求或补读计数。UI SHALL 不展示本页/匹配/全部说明和无结果文案；查询失败不等于空结果。

#### Scenario: 横向浏览看板时筛选固定
- **WHEN** Human 在窄工作区横向滚动 Board 或 Cancelled 卡片区域
- **THEN** 时间筛选 SHALL 保持在主工作区可见区域右侧，不随卡片滚动，且仍可打开和应用筛选

#### Scenario: 筛选图标不占独立内容行
- **WHEN** Human 在 Board 或 Cancelled 查看关闭的时间筛选与 Stage 栏
- **THEN** Stage 栏 SHALL 从内容区顶部开始，筛选图标 SHALL 固定在独立侧边位置而不占据垂直行或遮挡 Stage 栏和卡片

#### Scenario: 图标打开独立时间筛选区域
- **WHEN** Human 点击筛选图标，或通过键盘激活筛选按钮
- **THEN** 系统 SHALL 打开独立时间筛选浮层，显示当前已应用的相对表达式或固定起止时间，并以该范围初始化草稿
- **AND** Escape SHALL 关闭浮层并将焦点返回同一个触发按钮，不应用未提交的草稿

#### Scenario: 紧凑筛选区分动态与固定时间
- **WHEN** Human 打开 Board 或 Cancelled 并应用快捷时间
- **THEN** UI SHALL 在时间浮层中显示可识别的相对起点与 now，手动固定日期 SHALL 显示明确日期时间，并通过图标的提示及无障碍名称提供当前生效范围；传输仅包含起止时间
- **AND** 空结果只投影零计数和空卡片区域，不显示空结果文案或重复计数说明

#### Scenario: 固定日期与 now 可单独选择
- **WHEN** Human 编辑起止日期或将结束选择为 now
- **THEN** 固定开始至 now SHALL 只更新结束，固定起止 SHALL 始终保持原值，快捷选项 SHALL 恢复完整相对范围
- **AND** 无效或反向范围 SHALL 明确拒绝且保留上次已应用筛选，不回退全部时间

### Requirement: 看板筛选不改变其他读取范围

筛选仅影响 Board 或 Cancelled 当前视图，不改变 Session 归属、项目级操作范围或领域事实。Chat Rail 的 Change 分组 SHALL 保持独立非终态范围，不受 Board 时间筛选影响。Board 与 Chat Rail SHALL 独立从同一已提交事实权威读取，各自保持独立事务、窗口、游标链、继续加载位置和选择；一侧读取不得等待另一侧。Session Rail SHALL 使用独立有界范围并保持历史可达；详情 SHALL 按身份独立读取。

#### Scenario: 隐藏运行中的 Change
- **WHEN** 时间筛选或已加载窗口隐藏运行中的 Change
- **THEN** Board 页头 SHALL NOT 提供项目级 Stop All 或读取其展示资格
- **AND** Session 及详情身份 SHALL 不因卡片不可见而失效

### Requirement: Board 与执行状态读取使用已提交快照并持续推进

Board、Cancelled、Chat Rail 和卡片操作 SHALL 通过所属 owner 的有界读事务取得当前已提交事实、同步依据和实际消费的执行提示；不同查询窗口、游标和 Stage SHALL 保持独立。首次打开、失效恢复和提交后 SHALL NOT 为读取方建立项目范围的摘要快照，也不得水合历史 Action、证据正文或附件。

读取 SHALL NOT 在 Tokio 调度线程上同步等待 SQL、连接或 owner 队列。慢 Git、评审材料观察、Agent 或外部进程等待 SHALL NOT 阻塞 Board 查询和同 Project 其他读取。队列饱和或读取超期 SHALL 返回明确忙碌或失败状态，SHALL NOT 伪造空结果或把旧快照当作新结果。

快照发布 SHALL 发生在业务事实和命令回执提交之后。读取失败 SHALL 保留同一逻辑范围已有结果和错误提示。过时快照、过时响应或较低 revision SHALL NOT 覆盖更新结果，也 SHALL NOT 授予卡片操作资格。

#### Scenario: 慢 Git 期间看板查询持续推进
- **WHEN** 评审或验收路径正在执行可控慢 Git，且并发 Board、Cancelled 和状态查询超过 Tokio 调度线程数
- **THEN** 每个查询 SHALL 在慢 Git 完成前通过有界 owner 读取取得完整已提交结果
- **AND** 界面 SHALL 保持现有卡片、计数、选择与滚动位置，不以加载状态替换已提交结果；其他 Project SHALL 继续可用

#### Scenario: 提交后快照更新
- **WHEN** 一笔 Change 或执行事实提交成功
- **THEN** 后续 Board 读取 SHALL 在当前范围的有界事务中看到完整新事实
- **AND** 提交完成前或失败时，Board SHALL 继续看到旧快照，SHALL NOT 看到部分更新或未提交状态

#### Scenario: 快照不可用与首次读取
- **WHEN** 消费者尚无窗口或当前窗口已失效
- **THEN** 首次读取 SHALL 通过 owner 有界读取取得当前范围的有限已提交事实，并保持固定页大小和游标边界
- **AND** 读取失败 SHALL 显示真实错误和重试入口，SHALL NOT 返回空结果、全量历史或未经提交的推测状态

#### Scenario: 过时快照不覆盖当前结果
- **WHEN** 旧 revision 的快照、迟到响应或后台刷新在更高 revision 已应用后到达
- **THEN** 系统 SHALL 丢弃或对账该结果，保持当前卡片、计数、游标和选择
- **AND** 快照或计数 SHALL NOT 单独授予操作资格；卡片操作仍 SHALL 按 Change 身份读取当前事实

### Requirement: 项目全量列表提供独立搜索与页码查询

系统 SHALL 在 Changes 的 Board 和 Cancelled 共用内容外层底部提供无可见文字的上拉把手，展开当前项目全部 Stage 的列表，不继承导航 Stage 或 Board 时间条件。把手 SHALL 随面板保持在其顶端，展开后指向下方并可点击收起；展开和收起 SHALL 使用平移过渡动画并尊重减少动态效果偏好。面板收起时内容 SHALL 不可聚焦或交互，详情覆盖时 SHALL 保持挂载。列表顶部 SHALL 提供靠右且不占满宽度的 title/description 搜索框，框内右侧 SHALL 提供搜索图标；SHALL NOT 显示独立关闭或刷新按钮。搜索图标和 Enter SHALL 可按当前条件重新查询。列表 SHALL 提供标题、创建时间、当前状态三列表头，表头与数据列对齐且在滚动时可见。底部 SHALL 使用成熟分页组件提供页码、上一页、下一页及每页条数。每页条数 SHALL 默认为 20，可选 10、20、50、100，本机偏好 SHALL 跨项目和重启保留；无效偏好 SHALL 使用默认值。搜索或条数改变 SHALL 返回第一页。列表 SHALL 按 createdAtMs 倒序、同时间 ID 升序，未知创建时间排最后且不得伪造时间；条目 SHALL 显示 title、创建时间和当前 Stage。

列表首次展开且无当前页结果时 SHALL 显示共享的加载反馈，未展开和收起期间 SHALL 不发起读取。当前项目的同查询成功页 SHALL 在收起期间保留，缓存仍在时重新展开 SHALL 直接显示；主动搜索、翻页、条数变化、重试或缓存回收后仍 SHALL 按实际需求读取。同查询刷新期间 SHALL 保留当前页。

Authority SHALL 在同一读取事务内执行项目隔离、搜索、计数、页码校正和分页，只水合当前页最多 100 条摘要，并复用 ChangeRuntime 投影。此列表采用标准服务端页码分页，允许索引上的 LIMIT/OFFSET，不承诺深页恒定耗时；Board 的阶段时间游标规则保持不变。页码 SHALL 为正整数，列表条数 SHALL 限定为上述选项，列表请求 SHALL NOT 混入游标、Stage 或时间条件。客户端 SHALL NOT 下载全量数据再分页。刷新 SHALL 按最新集合重新排序，保持有效页码，越界时校正到最后有效页；空集合页码为 1。系统 SHALL NOT 提供“有新记录”提示或在后台通知后抢占列表位置。

#### Scenario: 跨导航查询历史 Change
- **WHEN** Human 从 Board 或 Cancelled 打开全部 Change 并搜索
- **THEN** 查询 SHALL 覆盖当前项目所有状态与全部创建时间，包含 Cancelled，不包含其他项目
- **AND** 百分号和下划线 SHALL 作为普通字符搜索，Board 时间浮层 SHALL 不再存在搜索入口

#### Scenario: 页码与条数偏好
- **WHEN** Human 翻页、跳页或修改每页条数
- **THEN** Authority SHALL 只返回该页并保证相同创建时间的稳定顺序，条数偏好 SHALL 在重新打开后保留
- **AND** 修改条数或搜索 SHALL 回到第一页，非法请求 SHALL 明确拒绝

#### Scenario: 详情覆盖后返回原列表
- **WHEN** Human 点击列表条目并关闭现有 card-detail
- **THEN** 列表 SHALL 保持挂载且恢复原搜索、页码、条数和滚动位置，焦点返回原条目
- **AND** 被详情覆盖的列表 SHALL 不可交互，不创建第二份详情或领域状态

#### Scenario: 刷新与失败恢复
- **WHEN** Human 刷新列表，或查询失败后重试
- **THEN** 系统 SHALL 使用当前搜索与条数查询最新集合，并校正越界页码；同范围失败 SHALL 保留已有数据并明确标注未更新
- **AND** 新范围失败 SHALL 不显示旧范围数据，迟到响应 SHALL 不覆盖当前查询，失败 SHALL 不被解释为空结果

#### Scenario: 把手展开与收起
- **WHEN** Human 点击底部把手或使用键盘激活把手
- **THEN** 面板 SHALL 动画上移且把手停在面板顶端，展开状态只显示向下把手
- **AND** 展开的全量列表左下角 SHALL 为直角，父容器 SHALL NOT 以底部圆角裁剪列表；顶部两角 SHALL 保留圆角并裁剪内部内容，内部直角表面 SHALL NOT 穿透圆角；收起后 SHALL 恢复工作区原有圆角
- **AND** 再次激活或按 Escape SHALL 动画收起并保留搜索、分页及滚动状态，焦点回到把手
- **AND** 减少动态效果偏好 SHALL 停用位移动画，收起内容 SHALL 不可聚焦

#### Scenario: 紧凑表格搜索
- **WHEN** Human 在全量列表中查询或滚动
- **THEN** 搜索框 SHALL 保持紧凑且图标在框内右侧，标题、创建时间、当前状态表头 SHALL 固定并与行内容对齐
- **AND** 点击搜索图标或 Enter SHALL 查询当前条件，独立刷新、关闭按钮和入口文字 SHALL 不存在

#### Scenario: 首次展开按需读取并在重开时复用
- **WHEN** Human 第一次展开没有已缓存页的项目变更列表
- **THEN** 列表 SHALL 显示加载反馈并读取所选页，收起前的首屏 SHALL 不读取列表
- **AND** 收起后在同一项目和查询重新展开时 SHALL 直接显示保留页，主动搜索或重试仍 SHALL 发起读取

### Requirement: 看板列头紧凑展示读取状态

Board 与 Cancelled SHALL 在各列预留固定尺寸的状态图标位置，展示计数的列 SHALL 将其放在匹配/全部计数右侧。Done 列 SHALL 不展示计数或计数占位。该列实际读取期间 SHALL 展示加载图标；已有同逻辑范围结果时 SHALL 保留已有计数与可用卡片，并通过悬停提示及可访问说明表达正在更新、当前为上次结果。展示计数的列首次尚无结果时，计数 SHALL 显示“—”。读取成功后 SHALL 隐藏加载图标并保留占位。界面 SHALL NOT 为正常加载或后台刷新增删独立的加载或历史数据提示行；图标显隐 SHALL NOT 改变列头高度或挤动卡片区域。该呈现 SHALL 复用各列实际查询状态，不改变查询与失败恢复权威。

#### Scenario: 首次加载列数据
- **WHEN** 某列正在首次读取且尚无可用结果
- **THEN** 列头 SHALL 显示加载图标；展示计数的列 SHALL 显示“—”，不将未知数量显示为零
- **AND** 加载反馈 SHALL 有可访问说明，不新增独立加载行

#### Scenario: 保留已有结果完成后台刷新
- **WHEN** 某列已有同范围结果并开始刷新，随后返回相同结果
- **THEN** 列头 SHALL 显示加载图标，提示当前显示上次结果；展示计数的列 SHALL 保留已有数字
- **AND** 成功后 SHALL 隐藏图标并保留占位；刷新前、中、后的列头高度和卡片区域起点 SHALL 保持一致
- **AND** 其余列 SHALL 依各自查询状态展示，不因某列加载而统一转圈

#### Scenario: 刷新失败后重试恢复
- **WHEN** 已有结果的刷新失败，随后 Human 明确重试并成功
- **THEN** 失败状态 SHALL 停止转圈，保留同范围结果并明确标注未更新，实际错误和适用的重试入口 SHALL 保持可见
- **AND** 重试 SHALL 使用既有查询入口，实际读取期间展示加载图标，成功后清除已失效的错误和未更新提示
- **AND** 仅有结果过期而无实际读取 SHALL 不持续转圈；新范围失败 SHALL 不显示旧范围结果

#### Scenario: Done 分页和变动不读取计数
- **WHEN** Done 列首次可见、加载更多或收到成员及范围变动
- **THEN** Done 列 SHALL 保留游标分页及现有成员更新语义
- **AND** 界面 SHALL 不展示计数或计数占位，也 SHALL 不提交该列的初始或补读计数请求

## ADDED Requirements

### Requirement: Board 和 Session Rail 首屏按独立窗口读取

项目准备完成后 Board 与 Session Rail SHALL 独立加载、显示与失败恢复。Board SHALL 只读取当前可见 Stage 的第一页、已明确请求的后续页或必要计数；同一列按游标串行。Board 读取 SHALL NOT 为建立项目范围快照或发布比较基线而枚举无关 Change；Session Rail SHALL 只使用 SessionController 导航投影和实际需要的有界 Change 摘要。Board SHALL NOT 读取 Session、OpenSpec、Principles、证据正文、历史回执或 Git 材料。精确计数 SHALL 在独立读取中由所属查询范围的 Authority 聚合提供；卡片 SHALL 不等待计数，未结算的计数 SHALL 不显示为零。

#### Scenario: 首屏只组装当前页
- **WHEN** 打开含大量历史 Change、Session 和回执的项目
- **THEN** 每个已请求的 Stage SHALL 只组装其页范围所需的卡片，Rail SHALL 只组装自己的有界导航范围
- **AND** 隐藏窗口、后续页、跨域正文、项目级摘要重建和发布预热 SHALL NOT 被读取

#### Scenario: Rail 项目会话与非终态分组各读取十条

- **WHEN** Changes Session Rail 首次加载或读取下一页
- **THEN** Change 分组 SHALL 在 SQL 层排除 Done 和 Cancelled，并按每页十个 Change 读取
- **AND** 项目会话 SHALL 由 SessionController 独立读取，每页最多十个可显示的根会话，只传显示标题和导航所需的身份，使用稳定游标
- **AND** 工作区快照 SHALL NOT 重复读取项目会话列表；打开会话 SHALL 按其身份读取详情
- **AND** Rail SHALL 独立于 Board 卡片投影，仅返回分组身份和展示字段，以及同一页 Change 的 Coordinator 轮次摘要
- **AND** Coordinator SHALL 以本页 Change 身份一次限定会话家族范围，由 SessionController 读取会话导航；不读取其他 Change 的家族或待交互处理 ID；归属筛选 SHALL 使用 Project、Change 以及父 Session 的已有索引，不加载会话的上下文 Change 引用
- **AND** Rail 分组 SHALL NOT 读取 Definition 元数据、Requirement、执行回执或关联 Change 详情；导航 SHALL 复用 Project 读取连接的校验结果
- **AND** 轮次列表 SHALL 通过持久索引定位当前 Attempt 的未结束轮次，或最近历史轮次，并只解码所选轮次；历史绑定 SHALL 只读取 worker 和 reviewer 的 Session 身份

#### Scenario: 首屏分区迟到或失败
- **WHEN** 一个可见 Stage 或 Rail 的读取迟到或失败
- **THEN** 其他已经完成的分区 SHALL 能独立显示
- **AND** 重试 SHALL 只读失败的范围，旧项目结果 SHALL NOT 覆盖当前项目

### Requirement: 常规更新直接应用精确卡片摘要

Change 卡片摘要实际变化 SHALL 发布所属 Project 与 Change 的更新或删除，Board SHALL 在常规状态变化时按身份更新已有卡片而不重读列。新增、删除、跨列、排序或筛选成员变化 SHALL 只对账受影响的可见列及计数。无法确定缺失身份的同步缺口仍按当前消费范围恢复。

#### Scenario: 单个轮次变化更新对应卡片
- **WHEN** 一个 WorkRound 改变所属 Change 的可观察卡片摘要
- **THEN** Board SHALL 更新该 Change 的卡片
- **AND** 仅 Coordinator 展示状态改变时，Change 卡片通知 SHALL 携带所属 Change revision 和 WorkRound 状态，更新可见或在途页面中的匹配 Running 卡片
- **AND** 普通状态通知 SHALL NOT 读取或重建 Board 卡片、补读单卡、重查整列或改变查询成员和计数；无匹配卡片时 SHALL 等待正常页面读取
- **AND** 首窗 SHALL 在订阅建立并取得可用的事件基准后读取。重复或迟到的状态通知 SHALL NOT 覆盖较新卡片，通知缺口 SHALL 继续按现有可见范围恢复

### Requirement: 卡片点击后的执行阻碍可见

卡片 SHALL 只展示低开销的操作适用性和当前状态。Board 的首窗、续页与单卡回读 SHALL 使用相同摘要边界，不读取 Definition 修订、指纹、需求及上下文关联，不生成或传输 workspace 路径。Change 详情与实际使用路径的工作区投影 SHALL 继续按所属范围提供这些事实。Human 发起操作后，实际 owner SHALL 校验昂贵的当前准入事实。如果发现具体阻碍而未执行，系统 SHALL 用共享弹窗显示操作、所属 Change、结构化原因和可用后续动作。检查在途 SHALL 提供可见反馈，旧卡片的展示状态 SHALL 不授予执行资格。

#### Scenario: 按钮点击后发现实际准入阻碍
- **WHEN** Human 发起卡片操作，执行 owner 的即时检查发现阻碍
- **THEN** 页面 SHALL 显示具体阻碍弹窗，并提供可用的关闭或后续入口
- **AND** 该操作 SHALL 保持未执行，不得以按钮恢复原状作为唯一反馈

#### Scenario: Board 摘要与详情材料分离
- **WHEN** Human 打开 Board、读取续页或补读对应卡片
- **THEN** 摘要 SHALL 不读取 Definition 关联或返回 workspace 路径
- **AND** 打开对应 Change 详情后 SHALL 仍可读取真实 Definition 和需要的工作区路径

#### Scenario: 卡片只载入展示所需的所属事实

- **WHEN** Human 打开 Board、续页，或 Change 发布单卡变化
- **THEN** Board SHALL 使用 Change 卡片字段和 Coordinator 提供的当前 WorkRound 展示状态，运行中与等待人工均由 WorkRound 提供
- **AND** Board SHALL NOT 读取项目数据库归属、Session、Turn、Rail 导航身份、Action、Accept 计划、删除清理或副作用回执
- **AND** Done 卡片的托管合并角标 SHALL 由托管按 Change 身份提供，托管角标读取 SHALL NOT 读取 Change 或加载通用托管快照
