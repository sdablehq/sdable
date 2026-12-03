# user-interface/workspace-navigation Specification

## Purpose

项目路由决定主页面与当前讨论。导航栏按可见范围展示会话和分组，在折叠、分页、排序与重进时保持用户的选择。

## Requirements

### Requirement: 主展示区按页面与讨论目标互斥打开

系统 SHALL 在已注册 Project 内由单一路由选择 Changes、Specs、Principles 或 Settings 主页面，并投影对应 SessionSpace 的 Chat Rail。Human 选择总体或 Subject Discussion 时，Main SHALL 展示该 Session 或本地 Draft；返回页面或选择 Change Detail 时 SHALL 展示该目标。Transcript 与 Composer SHALL 只属于显式选中的讨论，SHALL NOT 叠加来自另一 SessionSpace 的正文或第二个 Assistant，也不得因后台事件切换当前目标。

#### Scenario: Human 在总体与 Subject Chat Space 之间切换

- **WHEN** Human 在 Changes SessionSpace 中打开总体 Chat Space，随后打开 Change A 的 Chat Space
- **THEN** 主展示区域 SHALL 从不关联具体 Change 的 Session 切换为只属于 Change A 的 Session 和对话
- **AND** 系统 SHALL NOT 同时保留另一个 Change 详情或把总体 Session 解释为 Change A Session

#### Scenario: Human 切换主导航场景

- **WHEN** Human 从 Changes 切换到 Principles 或 Settings 等另一个主导航场景
- **THEN** Chat Rail 的 New Session 控件和分割线 SHALL 保持固定，当前 SessionSpace 的列表 SHALL 向右移出，目标 SessionSpace 的列表 SHALL 从左移入
- **AND** 两个 SessionSpace 的分组、Session、Transcript 和 Draft SHALL NOT 混合展示或相互转换

#### Scenario: 主导航连接同一个抬升工作区

- **WHEN** Human 打开 Changes、Specs、Principles 或 Settings 任一主导航
- **THEN** Main workspace 与 Chat Session Rail SHALL 从顶部到底部占满可用高度，不保留上下外间距；Chat Session Rail 的四角 SHALL 保持直角
- **AND** Main workspace SHALL 无外边框、仅左上角与左下角使用圆角；当前 Nav 项 SHALL 使用相同的左侧圆角、直角右侧并无阻挡地连接 Main workspace
- **AND** Main workspace 与当前 Nav 项 SHALL 使用同一主题主区域底色，未选中的 Nav 区域 SHALL 使用同一主题侧栏底色；默认 light SHALL 保留白色主区域与灰色侧栏，默认 dark SHALL 使用中性暗色，用户自定义 SHALL 消费唯一 Appearance 投影；Changes 场景 SHALL 保留当前 Nav 项与 Main workspace 连续的同一固定点阵背景，并按主题保持可读
- **AND** 当前 Nav 项 hover 时 SHALL 保持抬升背景不变，只有未选中的 Nav 项 MAY 使用 hover 背景

#### Scenario: Settings 保留 Chat Rail

- **WHEN** Human 打开 Settings 主导航
- **THEN** Settings SHALL 作为 Main workspace 的当前内容展示，当前 Settings SessionSpace 的 Chat Rail SHALL 继续显示在右侧
- **AND** Settings 内部栏目 SHALL 仅作为较弱的次级导航，不得替代主导航或遮挡 Settings Session

### Requirement: Changes Rail 按批展示可滚动的总体会话

Changes 总体分组 SHALL 默认展开，按既有顺序展示前十个非归档 Project Session，包括未恢复的 Legacy Session。折叠时 SHALL 隐藏 Session 条目和“显示更多”入口，重新展开时 SHALL 恢复原有展示数量且不改变当前 Session 选择。超过十个时 SHALL 提供“显示更多”入口，每次追加展示至多十个，直到全部可见。总体分组 SHALL NOT 提供手动返回首批的操作。显示“显示更多”时，按钮到滚动列表可用区域左右可见边缘的距离 SHALL 相等。展示上限 SHALL NOT 导致删除、归档或拒绝选择其余 Session。右侧 Rail 的列表区域 SHALL 在内容超过可用高度时纵向滚动，使全部已展示条目和后续“显示更多”入口可达，New Discussion 控件 SHALL 保持在顶部。

