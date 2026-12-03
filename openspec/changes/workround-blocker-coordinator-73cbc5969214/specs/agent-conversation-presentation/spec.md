## MODIFIED Requirements

### Requirement: 交互在弹窗与 Blocker 之间保留持久身份

普通 Session 的 modal 和 blocker SHALL 是同一 interactionId 的呈现。普通异步问题 SHALL 用多个上下叠加的 modal，关闭、跳过和 Escape 只收起且可重新打开，modal SHALL 不提供仅处理；原 Turn 结束或被中断后，持久异步 Modal SHALL 保留可答且不转 blocker，Agent 直接提交 deferred 请求 SHALL 立即为 blocker。blocker SHALL 逐条折叠展开且保留来源；旧 blocker SHALL 不因新 Turn 变 modal。通用 Schema 与专用业务 handler SHALL 共享交互内容、输入和处理契约，并按普通交互与专用业务各自语义复用既有视觉规则；各容器的位置、尺寸与焦点 SHALL 归原 owner，不共享整个 Composer shell。原生权限仍按执行过期。

modal 保留原即时动作、全展开且无仅处理；原生 Permission 保留 optionId 和原 live callback，不增加延迟授权或仅处理。

#### Scenario: 连续问题叠加并转 blocker

- **WHEN** Agent 在一轮中顺序提出多个问题后结束 Turn
- **THEN** modal SHALL 全展开并使用各自稳定身份，原 Turn 仍有效时 SHALL 逐条展示；结束或中断后持久异步 Modal SHALL 保留可答，重读 SHALL 恢复同一请求

#### Scenario: 新 Turn 不改变旧 blocker

- **WHEN** 来源 Session 开始新 Turn 或 Human 展开其中一个 blocker
- **THEN** 旧记录 SHALL 保持 blocker；仅目标条目的折叠状态改变，不清空其他问题或改变其结果

#### Scenario: 普通请求转 blocker 不升级为业务确认
- **WHEN** Questions、Form 或 URL 以普通 Modal 或已声明的工作流 blocker 呈现
- **THEN** 系统 SHALL 保留问题、字段、真实 URL、答案、必要动作和实际错误，以中性交互呈现，不增加通用治理说明或品牌能力卡
- **AND** Definition Revision 与原生权限 SHALL 继续沿各自已有 handler 和确认边界处理，普通答案不得代替它们

#### Scenario: 当前 WorkRound 专用 blocker

- **WHEN** Human 查看当前 WorkRound 的 Change 详情卡或原 worker 会话
- **THEN** Change 详情卡的运行页 SHALL 由轮次身份展示待决事项和决议入口，原 worker 会话 SHALL 依可验证报告位置提供 pill
- **AND** 当前轮次 SHALL 只提供处理与忽略，已提交决定 SHALL 继续保存在轮次，回复 SHALL 不产生独立 Session 继续请求

### Requirement: 同一交互的多处展示隔离并保留本地输入

同一交互在多个表面同时挂载及定时刷新时 SHALL 保持原生输入分组独立；Questions 在多个请求/同时挂载表面中的选择 SHALL 保持独立，不因相同 question id 互相取消选择；不新增领域身份。同一有效 Modal 在多个表面呈现时，同一 requestId 的已填答案/草稿 SHALL 在最近 UI owner 保留，不新增持久状态或跨 Session 缓存。普通刷新 SHALL NOT 重播入场动画。

#### Scenario: 双表面轮询不争抢输入

- **WHEN** 同一 interaction 同时在可见与隐藏表面挂载，或多条 Questions 都使用 question id q1，并发生普通投影刷新/轮询
- **THEN** 原生 radio 分组 SHALL 按 DOM 实例/问题隔离，各自输入与展开保持稳定，不互相取消选择、不重复挂载或抢焦点
- **AND** Runtime 每次进入仅高亮两次，普通数据刷新不重播，reduced-motion 时不闪烁

#### Scenario: modal 转 blocker 保留编辑现场

- **WHEN** Human 已填写问题或表单且同一有效请求在多个表面呈现
- **THEN** 本地答案/草稿 SHALL 保留，后续处理提交同一已校验内容；不同 Session 不泄漏草稿
- **AND** 多个 modal 初次出现 SHALL 不夺取正在编辑的输入焦点，隐藏消费者不抢焦点或滚动

