# user-interface/reading-controls Specification

## Purpose

规定宿主阅读区域的滚动、披露及输入焦点交互，使内容在不同输入方式下可达，并保持所属控件的展开和编辑状态。

## Requirements

### Requirement: 宿主滚动区域隐藏滚动条并保持内容可达

宿主 SHALL 在明暗主题的对话、输入区、侧栏、设置页、菜单、正文和独立弹窗隐藏横纵滚动条，在静止、悬停和滚动时一致。溢出内容仍可通过滚轮、触控板及适用键盘操作完整到达。隐藏规则 SHALL 保留聊天自动跟随、人工阅读位置和底部渐隐，以及输入编辑、焦点与关闭行为。预览中的被测页面与系统原生弹窗保持各自的滚动条。

#### Scenario: Human 阅读长对话

- **WHEN** 聊天内容超过视口，Human 滚动阅读历史消息，随后 Agent 继续产生内容
- **THEN** 聊天横向与纵向滚动条 SHALL 在静止、悬停和滚动期间保持隐藏
- **AND** Human SHALL 能通过滚轮、触控板及适用键盘操作阅读完整历史与末条内容
- **AND** 原有自动跟随与人工阅读位置规则 SHALL 保持，末条内容 SHALL 能离开底部渐隐区而完整阅读

#### Scenario: Human 使用其他宿主滚动区域

- **WHEN** Human 阅读溢出的侧栏、设置、页面内容、菜单、输入区或长行内容，并切换明暗主题或调整窗口尺寸
- **THEN** 各区域的横向与纵向滚动条 SHALL 使用同一隐藏规则
- **AND** 对应区域 SHALL 仍能沿原有方向滚动到内容末端，文字和操作入口 SHALL 保持可达
- **AND** 输入编辑与键盘焦点 SHALL 保留原有语义

#### Scenario: Human 在弹窗中阅读长内容与错误

- **WHEN** Human 打开具有长文档或长错误详情的宿主弹窗，并使用其既有恢复入口
- **THEN** 独立挂载的弹窗及内部滚动区域 SHALL 隐藏滚动条
- **AND** 正常、错误和恢复后的内容 SHALL 可滚动阅读，关闭或恢复操作 SHALL 保持可达
- **AND** 弹窗焦点、关闭条件和关闭后恢复规则 SHALL 保持原有语义

#### Scenario: Human 查看被测页面与系统原生弹窗

- **WHEN** Human 在 Preview 中查看具有自身滚动条的被测页面，或打开系统原生文件选择弹窗
- **THEN** 宿主的隐藏规则 SHALL NOT 改写这些内容的滚动条展示
- **AND** 同时可见的宿主 Preview 工具区域 SHALL 继续使用宿主统一隐藏规则

### Requirement: 折叠入口统一使用尾随线条箭头

宿主界面的原生 details/summary 及显示折叠箭头的既有按钮入口 SHALL 使用同一线条箭头规则，箭头 SHALL 位于标题内容之后，SHALL NOT 继续显示前置实心三角、浏览器默认 disclosure marker 或字符模拟箭头。Specs 外层目录和文件标题以及 Changes Rail 的整行分组标题 SHALL 保留各自的无箭头导航。已有展开状态 SHALL 仍由原生 details 或既有调用方拥有；共享展示 SHALL NOT 增加独立状态或改变展开、折叠和恢复语义。

常驻折叠入口的尾随箭头 SHALL 持续可见。聊天副作用活动及其工具详情等按需入口 SHALL 在 hover 或键盘聚焦标题时显示尾随箭头，离开后 SHALL 隐藏；展开状态本身 SHALL NOT 令按需箭头常驻。箭头隐藏 SHALL NOT 改变标题布局、可点击范围或内容宽度。无 hover 的输入环境 SHALL 保持箭头可见；键盘焦点、可访问名称及减少动态效果偏好 SHALL 保留。

#### Scenario: 常驻入口保留尾随提示

- **WHEN** Human 阅读 Specs 正文的 Requirement 或 Scenario，或 Detail、Session 子树、能力卡、诊断及存储维护中原有箭头的折叠入口
- **THEN** 标题末尾 SHALL 显示单一线条箭头，原生三角和字符箭头 SHALL 不可见
- **AND** 点击或键盘激活 SHALL 沿用原来的展开动作与状态

#### Scenario: 按需入口只在交互时显示箭头

- **WHEN** Human 指向或以键盘聚焦聊天活动、工具详情或原始数据入口
- **THEN** 对应标题末尾 SHALL 显示线条箭头，布局 SHALL 保持稳定
- **AND** 指针和键盘焦点离开后，即使内容已展开，箭头 SHALL 隐藏
- **AND** 没有可展开详情的静态活动 SHALL 不生成箭头或空折叠入口

#### Scenario: 触屏和减少动态效果

- **WHEN** Human 在无 hover 输入环境或减少动态效果偏好下使用折叠入口
- **THEN** 原有箭头入口在无 hover 输入时 SHALL 持续显示可发现的尾随箭头
- **AND** 减少动态效果时箭头 SHALL 直接更新展开方向，SHALL 不执行过渡动画