#### Scenario: 项目讨论标题仅展开或折叠分组

- **WHEN** Human 点击项目讨论标题，或在标题获得焦点时按 Enter、Space
- **THEN** 该分组 SHALL 在展开与折叠之间切换，并更新展开指示
- **AND** 折叠时 Session 条目与“显示更多”入口 SHALL 不可见且不进入焦点顺序；再次展开 SHALL 恢复原有展示数量
- **AND** Session 条目 SHALL 仍可独立打开

#### Scenario: 项目级会话逐批展开

- **WHEN** Changes 总体分组有超过十个非归档 Session
- **THEN** 默认 SHALL 展示前十个，并出现“显示更多”入口，按钮到列表左右可见边缘的留白 SHALL 相等
- **AND** 每次点击 SHALL 沿既有顺序追加至多十个；仍有后续会话时 SHALL 保留同样对齐的“显示更多”，全部展示后入口 SHALL 消失
- **AND** 加载后续批次或全部展示后，总体分组 SHALL NOT 提供手动返回首批的入口，包括可聚焦的隐藏控件

#### Scenario: 展开后可滚动到最后一个会话

- **WHEN** 已展示的 Change 分组与项目级 Session 超过右侧 Rail 的可用高度
- **THEN** Human SHALL 能在右侧列表内滚动并到达最后一个已展示 Session
- **AND** New Discussion 入口 SHALL 保持可见。Board 刷新、筛选或翻页时，Rail 保留自身已加载页、继续读取的位置和所选会话

### Requirement: 总体会话按自身已接纳的新一轮运行前移

Changes 总体分组中的非归档根 Session 每次被 Core 接纳自身新一轮运行后，列表 SHALL 立即将该 Session 移到本项目总体分组首位，无需等待输出结束。多个会话先后开始运行时，后开始的 SHALL 排在前面；未被前移会话的相对顺序 SHALL 保持。运行依据 SHALL 来自 Core／Host 的真实运行事实，SHALL NOT 由点击发送、仅入队、Steering、本地等待、未读变化或其他会话的运行推断。同一轮运行的重复通知、输出更新及结束结果 SHALL NOT 再次触发前移。运行完成、失败或被停止后，列表 SHALL 保留已经形成的顺序；正常刷新 SHALL 恢复已保存的顺序。

前移 SHALL 在截取可见条目之前作用于完整的总体会话列表。前移 SHALL NOT 改变分组折叠状态、已展开数量、当前选择、主区域或会话归属。Change Subject 分组、其他 SessionSpace、其他 Project 和嵌套子会话 SHALL 保持各自既有排序规则。

#### Scenario: 新项目会话在首个输入接纳后置顶

- **WHEN** Host 接纳一个新 Changes 项目会话的首个 Human Turn，且该 Turn 仍在输出
- **THEN** 项目会话列表 SHALL 立即把已建立的 Session 放到顶部，无需等待 Agent 输出结束
- **AND** 其固定归属、活跃标记和其余会话的相对顺序 SHALL 保持；刷新后 SHALL 保留已建立 Session 的排序

#### Scenario: 已有全局讨论开始新一轮运行

- **WHEN** Changes 总体分组中一个已有且非归档的根 Session 被 Core 接纳自身新一轮运行
- **THEN** 该会话 SHALL 在该轮输出结束前移到总体分组首位，并显示既有运行指示
- **AND** 其余会话 SHALL 保持相对顺序，当前主区域及选择 SHALL 保持不变

#### Scenario: 多个会话先后运行且收到重复通知