### Requirement: 交互处理与按来源接续保持各自结果

已声明的工作流交互沿既有接续准入提供操作；普通异步 Modal 发送 SHALL 自动走来源 Session 当前消息输入；原生等待仍只回应原请求；DefinitionRevision SHALL 使用专用确认采纳、拒绝和忽略。已保存结果与接续错误 SHALL 保留来源；接续失败只重试原接续。未知来源 SHALL 不推断接续对象。

DefinitionRevision 的专用确认 SHALL 只保存并应用精确提案。各呈现入口 SHALL 仅提供确认采纳、拒绝及忽略。Host SHALL 拒绝 DefinitionRevision 的显式接续请求，包括仅重试接续。WorkRound 是否继续 SHALL 由 Coordinator 依据已保存的业务事实决定。

无论在聊天流、Composer modal 或 blocker 处理，结果 SHALL 属于同一原交互并在可验证原锚点以用户响应气泡直接可读；忽略和取消 SHALL 不生成独立结果消息。

#### Scenario: 直接处理与业务决定保持精确

- **WHEN** Human 对不同 kind 的 blocker 提交肯定、拒绝或忽略
- **THEN** 直接处理按钮 SHALL 提交该 kind 的同一已校验结果和明确接续布尔值；DefinitionRevision 使用专用处理且不提交接续，原生许可不得走此路径
- **AND** 处理成功后仅接续失败 SHALL 保留原说明和答案，仅重试接续；未知来源 SHALL 不可猜测接续

#### Scenario: 操作结果与恢复可读

- **WHEN** 仅处理成功或处理成功而接续失败
- **THEN** 界面 SHALL 在原交互详情保留答案/业务动作结果；排队和派发 SHALL 使用统一消息队列的事实，失败 SHALL 提供真实错误与仅重试接续入口；切换页面 SHALL 不回答或重置请求

#### Scenario: 接续状态只表达已观察事实

- **WHEN** 处理已记录且接续返回 commandId、可空 turnId 或错误
- **THEN** 界面 SHALL NOT 显示“接续已受理”“接续已接收”或独立的接续成功状态行；排队和派发 SHALL 仅由统一队列表达，不声称 Agent 已使用答案
- **AND** 消费未知 SHALL 保持未知，接续失败只重试接续，来源导航不提交动作

### Requirement: 当前与历史 Blocker 按事项独立展开和阅读

Questions、Form、URL 与 DefinitionRevision 在 Detail 和来源 Session SHALL 按各自持久身份和类型呈现，并保留专用处理边界。

WorkRound blocker 依「WorkRound blocker 摘要直达具体事项」读取与处理。

逐条 blocker SHALL 复用统一尾随线条箭头，不使用浏览器默认前置三角。普通 Session blocker 的历史入口 MAY 折叠说明和已保存答复；需要读回时 SHALL 能展开。已决 WorkRound blocker SHALL 在运行页折叠，持久决定仍归该轮次。未处理、接续失败或读取失败的 blocker SHALL NOT 默认折叠；必要状态、错误、处理和接续重试操作 SHALL 在外层可用。轮询不得重置该 interactionId 的本地展开/输入状态；状态从可折叠变为错误时 MAY 自动展开，但 SHALL NOT 丢失已填写输入。

#### Scenario: 查看多个当前阻塞与历史决策

- **WHEN** a Change has multiple durable interactions from one or more source Sessions and Human later processes one
- **THEN** Detail and source Session history SHALL read the same identified ordered items before resolution, independently of Turn survival
- **AND** the historical decision SHALL show the processed original item next to its result; other items SHALL remain unchanged
- **AND** 运行页的持久 Questions、Form、URL blocker 与 DefinitionRevision SHALL 在决议后原位折叠，并在重新进入后从持久记录回读原请求和结果。同一普通交互列表 SHALL 共用外框和分隔线，按来源 Turn 开始时间倒序，时间相同且来源相同时使用持久顺序。接续失败时 SHALL 保持错误和仅重试接续入口可见；同时显示来源 Session 标题或已知标识，恢复后 SHALL 保留折叠历史。普通 Modal 和原生权限不进入阻塞历史。

#### Scenario: 查看既有文本记录