#### Scenario: 更新和恢复沿用既有展开状态

- **WHEN** 内容继续流式更新、活动分组合并或拆分，或 Human 重新打开历史和失败诊断
- **THEN** 展开选择、原始材料、错误诊断及顺序 SHALL 按既有规则保留
- **AND** 展示统一 SHALL 不新增数据写入、重试、确认或 Accept

### Requirement: Host input focus remains flat

宿主的文本输入、textarea、select、可编辑文本及其外层（含 Change 列表搜索框）聚焦时 SHALL 保持通常的边框，不加高亮边、outline 或发光投影。光标、选择、编辑、独立校验错误及键盘导航保持可用；键盘输入焦点可使用克制的中性表面。非输入按钮、链接仍显示键盘焦点。Preview 内页使用自己的样式。

#### Scenario: Human focuses an app input
- **WHEN** Human focuses an input in Chat, Project, Change, Settings or a dialog using pointer or keyboard
- **THEN** input and wrapper SHALL have no focus-only highlighted border, outline or ring shadow
- **AND** editing, caret, selection and errors SHALL retain their existing behavior

#### Scenario: Human navigates other controls by keyboard
- **WHEN** Human tabs from an input to a button or other non-input action
- **THEN** the action SHALL retain its existing visible keyboard-focus feedback

#### Scenario: Human explicitly opens the proposal revision input

- **WHEN** Human selects the custom revision action in the proposal confirmation surface
- **THEN** focus SHALL move to the revision input when it is opened
- **AND** restoring an existing draft or refreshing the surface SHALL NOT steal keyboard focus

### Requirement: 宿主表面从展示角色与外观偏好取得样式

宿主 SHALL 共用颜色、字号、间距、描边、焦点、圆角、投影和动效角色。主题、UI 字号和独立代码字号来自 Appearance。普通行、附属材料、主要工作表面与临时浮层按承载内容取得层级；严重程度、hover 与按下通过文字、图标或语义状态表达。Preview 被测页面维持自身样式。

#### Scenario: 同一个角色跨页面与主题复用
- **WHEN** Human 调整字号、明暗主题或缩窄窗口，浏览导航、设置、聊天、卡片、表单与弹窗
- **THEN** 主工作面保留直角，工作区紧凑操作、新建会话、变更卡、输入容器、弹窗依次使用 3、4、6、8、10px 圆角角色。图标操作区至少 24×24px，紧凑、普通、一级文字控件按 28、32、36px 基线呈现。原生批准卡片及选项只在面板内使用较大的专属圆角角色，焦点和选项仍可达
- **AND** 全局间距为 2、4、8、12、16、20、24、32px，普通描边 1px，非文本操作的键盘焦点为外偏移 2px 的 2px 轮廓。共享文字角色覆盖 title、heading、heading-compact、label、caption、body 和 code，卡名与阶段随 UI 字号，辅助时间比 UI 小 2px 且至少 10px，提问比 UI 大 2px，看板页名大 6px，文稿内部保持自身标题层次，正文继承 body，Settings 各页沿用同组角色，聊天正文字体仅影响正文，编辑和输入继承 App 外观

#### Scenario: 表面层级随容器而定
- **WHEN** 普通列表、独立卡片、附属材料、菜单或浮层共存，或 Human 使用减少动态效果
- **THEN** 普通行和平铺材料保持平面，独立单元和浮层各用所属角色，普通页最多嵌套主表面与独立单元两层；固定区用边缘标出独立滚动范围，已靠投影独立的对象不重复描边。指向或键盘定位时可暂时抬升专项段与其中的变更卡，移出后恢复且不闪边。错误不增加投影，非必要动效可关闭，点击和 hover 不抬升普通按钮。深色模式用表面与轮廓保持可辨认，关闭浮层恢复底层现场

#### Scenario: 显示自有与外部品牌材料
- **WHEN** 宿主显示自有界面、已集成 Agent 标记、历史正文或错误原文
- **THEN** 当前自有品牌使用 Sdable，Agent 使用各自登记的矢量标记，历史或第三方原文保持原貌；读取失败按原错误与恢复入口显示，不在渲染时全局改写正文

### Requirement: 动作组按作用对象及决定结果排列

宿主 SHALL 在页面标题区、对象工具区、字段旁或表单决策区放置对应范围的动作。entry、advance、manage、assist、remove、destructive 各自取得主题配方；导航、选择、折叠与系统原生控件保留自己的交互。同行有明确主次时，视觉、阅读与键盘顺序均为次操作先、主操作后。显示顺序不授予权力。