- **WHEN** 全局讨论 A 开始新一轮运行，随后 B 开始新一轮运行，之后又收到 A 同一轮运行的重复通知、输出更新或结束结果
- **THEN** 列表 SHALL 保持 B 在 A 前面，其余会话相对顺序不变
- **AND** A 再次被接纳一个不同的新运行轮次时 SHALL 移到 B 前面

#### Scenario: 运行结束与刷新保留前移结果

- **WHEN** 已前移的全局讨论运行完成、失败或被停止，随后 Human 刷新界面
- **THEN** 列表 SHALL 保留该运行已经形成的顺序，不因结束状态回落或因恢复旧运行快照再次重排
- **AND** 运行、未读和错误指示 SHALL 继续按其既有事实更新

#### Scenario: 未显示的会话运行后进入首批

- **WHEN** 全局讨论列表超过十个会话，位于当前已展示范围之外的会话开始新一轮运行
- **THEN** 该会话 SHALL 移到总体列表首位，并在分组展开时进入当前可见范围
- **AND** 已展示数量 SHALL 保持不变，其他会话仍可通过既有“显示更多”和滚动到达
- **AND** 分组已折叠时 SHALL 保持折叠，再次展开后 SHALL 显示前移后的顺序

#### Scenario: 未接纳的发送与范围外运行不改变总体排序

- **WHEN** Human 仅点击发送但该轮尚未被接纳或接纳失败，或发生未读变化、子会话运行、具有 Change Subject 的会话运行、其他 SessionSpace 或其他 Project 的运行
- **THEN** 当前项目的 Changes 总体会话顺序 SHALL 不因此改变
- **AND** 其他分组和项目 SHALL 保持其既有选择、归属与排序规则

### Requirement: 工作区收窄优先保留主区域
工作区 SHALL 优先缩窄右侧会话栏，再缩窄左侧导航栏，然后才压缩中间区域。窄窗 SHALL 将右栏、左栏依次改为可打开关闭的面板，保留相同内容和导航能力，SHALL NOT 将三栏堆叠成长页面。

#### Scenario: 连续缩窄窗口
- **WHEN** 窗口从宽桌面持续缩窄
- **THEN** 右栏 SHALL 从 260px 缩到 200px，随后左栏从 176px 缩到 144px，期间中间区域尽量保留 760px
- **AND** 960px 及以下右栏改为面板，760px 及以下左栏也改为面板，主区域利用释放的空间

#### Scenario: 窄窗侧栏可恢复
- **WHEN** Human 在窄窗打开侧栏、按 Escape 或点击关闭区域，或重新放大窗口
- **THEN** 侧栏 SHALL 可打开、关闭且恢复桌面位置，现有内容与选择 SHALL 保留，关闭后焦点返回其入口

### Requirement: Changes 总体 Discussion 标题不借用队列名称

系统 SHALL 在 Changes SessionSpace 中为无 Change Subject 的 Discussion 展示当前 Session 标题；尚未建立 Session 的 Draft SHALL 展示既有 Draft 标题。Header SHALL NOT 为这两种状态显示“工作队列”或空白副标题。队列名称 SHALL NOT 用作 Session 归属或上下文。拥有 Change Subject 的 Discussion SHALL 继续展示 Change 标题与 Session 标题；其他 SessionSpace 的标题上下文 SHALL 保留既有表达。

#### Scenario: Human 打开 Changes 总体讨论

- **WHEN** Human 打开 Changes 总体 New Discussion Draft 或已建立的无 Subject Session
- **THEN** Header SHALL 只显示对应的讨论标题，不生成副标题元素或“工作队列”文字
- **AND** SessionSpace 与 Subject SHALL 保持其既有权威身份

#### Scenario: Human 打开具有明确上下文的讨论

- **WHEN** Human 打开具有 Change Subject 的 Discussion 或其他 SessionSpace 的总体 Discussion
- **THEN** Header SHALL 保留该范围原有的标题与有意义的上下文

### Requirement: 页面导航由单一路由状态决定