- **WHEN** 运行区或来源会话接触已退役的 Session HumanBlocker 文本记录
- **THEN** 该记录 SHALL 不产生当前事项、历史卡片或恢复动作

#### Scenario: 进入运行页签查看当前阻塞

- **WHEN** Human 进入含当前待处理项的运行页签
- **THEN** 运行页 SHALL 使用一个“等待 Human 决策”外框统一容纳 WorkRound 事项、方案修订和普通交互；各事项仍由原读模型和处理入口负责。旧 Session HumanBlocker SHALL 不展示
- **AND** 运行页的 WorkRound 与普通交互 blocker 标题 SHALL 在可用宽度不足时单行显示省略号，悬停 SHALL 可读完整标题；有来源时间和状态时 SHALL 保持可见，标题 SHALL 不撑宽阻塞区
- **AND** 待处理区 SHALL 仅在存在当前未处理 blocker 时，在每次进入该页签时以背景高亮闪烁两次；没有未处理项时 SHALL NOT 播放进入高亮；偏好减少动态效果时 SHALL 停止闪烁，普通数据更新 SHALL NOT 重播；重新进入时 SHALL 使用本次读取的 WorkRound 状态，未完成读取前不得使用前一次进入的结果显示或高亮 WorkRound 区域
- **AND** 决策输入 SHALL 保留简短的无障碍名称与逐条交互 CAS 及专用业务确认边界，SHALL NOT 显示“处理结果或你的决策”及“确认待处理项已解决后，才可再次运行。这不会接纳证明、修改冻结要求或接受 Change。”说明文案

#### Scenario: 已决策 blocker 再次进入默认折叠

- **WHEN** Human 重新进入来源 Session 或 Runtime
- **THEN** 旧 Session HumanBlocker SHALL 不生成历史卡片；已决 WorkRound 事项 SHALL 默认折叠，展开后保留原事项与决定；Session SHALL 仅在原报告锚点展示 pill

#### Scenario: 失败或未处理项不被折叠隐藏

- **WHEN** blocker 尚未处理、接续失败或读取失败
- **THEN** 该卡 SHALL NOT 默认折叠；错误、重试入口和必要处理控件 SHALL 保持可见
- **AND** 接续或读取失败 SHALL NOT 被显示为普通完成状态

### Requirement: Definition 修订按明确变更展示字段与阶段影响

DefinitionRevision 的共享内容 SHALL 展示这次明确提议修改的字段、修改前后的值及 Host／Core 确定的实际影响；未提供的字段 SHALL 标明保持不变，不渲染为空内容或要求 Human 补齐。仅标题变化 SHALL 明示 Change 状态保持不变；Description 或 OpenSpec 变化 SHALL 展示 Core 确定的阶段影响：Draft 采纳后保持 Draft，Running 保持 Running，Ready 的实际定义变化使旧 Ready 失效为 Running。Draft 的当前值 SHALL 表达为已保存内容，不伪装成已冻结内容。文档提供时 SHALL 复用既有完整文档阅读方式。Detail、来源 Session 的 modal／blocker 与历史结果 SHALL 使用同一精确提案和结果，不由各组件另算状态影响。

DefinitionRevision 文档 SHALL 沿用既有 Definition Markdown/Spec 阅读语义，保持完整结构与可读性，不退化为原始文本输出或接回旧审批入口。

Human 在 Draft、Running、Ready 审阅可采纳的 DefinitionRevision 时，专用确认内容 SHALL 在同一阅读面展示明确提供字段的修改前后值、未提供字段的保留含义和实际影响。Description 提供时 SHALL 展示原描述与拟采纳描述；documents 提供时 SHALL 展示完整 Proposal、Design、Specs、Tasks。描述没有变化时 SHALL 清楚表达未变化。已有手工保存且不同的待处理描述 SHALL 另行标明为待处理编辑，不混同为当前已生效内容或本次拟采纳内容。关键影响 SHALL 引自同一提案的 Proposal 与 Spec 差量，完整原文 SHALL 可直接展开阅读，摘要 SHALL NOT 成为第二份行为权威。可采纳内容及其比较基础 SHALL 来自同一精确版本的权威读取；SHALL NOT 用前端草稿、聊天摘要或后来的当前值冒充提案基础。

上述内容 SHALL 由聊天专用交互、来源 Session 的 blocker 和 Change 当前处理入口共享。