#### Scenario: 只读、确认与普通操作各自占用原容器
- **WHEN** Human 打开只读或进度弹窗、确认危险动作、在区域中刷新或切换操作主题
- **THEN** 可关闭的只读容器仅在标题区提供一次有名称的关闭，不会停止进行中的工作。确认容器在同一组排列取消与明确结果按钮。刷新仅在区域标题右边提供一个带名称、提示与忙碌禁用的图标，错误在原区域可见
- **AND** 首次删除入口使用 remove，最终危险决定使用 destructive；主题和交互态保留身份、禁用和原回调。entry 默认 36px，advance、manage 和 destructive 为 32px，assist 和 remove 为 28px。图标 assist 保持透明、悬停时采用主题强调色；普通 remove 用危险色文字与透明表面，悬停出现轮廓、按下显示浅危险底，Detail 删除保留已约定的低干扰 hover。普通页头动作高 36px；工作区新建会话高 38px，卡内动作高 28px，顶层视图切换高 25px。图标按钮保留完整方形热区。新建会话和主要推进采用强调色浅透底与同色可辨边缘，按下、悬停、禁用可区分。选择态呼应主色，整面高饱和青色留给有效运行的托管入口

#### Scenario: 决策组维持原选项和焦点顺序
- **WHEN** 某动作忙碌、失败重试，窗口变窄，或聊天中列出 Agent 的多个真实授权选项
- **THEN** 同组仍存在的动作顺序稳定，确认和修改意见各在当前任务的末端。只有完整选项语义满足已有契约才按该契约呈现授权选项，其他选项保留原身份、范围与顺序；可访问顺序一致，不因视觉强调预选或提交

### Requirement: 局部编辑态属于原字段或被编辑对象

局部字段 SHALL 在标题或标签旁原地进入编辑，保留一组带可访问名称的放弃与提交。整对象编辑入口属于对象工具区，Service 查看态在顶行左侧提供整个对象的编辑、右侧提供唯一关闭，标题与内容在下一行。没有字段标题的消息操作区沿用原入口。

#### Scenario: 进入编辑、退出与重试
- **WHEN** Human 明确新建或编辑，随后移焦、更新、取消或重新进入
- **THEN** 主要文本控件在每次显式进入时只接收一次初始焦点，普通刷新或从属字段出现不抢焦点、不自动全选。单行编辑保留字段外部高度；原位置显示默认透明的红叉、绿勾及各自结果名称，忙碌禁用，失败保留原输入和恢复入口；已有文本不全选。仅展开从属字段、删除或停止确认不抢占主要文本焦点。完整创建与权限确认沿用原决策组

#### Scenario: 新增或重命名服务配置子项
- **WHEN** Human 新增 Port 或 Environment 项并连续输入名称，或编辑期间移除相邻项
- **THEN** 新子项名称取得焦点，本地编辑身份保持稳定且不进入持久配置；新增名称跳过已有项，重命名冲突不覆盖其他项

### Requirement: 宿主按读取对象消费同一外观投影

宿主的实时预览、页面、聊天与输入 SHALL 读取本机发布的同一份外观。内容、操作与代码按所读对象选择字体角色，本地偏好负责配置、导入、存储及失败恢复。

#### Scenario: 切换角色、主题或辅助偏好
- **WHEN** Human 改变主题、字体、字号或辅助偏好，或者在无偏好时首次打开应用
- **THEN** 正文、用户消息用内容字体，输入、编辑及活动操作标签用 UI 字体，聊天代码及工具代码输出用独立代码字体。UI 基线默认 12px、代码独立默认 12px、辅助文字至少 10px；聊天阅读字号随 UI 基线，根 rem 与固定布局不随之缩放。明确强调的标题与正文中的 strong 保留其层级
- **AND** 侧栏透明度只作用于侧栏，系统减少透明度时显示实底；对比度、光标、字体平滑与减少动态各作用于对应宿主区域。Preview 中的被测应用保留自身外观

#### Scenario: 在外观预览与真实聊天阅读
- **WHEN** Human 阅读外观设置中的主题示意和紧凑实时预览，在输入框聚焦，或将实际聊天滚动到底部
- **THEN** 主题选择用三个独立的 system、light、dark 示意区域，聚焦预览输入时延续普通边框和表面层级。聊天视口底部最后 32px 渐隐，滚动后末条可完全阅读，Composer 始终完整显示。预览与真实界面使用同一主题投影

### Requirement: 桌面提交号短显并保留完整身份
桌面 SHALL 在 Git 提交身份的阅读位置默认显示前 8 位。复制提交号 SHALL 提供完整值，确认操作 SHALL 使用原已绑定的完整依据。

#### Scenario: 阅读与复制提交号
- **WHEN** Human 查看 Change 最近读取、启动或恢复确认、专项固定基线、Accept 的 Git 观察与基线变更、代码证据及历史来源
- **THEN** 有确切提交的字段 SHALL 显示前 8 位，复制该提交号得到完整值；复制整份观察时其中的提交字段仍为完整值。

#### Scenario: 用已展示的提交确认操作
- **WHEN** Human 批准启动或读取工作区恢复确认材料
- **THEN** 批准回传所见的完整提交；恢复确认对原始字段核对完整 OID 格式，格式无效时显示材料不完整，重读有效材料后可按原确认流程继续。