系统 SHALL 由一份页面路由状态决定主导航选中项、Main 内容、Chat Rail 的 SessionSpace 和 Settings 子栏目。各入口 SHALL 提交路由目的地，SHALL NOT 独立维护 Settings、Behavior、Guide 显示开关。路由变化只改变界面位置，SHALL NOT 修改已建立 Session 的归属或停止其后台任务。

#### Scenario: 从任意页面配置 Agent

- **WHEN** Human 在 Board、Chat 或尚无可用 Agent 时点击配置 Agent
- **THEN** 系统 SHALL 原子进入 Settings 的 Agent 栏目，选中左侧 Settings 并显示 Settings Chat Rail，清除原场景的可见 Chat，不把配置内容叠在原页面下方
- **AND** 配置 Agent 动作 SHALL 使用 Settings 图标

#### Scenario: 从 Settings 返回或打开 Settings Session

- **WHEN** Human 从 Settings 打开其 Session 或切换回 Changes
- **THEN** 主导航、Main 与 Chat Rail SHALL 同时跟随目的地，SHALL NOT 保留另一场景的内容

### Requirement: Project 场景指引页面暂时隐藏且不产生读取

应用 SHALL 暂时不提供 Project 场景指引主页面、导航入口、页头创建动作、待审计数及其组件挂载。不可见容器、保留的页面源码和失效的展示消费者 SHALL 不产生指引读取、投影订阅或刷新。隐藏 SHALL 不改变 Guide 数据、SessionSpace 归属、Accepted/Draft 与精确修订、Change 的接受及使用记录，也不关闭既有 Agent 指引能力。未来页面重新设计 SHALL 通过新的 Proposed 差量确定，不从暂留源码推断入口恢复。

#### Scenario: 项目导航不提供场景指引入口

- **WHEN** Human 打开项目、展开主导航、查看页头或切换其他工作面
- **THEN** 系统 SHALL 不提供 Project 场景指引入口、创建动作或待审数量，也不挂载该页面
- **AND** Changes、Specs、Principles、Settings 及其讨论隔离 SHALL 保持既有行为

#### Scenario: 隐藏指引不响应无关项目变化

- **WHEN** 隐藏页面期间项目发生 Session、Preview、Change 等投影事件，或应用重挂载、恢复可见与恢复准入
- **THEN** 系统 SHALL 不为 Guide 导航计数或隐藏页面发起指引读取及订阅
- **AND** 已有指引及接受状态 SHALL 保留，真实 Agent 仍可按原协议读取 Accepted、提出 Draft 和登记合法修订的使用

### Requirement: Running Change 固定区域提供独立滚动与折叠

该区域 SHALL 使用与“全局讨论”一致的“短横线、标题、伸展横线”分界标题，标题 SHALL 复用当前阶段文案“Running”，按区域标题的共享规则展开和折叠。

区域内容超过可用高度时 SHALL 在区域内纵向滚动，使全部已展示 Running Change、其会话和“显示更多”入口可达。固定区域 SHALL 以全宽底部分割线和向下投影阴影与下方滚动列表分隔，保持浮于列表之上的视觉层级；滚动下方列表 SHALL NOT 改变该区域的位置或视觉层级。区域 SHALL 复用 Change 分组标题的展开/收起、会话嵌套、Session 选择、拖拽和分页语义；Change 详情 SHALL 从 Board 打开，不由分组标题提供入口。

#### Scenario: 固定区域与滚动列表各自可达
- **WHEN** Running Change 区域与下方列表的已展示内容超过 Rail 可用高度
- **THEN** Running Change 区域 SHALL 在自身区域内纵向滚动，使全部已展示 Running Change、其会话和“显示更多”入口可达
- **AND** 下方列表 SHALL 独立纵向滚动，New Discussion 控件 SHALL 保持在 Rail 顶部
- **AND** 固定区域的全宽底部分割线和浮层阴影 SHALL 保持可见，不被区域内部滚动裁切

