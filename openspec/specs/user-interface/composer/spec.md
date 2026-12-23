# user-interface/composer Specification

## Purpose

Composer 持有当前会话的未提交文本和附件，呈现适用的发送或停止入口，提交时清空原输入，仅在同次提交确认未被接纳且草稿仍适用时恢复。

## Requirements

### Requirement: 主 Composer 按当前输入切换运行中动作

系统 SHALL 根据当前 Session 是否存在运行中的 Turn，以及 Composer 是否有正文或附件，投影唯一的末端动作。仅有空白正文且没有附件 SHALL 视为空输入；发送准入条件 SHALL NOT 改变输入是否为空的判断。

#### Scenario: 运行中空输入与非空输入互斥

- **WHEN** 当前 Turn 正在运行且 Composer 为空输入
- **THEN** 末端 SHALL 只显示停止按钮，点击后 SHALL 使用既有的停止当前 Turn 操作
- **WHEN** Composer 有正文或附件
- **THEN** 末端 SHALL 只显示 Enter 发送按钮；运行中发送 SHALL 交给所属 Session 的提交入口，按其接纳与派发结果展示，Composer SHALL NOT 提供跟进方式选择；键盘发送与按钮 SHALL 走同一准入路径

#### Scenario: 无运行中 Turn 时显示发送操作

- **WHEN** 当前 Session 没有运行中的 Turn
- **THEN** 末端 SHALL 只显示发送按钮，不显示停止按钮
- **AND** 空输入时发送按钮 SHALL 禁用；有正文或附件时 SHALL 经既有准入入口发送

#### Scenario: 有输入但暂不可发送

- **WHEN** Composer 有正文或附件，但既有模型、连接、权限或单次接纳等发送准入条件尚未满足
- **THEN** Composer SHALL 仍显示发送按钮并将其禁用，SHALL NOT 因暂不可发送而切换为停止按钮
- **AND** 键盘发送 SHALL 遵守同一准入限制；条件恢复满足后 SHALL 恢复发送可用性

### Requirement: Composer 支持 Markdown 结构编辑

Composer SHALL 在支持原生 insertText 编辑事务的浏览器中保留 Human 编辑 Markdown 列表时的结构语义，同时继续使用现有受控 textarea 和 assistant-ui Composer runtime。

#### Scenario: 列表续项与层级编辑

- **WHEN** Human 在 Composer 中以 Shift+Enter 换行，且当前行是无序、有序或嵌套列表项
- **THEN** Composer SHALL 插入同级列表前缀；有序列表 SHALL 使用当前项之后的序号
- **AND** Human 按 Tab 或 Shift+Tab 时，当前列表项 SHALL 分别增加或减少一层缩进；有序项 SHALL 按目标层级的前项接续编号，新层级 SHALL 从 1 开始
- **AND** 非列表行的 Tab SHALL 保留浏览器默认输入导航行为

#### Scenario: 空列表项退出列表

- **WHEN** Human 在只包含列表标记的空列表项上按 Shift+Enter
- **THEN** Composer SHALL 删除该项的列表标记并插入普通换行
- **AND** 后续输入 SHALL 位于列表之外

#### Scenario: 粘贴 Markdown 结构

- **WHEN** Human 粘贴包含无序、有序或嵌套列表的 Markdown
- **THEN** Composer SHALL 保留剪贴板中的 Markdown 文本、换行、缩进和序号结构
- **AND** SHALL NOT 将其转换为 HTML、富文本节点或新的消息协议

#### Scenario: 原生输入、IME 与 Undo 边界

- **WHEN** Human 在 Composer 中输入、撤销或处于 IME composing 状态
- **THEN** 普通 Enter SHALL 继续触发现有发送边界，Shift+Enter SHALL 继续换行
- **AND** composing 期间 SHALL NOT 应用列表变换，浏览器原生 Undo SHALL 能撤销最近一次结构编辑

#### Scenario: 原生编辑事务不可用

