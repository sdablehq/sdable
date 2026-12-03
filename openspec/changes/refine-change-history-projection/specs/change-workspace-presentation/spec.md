## MODIFIED Requirements

### Requirement: 工作空间共用内容边界与只读阶段层级

系统 SHALL 共享内容边界、标签、间距和状态语义，删除旧详情阶段翻页叠卡及旧执行导航与存储选择。详情主卡的二级 Tab 底边线 SHALL 横贯卡片全宽，OpenSpec 与下方配置 SHALL 以单条分隔线明确分组，标题与内容保持紧凑间距；其他正文区块 SHALL 不使用装饰性分隔线，以留白、同级标题和展开内容的轻微缩进划分层级；详情主卡 SHALL 使用 application-visual-system 的主题 card 表面和极弱轮廓（light 浅投影、dark 无装饰阴影），阶段线 SHALL 保持平面只读投影；快捷状态摘要 SHALL 位于主卡外上方，居中且宽度略窄于主卡、使用紧凑高度，上方两角复用 Board 与主卡圆角，下半部叠入主卡背后，并有独立内边距；快捷摘要 SHALL 使用中性灰底且无独立投影。正文 SHALL 保持语义字号。切换动画 SHALL 短暂且遵循减少动画设置，不展示未选择的中间页面。

#### Scenario: 切换和窄窗口阅读
- **WHEN** 用户切换一级或二级导航或缩窄窗口
- **THEN** 内容 SHALL 保持可读、可操作且不横向溢出，隐藏面板 SHALL 不可获得键盘焦点

#### Scenario: 内容层级与阶段线
- **WHEN** 用户查看定义或切换工作空间
- **THEN** Description、已有内容的 OpenSpec SHALL 使用相同标题色、字号和左边界；空 OpenSpec SHALL 仅以灰色标题表达待完善状态，不渲染文档子导航，且标题下方至下一配置区 SHALL 使用紧凑间距，不保留文档正文占位；配置折叠项 SHALL 默认展开并允许手动折叠，用户已折叠状态 SHALL 在同一详情的投影刷新中保留；配置折叠项 SHALL 与 Description、OpenSpec 保持相同标题字号、字重、颜色及左边界；每个区域 SHALL 仅保留折叠栏中的唯一标题，不显示标题计数，已有编辑入口 SHALL 位于标题右侧，展开正文 SHALL 不重复标题。OpenSpec 内部文档 SHALL 使用低对比底色包裹，内部最高标题字号 SHALL 小于外层 OpenSpec 标题，较深标题 SHALL 进一步降低字号并保留 Markdown 原有语义；其余 Tab 内容 SHALL 使用一致的主内容表面，以留白和标题层级区分正文、配置、运行信息和记录；完整 Requirement、当前阻塞及历史记录卡片 SHALL 消费共享主题 card 表面（light 浅投影、dark 无装饰阴影），内部正文和材料不增加投影，区块间距 SHALL 大于标题与正文间距，展开配置正文 SHALL 轻微缩进，不为每个分区叠加圆角卡片；当前 attention SHALL 以可辨认的标题、语义文字及处理入口表达警示，编辑、证明缺口及恢复入口 SHALL 保持可见；编辑入口 SHALL 使用有可访问名称的图标；阶段线 SHALL 仅在详情展示

#### Scenario: 讨论内容直达共享 Header
- **WHEN** 用户打开 Change 的讨论视图
- **THEN** 聊天内容 SHALL 直接接到共享 Header 下方，不再显示 Session 标题行或预留其高度
- **AND** 已建立讨论的归档按钮 SHALL 仅位于讨论右上角不占布局高度的悬浮区域，保留现有归档命令、忙碌及禁用语义；草稿与空态 SHALL 不显示该区域

### Requirement: 运行阻塞与历史决定分区阅读

运行页 SHALL 仅呈现当前未处理的 blocker，记录页 SHALL 保留历史 blocker 与决定及其可证明的顺序。