#### Scenario: 区域标题折叠与既有交互
- **WHEN** Human 点击 Running Change 区域标题整行，或在标题获得焦点时按 Enter、Space
- **THEN** 区域 SHALL 切换展开与折叠状态并更新 aria-expanded
- **AND** Change 选中高亮、会话选择、展开会话和拖拽 SHALL 保持原有归属与语义，SHALL NOT 打开或创建 Session

### Requirement: Changes Rail 区域标题整行可点击

Changes Rail 的 Running 区域标题与 Changes 总体分组标题 SHALL 使用同一整行可点击呈现：标题 SHALL 在 Rail 宽度内居中，整行 SHALL 作为单一按钮和焦点目标，右侧 SHALL NOT 附加折叠箭头或独立展开控件。整行 hover 或 focus 时 SHALL 显示共享的投影阴影，以表达可点击和浮于列表之上的层级；折叠状态 SHALL 由 aria-expanded 表达，SHALL NOT 依赖箭头。点击整行或在焦点时按 Enter、Space SHALL 在展开与折叠之间切换；切换 SHALL NOT 打开或创建 Session，也 SHALL NOT 改变当前 Change 或 Session 选择。

#### Scenario: Running 区域标题整行可点击
- **WHEN** Human 查看 Running 区域标题
- **THEN** 标题 SHALL 在整行内居中，右侧不显示箭头
- **AND** 整行 hover 或 focus 时 SHALL 显示共享阴影
- **AND** 点击整行 SHALL 只切换该区域展开状态并更新 aria-expanded

#### Scenario: 全局讨论标题整行可点击
- **WHEN** Human 查看 Changes 总体分组的“全局讨论”标题
- **THEN** 标题 SHALL 使用与 Running 区域标题相同的整行居中、无箭头和 hover/focus 阴影呈现
- **AND** 点击整行或使用键盘 SHALL 只切换该分组展开状态，SHALL NOT 打开已有 Session 或创建新 Session

#### Scenario: 标题键盘操作与选择保持
- **WHEN** 标题获得焦点并按 Enter 或 Space
- **THEN** 分组 SHALL 在展开与折叠之间切换并更新 aria-expanded
- **AND** 当前 Change 或 Session 选择 SHALL 保持不变
- **AND** 折叠 SHALL 只隐藏该区域内容，SHALL NOT 改变下方其他分组的滚动位置或选择

### Requirement: Change 分组标题整行切换折叠

Changes Rail 的 Change 分组标题 SHALL 与身份色标保持紧凑间距，并 SHALL 作为整行单一按钮和焦点目标切换该分组的展开与折叠。标题 SHALL 左对齐，右侧 SHALL NOT 附加折叠箭头或独立展开控件；整行 hover 或 focus 时 SHALL 显示共享的 hover 表面。点击整行或在焦点时按 Enter、Space SHALL 切换折叠并更新 aria-expanded。该切换 SHALL NOT 打开或选择 Change、打开或创建 Session，也 SHALL NOT 改变当前 Change 或 Session 选择。Change 详情 SHALL 从 Board 进入，Changes Rail 的分组标题 SHALL NOT 提供详情入口。WorkRound 摘要 SHALL 与该标题共用同一左线；无主 Session 行 SHALL 保持既有左缩进。该呈现 SHALL NOT 改变 Running 与 Changes 总体区域标题的全宽居中呈现。

#### Scenario: Change 分组标题整行折叠
- **WHEN** Human 点击 Change 分组标题整行，或在标题获得焦点时按 Enter、Space
- **THEN** 该分组 SHALL 切换展开与折叠状态并更新 aria-expanded
- **AND** 标题 SHALL 左对齐、不显示右侧箭头，整行 hover 或 focus 时 SHALL 显示共享表面
- **AND** SHALL NOT 打开或选择 Change，SHALL NOT 打开或创建 Session，也 SHALL NOT 改变当前 Change 或 Session 选择