历史及过期提案 SHALL 保留真实内容和结果，不伪装成当前可确认提案；不能读取精确比较基础时 SHALL 明确标注，不猜造修改前内容。

#### Scenario: 审阅仅标题变化的提案

- **WHEN** Human 在 Detail 或来源 Session 查看仅标题变化的修订
- **THEN** 共享内容 SHALL 展示旧标题、新标题，并说明 Description、OpenSpec 和 Change 状态保持不变
- **AND** SHALL 沿用确认采纳、拒绝和忽略，不显示文档缺失、空方案或要求补齐正文

#### Scenario: 在同一界面审阅组合修改

- **WHEN** Human 查看包含 Description 或 OpenSpec 变化且可能同时修改标题的提案
- **THEN** 共享内容 SHALL 展示所有明确修改、未修改字段的保留说明和实际状态影响，文档 SHALL 可完整阅读
- **AND** 一次专用确认 SHALL 绑定这份精确提案；展示文本、普通聊天或字段选择 SHALL 不成为确认

#### Scenario: 标题修订处理后的结果与历史

- **WHEN** 标题修订处理成功、被拒绝或处理响应失败后 Human 刷新、切换会话或重新打开应用
- **THEN** Detail 与来源 Session SHALL 从同一持久事实展示实际标题和原交互结果；只有成功确认 SHALL 展示已修改
- **AND** 旧接续失败 MAY 作为历史诊断呈现，SHALL NOT 提供重试接续

#### Scenario: Draft 审阅与运行阶段共享修订内容

- **WHEN** Human 在 Draft 的方案入口、来源 Session 交互或 Change 当前处理入口打开同一修订
- **THEN** 各入口 SHALL 与 Running／Ready 共用明确修改、修改前后值、省略含义、完整可选文档及实际影响的阅读内容，并绑定同一精确 proposal
- **AND** 一次专用确认 SHALL 采纳这份提案；缺少文档的合法部分修订 SHALL 不显示空方案错误或要求补文档

#### Scenario: Draft 采纳与继续讨论不启动实施

- **WHEN** Human 确认 Draft 修订
- **THEN** 界面 SHALL 显示原修订的实际处理结果；采纳 SHALL NOT 向来源讨论入队，也 SHALL NOT 创建 Attempt；后续实施仍须独立 Approve & Run

#### Scenario: 审阅包含新描述的完整修订

- **WHEN** Agent 提交包含新 Description 的有效完整修订，Human 在聊天交互、blocker 或 Change 当前处理入口审阅
- **THEN** 各入口 SHALL 展示同一精确提案的当前描述、拟采纳描述、关键影响及完整四类文档
- **AND** Human SHALL 能在该入口直接进行既有专用确认，无需先去详情编辑并保存描述

#### Scenario: 审阅已有待处理编辑的不同提案

- **WHEN** 当前仍有 Human 保存的待处理描述，且它与 Agent 提案的 Description 不同
- **THEN** 界面 SHALL 清楚区分当前已生效描述、待处理编辑及本次拟采纳描述
- **AND** 确认操作 SHALL 指向本次展示的完整提案，SHALL NOT 从任一描述块单独采纳或拼接另一份内容

#### Scenario: 过期提案不得显示为当前可采纳修改

- **WHEN** 提案被替代、基础发生变化或只能读取历史提案
- **THEN** 界面 SHALL 保留已知提案与真实处理结果并标明当前不可采纳，SHALL NOT 以最新描述冒充原比较基础
- **AND** 操作边界 SHALL 拒绝迟到确认；比较基础不可读取时 SHALL 明确表达不可用

#### Scenario: 描述未变化时仍能审阅完整方案

- **WHEN** 有效完整修订的 Description 与其准备基础中的已生效描述相同
- **THEN** 专用审阅面 SHALL 明确显示描述未变化，并保留该提案的关键影响与完整 Proposal、Design、Specs、Tasks
- **AND** 专用确认 SHALL 仍绑定同一完整提案，不把描述未变化解释为方案已确认

### Requirement: 聊天交互按实际业务来源选择阅读容器