- **WHEN** 浏览器不能应用原生可撤销编辑事务
- **THEN** Composer SHALL 保留原选择范围和原生按键行为，SHALL NOT 使用不可撤销的文本替换冒充结构编辑

### Requirement: Composer 提交按 Turn 接纳边界清空与恢复

Renderer SHALL 在 Human 提交时保留当前 Composer 的精确 Markdown 草稿，并立即清空文本；清空动作 SHALL NOT 等待 Provider 或完整 Turn 结算。只有当同一 canonical Turn ID 能证明未被 Core 接纳时，Composer 才可恢复该精确草稿。已接纳但执行失败或 outcome unknown 的 Turn SHALL NOT 恢复草稿。Composer 的附件 SHALL 继续由 assistant-ui Composer/runtime 与其 Attachment Adapter 持有，恢复 SHALL 通过同一 runtime 完成，SHALL NOT 建立第二个附件状态源。

#### Scenario: Human 提交后 Composer 立即清空

- **WHEN** Human 提交一个包含 Markdown 文本或附件的 Composer
- **THEN** Composer SHALL 在等待发送请求或 Agent 响应期间保持空文本
- **AND** 原文 Markdown 字符串及既有附件载荷 SHALL 由同一 runtime 交给 onSend，原样保留换行、列表结构和空白；取消沿原入口

#### Scenario: Turn admission 失败恢复精确草稿

- **WHEN** 发送请求在 canonical Turn claim 持久化前失败，且当前 Composer 仍属于该提交、没有更新的文本或附件
- **THEN** Composer SHALL 恢复提交前完整 Markdown 草稿，包括空白、换行和列表结构
- **AND** assistant-ui SHALL 在同一 Composer runtime 中恢复本次提交的附件

#### Scenario: 已接纳的执行失败不恢复草稿

- **WHEN** canonical Turn 已持久化但 Provider execution 失败，或 dispatch 后 outcome 为 unknown
- **THEN** Composer SHALL 保持清空状态
- **AND** 界面 SHALL 展示所属 Turn 已发布的失败或不确定性诊断，保留适用的显式重试入口

#### Scenario: 较新的输入或 Session 使旧提交回调失效

- **WHEN** Human 在提交后输入新文本、增删附件，或一个新 Session 使 Composer identity/key 发生变化
- **THEN** 旧提交的异步回调 SHALL NOT 清空、恢复或覆盖较新的 Composer 状态
- **AND** 新 Session SHALL 以自己的 Composer identity 接收后续输入

#### Scenario: 普通运行状态更新不阻止失败恢复

- **WHEN** 提交后仅发生发送状态、运行状态或模型投影更新，Human 未修改文本或附件且未切换 Composer
- **THEN** 明确的 admission 失败 SHALL 仍恢复精确草稿与附件
- **AND** 恢复资格 SHALL NOT 依赖 runtime 通知次数

### Requirement: 在 Composer 检查可选 Agent 或会话绑定

Composer SHALL 在原位置提供可用 Agent 的菜单。Draft 按已加载的可选项展示 Agent，已建会话只展示其绑定和已有 Session 状态。打开菜单 SHALL NOT 探测 Agent、请求模型目录、重连或修改绑定。

#### Scenario: Draft 检查单个候选并按已有选项选择

- **WHEN** Human 用指针或键盘打开 Draft 的 Agent 选择器
- **THEN** 只有一个可用 Agent 时仍可查看，选项以名称显示已有可选身份且不附加状态副标题
- **AND** 多个可选 Agent 时保留原选择操作

#### Scenario: 在线与离线会话只读检查同一绑定

- **WHEN** Human 用指针或键盘打开已绑定 Session 的 Agent 菜单，包括已断开连接、缺少当前模型目录或需要配置连接的会话
- **THEN** 菜单 SHALL 只显示该 Session 的绑定 Agent 和已有的会话状态详情
- **AND** 指针与键盘均不能改绑；关闭后回到原输入现场，发送、停止及配置连接仍依原准入规则