#### Scenario: Change 详情从 Board 打开
- **WHEN** Human 激活 Changes Rail 的 Change 分组标题
- **THEN** 系统 SHALL NOT 打开该 Change 的详情
- **AND** Change 详情 SHALL 继续从 Board 进入

#### Scenario: 摘要与标题同左线
- **WHEN** Human 查看带 WorkRound 摘要的 Change 分组
- **THEN** WorkRound 摘要 SHALL 与 Change 分组标题共用同一左线
- **AND** 无主 Session 行 SHALL 保持既有左缩进
- **AND** 有 Project 身份色标的标题 SHALL 紧邻该标记，间距小于原布局

### Requirement: 项目页头与分组属于当前路由

同一 Project 的主页面 SHALL 只在顶层标题区显示一个页面标题，以页面为范围提供相应的操作、计数与可访问名称。Changes 与 Project Behavior 为两个默认展开、子项缩进并带语义图标的导航组。后者按 Principles、Specs 排列；各组的展开选择属于该次挂载的导航。

#### Scenario: 分组折叠与页面切换独立
- **WHEN** Human 点击分组标题或以 Enter、Space 切换分组
- **THEN** 只有该组的展开指示及子项可见性、焦点顺序发生变化，当前页、选中项与 Session 保留，恢复后可继续键盘导航

#### Scenario: 页头按当前对象提供创建动作
- **WHEN** Human 在 Board、Cancelled、Principles、Specs 与 Settings 之间切换
- **THEN** Board 页头 SHALL 在原手动新建 Change 按钮的位置只提供一个「文档＋」图标按钮，可用鼠标或键盘打开既有手动创建表单；该动作有本地化可访问名称及悬停、聚焦提示，页头不另设讨论创建或其他替代入口；Cancelled 只显示标题与数量；Principles 提供讨论创建与直接创建；Specs 在数量旁保留提议新增 Spec，进入受控 Change
- **AND** 内容从所属列表、范围选择或空态开始。Principles 直接创建使用加号与本地化对象名，其讨论创建和新对话各有不同的语义图标、可访问名及原动作资格

#### Scenario: 打开讨论只准备当前输入
- **WHEN** Human 在 Changes 中打开或重新打开普通 New Session，准备与 Agent 讨论一个新的 Change
- **THEN** 主区打开相应的空白 Composer 并取得初始焦点，普通新讨论清除旧输入、Subject、关联 Change 和创建目标；首条发送前不创建 Session、Change 或调用 Agent

### Requirement: 会话侧栏以当前 Space 的项目查询与讨论目标为边界

侧栏 SHALL 保留固定的新讨论入口与独立列表，按当前 Space、Subject 和权威 Session 归属呈现条目。只有主区正在阅读的同一讨论能与选中行形成连续表面。后台事实只改变对应行；计数、归档与活动投影由原 owner 提供。各 Space 已展示的 Session 行 SHALL 从 SessionController 读取并订阅该行的会话级 active；收到变化即更新图标，无需等待列表刷新、翻页、正文或执行回执。

#### Scenario: 讨论打开、返回与异步归档
- **WHEN** Human 选择根 Session 或其子项，再切换页面，或归档期间选择了另一讨论
- **THEN** 根会话打开原对话与可用 Composer，子项打开只读详情。离开讨论即取消侧栏与主区的视觉连接，保留所选身份及治理事实。可见会话成功归档才返回所属工作面并同步导航；迟到结果不覆盖新选择，失败保留原入口
- **AND** 新对话控件固定在列表顶端，静态悬停保留原点击与拖拽行为。只有已有内容且符合资格的 Changes 总体讨论提供总结为 Change，Change 的方案讨论按对应对象打开