聊天中的 Definition Revision 等专用业务交互 SHALL 使用相应独立业务视图。普通 Questions、Form 和 URL 的有效待答 Modal SHALL 由 Composer 承载，已接纳历史 SHALL 以中性的交互内容呈现在对话阅读区；SHALL NOT 仅因 deferred、原 Turn 结束或 source=sdable 获得品牌能力卡。真实来源位置可证明时 SHALL 在该位置呈现；来源 Turn 暂不可读或没有位置时 SHALL 在同 Session 阅读区提供独立可读入口，不强制 Turn 生存、不猜测锚点。Runtime SHALL 保留原阻塞外框及其可用宽度，不将 Composer 面板或其负 margin/max-width 延伸布局搬入详情。

#### Scenario: blocker 保留阅读区与详情位置

- **WHEN** 来源 Session 或 Change 运行页投影同一 WorkRound blocker
- **THEN** 两处 SHALL 依「WorkRound blocker 摘要直达具体事项」使用同一事项身份，完整卡片和决议入口 SHALL 仅在 Change 详情卡内

#### Scenario: 工具来源不决定业务外壳
- **WHEN** 通用问答、普通读取、委派或预览操作由 SDable MCP 提供
- **THEN** 普通活动和交互 SHALL 使用对应通用表面；调用来源 SHALL 在详情可查，不单独增加品牌图标、治理标题或说明段落
- **AND** 实际需要专用确认的业务 SHALL 继续在其专用入口呈现精确对象、关键影响及可操作结果，不因工具外观精简而退化为普通问答

### Requirement: 能力卡使用稳定标题与独立的事实状态

仍以能力卡承载的内容 SHALL 将稳定标题与必要状态放在共同标题区的固定位置；状态变化 SHALL NOT 改写卡片身份、移动品牌标记或改变外壳。定义执行、材料和创建结果的中文标题 SHALL 分别为“定义 Change”“Definition”“创建 Change”，英文 SHALL 使用对应本地化标题。创建结果 SHALL 在独立状态位置表达“已创建”；实际 Change 名称 SHALL 作为内容标题保留。Ready 结果 SHALL 使用共同的稳定执行结果标题；Definition 在聊天中的版本锚点、方案弹窗及其内嵌进度 SHALL 使用所属方案和实际操作的标题与独立状态，遵循「聊天方案锚点以可验证来源定位最新方案」及「Definition 审阅与保存各自展示真实状态」、「确认后的方案保存进度按实际父子步骤呈现」Requirement；本 Requirement SHALL NOT 要求为这些内容增加能力卡外壳。

状态 SHALL 仅投影既有 ActionExecution、持久工具结果、Definition 材料流及精确匹配的 ChangeRuntime 事实，不新增产品状态、Agent 参数或生命周期。无必要或无可靠来源的状态 SHALL 省略，SHALL NOT 补造“正常”“可用”“已确认”或“已完成”。失败、等待确认及需要补充输入 SHALL 使用文字与局部状态反馈表达，SHALL NOT 更换整张卡的视觉规则。

#### Scenario: 执行进展与创建成功使用同一标题结构

- **WHEN** 定义执行从进行中变为完成或失败，或完成的创建工具结果首次出现
- **THEN** 仍采用卡片的对应视图 SHALL 保持稳定标题，在相同状态位置展示实际状态；创建结果 SHALL 展示“创建 Change”和“已创建”以及实际 Change 名称
- **AND** 流式材料完整、工具完成或样式变化 SHALL NOT 自行表示 Human 已确认、Ready 或 Accept

#### Scenario: 无依据状态不占位且异常就地可见

- **WHEN** 历史材料没有必要的可靠状态，或当前执行失败、等待 Human 操作、Capture 读取失败
- **THEN** 无依据的状态 SHALL 省略；已知失败说明或待操作提示 SHALL 在原视图内直接可见，并保留原有诊断或处理入口
- **AND** 状态 SHALL 不仅依赖颜色传达，失败 SHALL NOT 伪装为普通成功回执；执行的内部 blocker 代码与步骤键 SHALL 映射为可读文案，结构化阻塞的原说明和待 Human 操作 SHALL 保持可见

#### Scenario: Blocker 状态变化不改写事项标题

- **WHEN** WorkRound blocker 的决议保存
- **THEN** 持久事项标题 SHALL 保持原值，决议保存后该事项 SHALL 在运行页折叠为历史行

## ADDED Requirements

### Requirement: WorkRound blocker 摘要直达具体事项