### Requirement: 输入区以当前讨论和路由呈现可用选择

Composer SHALL 从同一 Agent 选择或已建 Session 绑定读取品牌标记、模型目录和权限能力。草稿只持有未提交的选择，提交后权限沿所属 Turn 的快照执行。

#### Scenario: 创建目的和品牌随原草稿

- **WHEN** 从 Principles 的讨论创建入口或普通新讨论打开草稿，或切换 Agent、附上图片
- **THEN** Principles 创建草稿以当前语言提示创建 Principle，普通新会话 SHALL 显示普通讨论提示；Changes 不再提供由 Board 快捷入口触发的创建专属提示；新草稿不继承前一草稿的提示或正文，首条接纳前不建立业务对象。右上角按选择显示略倾斜的半透明无底板品牌轮廓，仅裁剪装饰层，预留可输入空间；标记不截断附件菜单、不接收点击、不重复辅助名称。

#### Scenario: 选择模型、推理和速度

- **WHEN** 用鼠标或键盘展开能力菜单，连续更改模型或其声明的能力
- **THEN** 输入容器以投影与阅读面分层，常态无重复外框。左侧紧排可用的 Agent 和附件入口，缺项不留空槽，权限、模型与发送在右。窄窗可换行，菜单、图片、输入与唯一末端动作完整可达。模型行始终存在，能力栏在触发器上方、子选项在行右侧，仅提供所属模型的选项。选择即通过原更新入口保存，保留菜单，可继续选择、点外部或 Escape 关闭。失败显示原错误。收起时模型为主、推理为次，有速度能力方在前方以空心或实心闪电、本地化提示与可访问名称区分标准或快速。意图设置同样呈现完整选择，失效原因可由指针或焦点读取；发送沿目录校验。

#### Scenario: 改权限或读取选择的响应晚到

- **WHEN** 已提交期间改选下一轮权限，切换到选项更少的 Agent，或先前的读取晚于保存和较新读取返回
- **THEN** 原提交使用原权限，新提交使用显式支持的选择；不支持时标明不可选并阻止发送，直到 Human 改选。旧读取的成功或失败均不回退当前配置或错误；新会话各入口按对应路由继承已保存的完整选择。

#### Scenario: 认证准备、登录取消和恢复

- **WHEN** Host 报告当前 Agent 需认证，或登录、复查与实际准备返回
- **THEN** 模型与发送位置提供适用登录或配置入口，保留草稿和独立动作，阻止依赖认证的发送。认证、连接、目录按各自结果更新，取消或失败显示具体原因及重试入口；恢复后等待 Human 发送。

### Requirement: 用户输入保留图文相对顺序

一次用户提交 SHALL 保留 Composer 中图片与前后文字的相对顺序；首次显示、发送和历史读取 SHALL 按同一条消息呈现。首次显示与提交使用输入顺序，有序回放采用 Provider 实际返回顺序。

#### Scenario: 在两段文字之间粘贴图片并重开会话
- **WHEN** Human 在 A 和 B 之间粘贴图片、发送消息并重新打开该 Session，Provider 按提交顺序返回有序内容
- **THEN** Composer、发送后的气泡和由有序原生内容恢复的气泡 SHALL 均显示 A、图片、B；Agent 收到对应顺序的一次输入。

#### Scenario: Provider 返回另一种明确顺序
- **WHEN** 提交是 A、图片、B，Provider 回放明确返回 A、B、图片
- **THEN** 回放 SHALL 显示 A、B、图片，保持同一条消息。

### Requirement: Composer 图片紧凑展示并保留附件操作

Composer SHALL 去掉图片预览上下额外的容器留白，保留文件名及可操作的移除按钮。

#### Scenario: 在文字之间预览并移除图片
- **WHEN** 用户在文字之间插入图片，然后点击该图片的关闭按钮
- **THEN** 草稿 SHALL 先紧邻相邻内容显示图片，文件名可读、关闭按钮可点；移除后相邻文字与其顺序保持，原图位置不遗留空行。