#### Scenario: 可见分组来自已取得的数据
- **WHEN** 同一 Space 的 Change、根 Session、从属 Session 或阶段发生变化
- **THEN** 终态 Change 离开活跃侧栏和新讨论目标。可独立显示的非归档根会话归入各自非终态 Change，子只列在原父下；WorkRound 绑定的 worker、reviewer 及其下属由所属轮次入口呈现，不在列表另立行。没有 Change 分组时保留总体讨论，只有两组同现才显示分隔；加载、分页或读取失败各自可见
- **AND** 会话行使用左对齐标题及独立右侧状态区。旧阶段标题可淡化，错误及活动标记保持可读，不用日志或页面点击制造运行事实

#### Scenario: 会话在后台完成后回到前台
- **WHEN** 某根会话在后台完成，Human 尚未在前台查看该讨论
- **THEN** 该行以一个完成待查看标记提醒；仍有实际运行活动时先显示运行。进入该讨论且窗口在前台时清除标记，同一完成通知重放不重新点亮；普通未读消息、子项日志和失败不能产生该标记

#### Scenario: 当前 WorkRound 决定分组所在区域
- **WHEN** 查询给出正在工作或因 Human blocker 等待且尚未结算的 Running Change，随后该轮结算或改为其他暂停原因
- **THEN** 该组先唯一地列于固定 Running 区域，随后唯一地列于下方可滚动列表；未知投影不推定正在工作，没有活动组时移除固定区域和占位，列表与查询反馈仍可访问

#### Scenario: 列表请求在途时会话开始和结束

- **WHEN** 一个已展示的会话开始工作，随后结束，而会话列表的刷新请求仍未返回
- **THEN** 侧栏 SHALL 根据两次活动通知依次显示、撤下该行运行图标。已折叠的子行也 SHALL 按真实活动计入可见父行。来自其他项目的通知不得改写此行。

#### Scenario: 首次打开与恢复期间活动继续变化

- **WHEN** 打开、恢复窗口或展开会话行时，该会话已有活动，且活动在读取期间改变
- **THEN** 侧栏 SHALL 从所属 Session 恢复最新值；迟到快照、旧项目返回和重复通知均不得覆盖较新的活动。读取失败 SHALL 通过已有读取错误和重试路径恢复，失败本身不代表会话空闲。

### Requirement: Changes 侧栏按当前 Change 分页的实际变化更新

Changes 侧栏 SHALL 按所属 Project 和当前活跃 Change 查询窗口消费已提交的展示或成员变化。可直接确定的行变化 SHALL 就地应用；成员、排序或续页边界可能改变且需要查询时 SHALL 仅对账受影响的当前窗口。与本窗口无关的 Change 通知 SHALL NOT 触发分页读取或过时结果提示。

#### Scenario: 仅材料变化或更新页外标题
- **WHEN** 同项目写回 Definition、变更 Requirement 正文，或仅修改页外 Change 标题，当前窗口成员、续页和展示值均未改变
- **THEN** 当前窗口 SHALL 保持原列表、选择和查询反馈，且此次通知触发的 Change 分页读取次数为零

#### Scenario: 更新可见标题
- **WHEN** 已提交摘要为当前页同一 Change 提供新标题，成员和排序不变
- **THEN** 侧栏 SHALL 更新对应分组标题，保留其展开状态、当前位置和选择，且 SHALL NOT 重读当前页或显示过时结果提示

#### Scenario: 变化跨越查询边界
- **WHEN** 新建、删除、进入终态或阶段排序改变可能使 Change 进入或移出当前页，或仅改变下一页是否可达
- **THEN** 侧栏 SHALL 与原窗口权威查询的成员、顺序及续页结果一致，保留适用的页内展示顺序。游标失效时按现有规则恢复首页；其他分页窗口 SHALL NOT 因此重读

#### Scenario: 相关通知缺口和重读失败
- **WHEN** 打开或恢复窗口时发现本窗口相关通知缺失，或对账时收到重复、迟到或新项目的结果
- **THEN** 侧栏 SHALL 只对账相关窗口并保留较新已提交事实。失败时保留适用的已有页、展示错误并允许重试；其他域的版本变化 SHALL NOT 单独触发对账