Change 看板与 Discussion Rail SHALL 从当前开放 WorkRound 的同一持久待决记录投影待决数量和首条事项。摘要 SHALL 打开 Change 详情卡的运行页并定位该待决项。在途 WorkRound 活动与待决事项 SHALL 同时可见；已决、其他轮次及历史事项 SHALL NOT 进入摘要。

完整 blocker 卡片及其处理操作 SHALL 只在 Change 详情卡的运行页原阻塞区展示。当前待决卡片 SHALL 展示事项标题、待答状态、说明首段及具体人工动作，人工动作与答复输入相邻，后续说明可展开。答复和忽略 SHALL 继续通过 Coordinator 逐条保存。

#### Scenario: 从 Change 摘要直接查看待处理事项

- **WHEN** 当前 WorkRound 有一项或多项未决定的 blocker
- **THEN** 看板和 Rail SHALL 使用统一短文案表示待决状态，多项时显示数量。首项标题仅在悬停和辅助技术读取摘要时提供；点击 SHALL 打开 Change 运行页并定位首项
- **AND** Change 卡片状态 SHALL 保留待处理的文字与注意样式，同时保留在途工作指示

#### Scenario: 部分答复后摘要更新并保留原事项

- **WHEN** Human 答复或忽略当前轮次的一项
- **THEN** 摘要 SHALL 仅展示剩余待决项；运行页 SHALL 将已决事项原位折叠，展开后可读原事项和决定
- **AND** 实际推进或等待 SHALL 由 WorkRound 状态表达

#### Scenario: 在运行页处理当前 WorkRound blocker

- **WHEN** Human 打开 Change 详情卡的运行页，当前开放轮次存在待决事项
- **THEN** 既有阻塞区 SHALL 展示该轮次的待决事项和操作，保留进入运行页的高亮及减少动态效果设置
- **AND** 事项标题 SHALL 比说明正文略大；具体人工动作 SHALL 用图标和细线与说明区分，SHALL NOT 使用可见分区标签；分区 SHALL 保留无障碍名称
- **AND** 最后一个决定保存后 SHALL 清除该事项带来的 Change 注意状态，并保留阻塞区中的折叠历史

#### Scenario: 在运行页回读最近停止轮次的未处理事项

- **WHEN** Human 打开存在已关闭轮次未处理事项的 Change 运行页
- **THEN** 原阻塞区 SHALL 保留该事项的原说明、人工动作和决策入口，状态 SHALL 继续表达待答复
- **AND** 随后打开新轮次或重新打开 Change，未决事项 SHALL 保持可处理。提交决定后 SHALL 原位折叠并保留为 Change 历史行

#### Scenario: 跨轮次按时间回读阻塞历史

- **WHEN** Human 打开有多个 WorkRound blocker 的 Change 运行页
- **THEN** 该 Change 的全部 WorkRound 事项 SHALL 共享外框并以细线分隔；按来源 Turn 的已记录开始时间逆序排列，同一时间使用持久插入顺序逆序；缺少时间时显示时间未记录并排列在有时间事项之后
- **AND** 最新的未决事项 SHALL 默认展开，较早仍可操作的未决事项 SHALL 保持可见；每个已决事项 SHALL 默认折叠为左侧实际事项标题与时间、右侧实际状态的一行，展开后可读原内容和已保存答复；待答事项的标题、时间和右侧状态 SHALL 位于同一标题行
- **AND** 历史标题 SHALL 保持同一字号层级；展开后 SHALL 沿用说明与人工动作的区分，以靠右的答复气泡呈现实际已保存的答复；SHALL NOT 显示“原请求”或其他可见分区标签，忽略 SHALL NOT 显示答复气泡
- **AND** 决策失败 SHALL 保留输入及错误；成功或外部决策 SHALL 就地折叠，普通刷新 SHALL 保留手动展开状态

#### Scenario: 来源 Session 只在报告位置展示阻塞 pill

- **WHEN** 当前聊天可精确定位成功报告的原 assistant 消息及工具片段
- **THEN** 聊天流 SHALL 在该片段处内嵌一枚紧凑 pill，入口打开 Change 详情卡的运行页
- **AND** 缺少可验证位置或成功回执时 SHALL 省略 pill，聊天流顶部、底部及无关消息 SHALL NOT 插入 blocker 卡或替代占位