#### Scenario: 当前阻塞与历史执行记录分区
- **WHEN** Core 投影 attention 或执行记录包含 blocker
- **THEN** 运行 SHALL 使用共享主题 card 表面及极弱轮廓（light 浅投影、dark 无装饰阴影）展示当前待处理阻塞及已决 WorkRound 与普通交互阻塞。WorkRound 事项的历史、折叠和处理依 agent-conversation-presentation 的「WorkRound blocker 摘要直达具体事项」。当前项 SHALL 以事项标题行、说明区和决策区呈现，阻塞区块标题与运行时、日志使用同一字号；事项标题行左侧为标题及紧随其后的时间，右侧为状态，区域之间以留白、分隔线或表面层级区分且保持紧凑，SHALL NOT 使用“说明”“决策”等分区小标题；既有处理入口 SHALL 保留。记录 SHALL 展示该 Change 的历史执行 blocker 与原始状态，历史失败 SHALL NOT 被标记为当前阻塞；启动依赖诊断入口 SHALL 位于记录

#### Scenario: 无当前 attention 不展示阻塞分区或高亮

- **WHEN** 运行页签只有已处理 blocker、没有 blocker，或普通数据刷新未产生新的当前 attention
- **THEN** 运行 SHALL NOT 播放进入背景高亮；存在已决 WorkRound 或普通交互 blocker 时 SHALL 保留折叠行，无事项时 SHALL 省略分区；已处理记录 SHALL 继续在记录页签可读
- **AND** 读取失败或真实当前错误 SHALL 按其原错误入口保持可见，SHALL NOT 因隐藏分区而丢失

#### Scenario: 历史决定的推进阅读
- **WHEN** 用户打开包含执行过程、阻塞或 Human 决策的记录
- **THEN** 记录 SHALL 消费 change-event-history 的统一强类型历史投影，以一条连续的中央垂直主轴连接主线节点；系统推进卡片 SHALL 位于左侧，Human 操作卡片 SHALL 位于右侧，来源未知的事实 SHALL 使用中性节点，节点与卡片 SHALL 保持间距
- **AND** 主轴 SHALL 表达已接纳记录的推进顺序而非任意两点之间的因果；只有明确记录的执行、响应或替代关系 SHALL 被标为关联；节点间距 SHALL 不按真实等待时长无限拉伸
- **AND** 同次 Action 的内部推进 SHALL 遵循 change-event-history 的身份聚合与预设时间类型政策，SHALL NOT 按单次实际耗时选择展示形态；跨 Human 或其他关键主线事件 SHALL 保留必要边界或分段；不同执行身份 SHALL 不按类型混合，历史失败 SHALL 不冒称当前阻塞，决策后的执行终态 SHALL 不冒称阻塞发生时的状态
- **AND** 有可信事实与时间时 SHALL 保留 Change 创建和进入 Running 的独立小型起点；来源、时间与事件缺失 SHALL 不补造，进入 Running SHALL 不冒称 Agent 已开始工作；历史缺口 SHALL 在主线上明确标出
- **AND** 卡片 SHALL 默认展示可读行动名称、实际结果、来源、结束时间及关键正文；长程类型 SHALL 额外显示实际耗时，瞬时类型 SHALL 不显示摘要耗时，两类 SHALL 不使用起止区间替代结束时间；缺少结束或耗时依据 SHALL 明确标示未知或未记录结束；blocker 原因、Human 决策与不利事实 SHALL 不全部藏在展开入口后，内部步骤键、事件编号和回执诊断 SHALL 位于明细；定义确认和验收意见 SHALL 保留原正文及适用性
- **AND** 每个节点 SHALL 在自身内部展开所属过程与正文，不使用条目外共用执行明细弹窗，不把每个步骤再次渲染为独立嵌套卡片；原始事件入口 SHALL 保留同一历史版本的有界读取
- **AND** 窄窗口 SHALL 将主轴移至左侧并按同一顺序叠放卡片，保留来源文字和关联；不同来源缺少共同时间依据时 SHALL 保持可证明的顺序，不宣称跨来源精确先后

## ADDED Requirements

### Requirement: 记录卡片保留完整轮廓与稳定阅读状态

记录主线的独立卡片 SHALL 复用共享 card 表面、圆角、语义字号与间距 token，四周 SHALL 保留连续的普通 1px 轮廓，SHALL NOT 用单侧阴影作为唯一边界；light SHALL 使用共享浅投影，dark SHALL 沿用主题的无装饰阴影规则。标准卡片四边内边距 SHALL 使用 16px 间距档，窄布局 SHALL 使用 12px 间距档；更改 UI 字号时 SHALL 随既有 token 规则适配，SHALL NOT 将 padding 或 border 清零制造扁平感。该约束仅属于历史独立内容单元，不改变工作区外壳或全局卡片等级。

主线节点 SHALL 与对应卡片的垂直中心对齐，卡片展开、收起或高度变化后 SHALL 保持对齐。主轴 SHALL 在第一个已显示节点前向上延伸，并在最后一个已显示节点处终止，SHALL NOT 在末尾节点后继续延伸；单节点与窄布局 SHALL 遵守同一首尾规则，分页读取控件 SHALL 不计为主线节点。

卡片内部 SHALL 按行动与结果、来源与时间、关键正文、过程展开的顺序组织，步骤及正文材料 SHALL 保持平面。纯里程碑 MAY 使用无卡片的小型节点，但 SHALL 保持主线连接、可读名称与真实时间。历史数据刷新、页签往返、语言或主题切换 SHALL 保留同一身份下的展开、键盘焦点及阅读锚点；Delete 导致历史版本失效时 SHALL 遵循统一重读语义。

#### Scenario: 明暗主题下辨认四周边界

- **WHEN** 用户在明暗主题、默认或自定义颜色中阅读历史节点
- **THEN** 独立卡片四边 SHALL 可辨认，内容与四边 SHALL 保持标准或窄布局的非零内边距，左上角 SHALL 不依赖阴影才可识别
- **AND** light 与 dark SHALL 分别消费既有主题表面，SHALL NOT 增加新的阴影等级或局部主题

#### Scenario: 展开步骤与重要正文

- **WHEN** 用户展开一个聚合行动或阅读 blocker、Human 决策
- **THEN** 过程 SHALL 使用紧凑步骤行与共享领域正文，内部 SHALL 不再逐项嵌套阴影卡片
- **AND** 标题 SHALL 使用可读行动名称和真实结果；有意义的决定与原因 SHALL 默认可读，事件编号、原始键与诊断信息 SHALL 留在明细
- **AND** 展开入口 SHALL 复用现有尾随线条箭头、键盘交互及焦点规则
- **AND** 展开或收起后节点 SHALL 仍与对应卡片垂直居中，首节点前保留主轴，最后一个已显示节点后 SHALL 无延伸线；单节点时 SHALL 同样成立

#### Scenario: 刷新和失败后继续阅读

- **WHEN** 新事件到达、用户加载更多、切换页签或主题、正文读取失败后重试
- **THEN** 同一投影身份下的展开、焦点及阅读锚点 SHALL 保留，失败 SHALL 显示原读取错误并允许只读重试
- **AND** 历史版本失效 SHALL 清除旧数据后重读，SHALL NOT 将旧正文挂到新节点或触发业务恢复

#### Scenario: 窄窗口及键盘阅读

- **WHEN** 内容容器缩窄或用户仅使用键盘阅读记录
- **THEN** 卡片 SHALL 顺序叠放且保留来源、连接线、内边距及可达的展开入口，SHALL 不横向溢出、裁切关键正文或依赖 hover 才能发现操作
- **AND** 左侧节点 SHALL 与对应卡片垂直居中，主轴 SHALL 在首节点前延伸并在最后一个已显示节点处截止
- **AND** 减少动态效果偏好 SHALL 被保留，隐藏内容 SHALL 不获得键盘焦点
