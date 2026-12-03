## ADDED Requirements

### Requirement: 文字、焦点与状态使用可读的主题角色

系统 SHALL 为主文字、辅助信息、装饰或真实禁用内容使用明确的语义角色。普通正文、辅助说明、placeholder、来源、时间与工具摘要 SHALL 在实际合成背景上至少达到 4.5:1；较弱文字 SHALL NOT 隐藏仍需阅读的信息。必要控件图形、选择状态标记和自定义焦点 SHALL 至少达到 3:1。装饰分隔线和相邻 hover / pressed 色差 SHALL NOT 被误当作全部必须满足 3:1 的控件边界。真实禁用控件可采用较弱表达，但禁用原因 SHALL 满足信息文字门槛。

默认 dark SHALL 使用近白主文字、浅灰辅助信息和近白输入 caret；默认 light SHALL 使用深灰主文字、灰色辅助信息和深灰 caret。focus / caret SHALL 独立于品牌 accent 的修改，按其实际背景保持可读。宿主文本型 input、textarea、select、contenteditable 及其包裹区域 SHALL 遵循 application-visual-system Current 的「Host input focus remains flat」Requirement，保持平面聚焦，不增加高亮边框、轮廓或环状投影；编辑光标使用中性色，checkbox、radio、range、color、按钮与链接等非文本操作控件 SHALL 保留 2px、外偏移 2px 的中性键盘焦点轮廓。品牌色、Change 身份色、警告、错误和成功 SHALL 保持各自语义，状态不得仅靠颜色表达。

#### Scenario: Human 阅读次要信息和错误

- **WHEN** Human 阅读时间、来源、工具摘要、placeholder、失败原因或当前 blocker
- **THEN** 所有信息文字 SHALL 满足 4.5:1，当前错误及 blocker SHALL 同时有正文或明确标记
- **AND** 装饰色 SHALL 不成为普通信息的默认角色；代码、文本选择及有色消息表面上的文字 SHALL 以实际背景检查

#### Scenario: Human 使用输入光标和键盘焦点

- **WHEN** Human 聚焦文本型 input、textarea、select、contenteditable，或通过键盘遍历 checkbox、radio、range、color、按钮与链接
- **THEN** 存在编辑 caret 时 SHALL 可见且与输入内部背景至少达到 3:1，上述文本编辑控件及包裹区域保持平面与静止；checkbox、radio、range、color、按钮、链接等非文本操作控件的焦点 SHALL 与相邻背景至少达到 3:1 且不被遮挡或裁切
- **AND** 切换主题或修改 accent SHALL 不把焦点变成不可读的品牌色；原有焦点归属与关闭返回行为 SHALL 保持

#### Scenario: Human 识别品牌、身份与业务状态

- **WHEN** Human 查看品牌动作、Change 色标、选中项、警告、错误和成功
- **THEN** 颜色 SHALL 各自消费对应角色，并保留文字、图标、选中线或其他明确标记
- **AND** 彩色信息文字 SHALL 满足 4.5:1，必要图标与状态标记 SHALL 满足 3:1，不以整卡身份底色或额外投影表达严重程度

## MODIFIED Requirements

### Requirement: 宿主界面由全局视觉基础值拥有重复样式

系统 SHALL 以单一全局 token 边界提供宿主界面共用的颜色角色、语义字号、间距阶梯、边框宽度、焦点样式、圆角阶梯、阴影层级和动效时长。相同展示责任 SHALL 消费相同角色；组件 SHALL NOT 用局部裸值重新定义这些重复规则。布局所需的尺寸和内容适配 MAY 由对应 Surface 拥有，但 SHALL NOT 伪装为第二套全局视觉阶梯。

默认间距阶梯 SHALL 为 2、4、8、12、16、20、24、32px；普通描边 SHALL 为 1px，非文本操作的键盘焦点轮廓 SHALL 为 2px 并外偏移 2px。宿主文本型 input、textarea、select、contenteditable 及其包裹区域 SHALL 遵循 application-visual-system Current 的「Host input focus remains flat」Requirement，保持平面聚焦，不增加高亮边框、轮廓或环状投影；checkbox、radio、range、color、按钮与链接等非文本操作控件保留中性键盘焦点。主题颜色 SHALL 由现有 Appearance 的明暗及用户偏好投影，组件 SHALL NOT 自行拥有另一套主题值。UI 字号偏好 SHALL 遵循 application-appearance 的 Current Requirement；语义文字角色 SHALL 遵循 application-visual-system Current 的「应用使用单一语义字号层级」Requirement。

Board、Specs 与 Principles 的正文 SHALL 由公共页面内容容器拥有同一侧向留白，默认从左侧主导航相邻的内容区边界内缩 20px，并复用既有工作区内容间距 token。页面内列表 SHALL 从公共内容容器左边界开始并使用可用宽度，不得以局部居中或不同最大宽度增加导航到内容的距离。卡片自身尺寸、列表内间距及换行 MAY 由各页面内容拥有。

#### Scenario: Human 在宿主界面之间切换

- **WHEN** Human 浏览 Project Library、Board、Change Detail、Chat、Execution、Settings 和对话框
- **THEN** 相同视觉责任 SHALL 使用同一全局值或同一组件类型规则
- **AND** 明暗主题、用户字号与对比度偏好 SHALL 在上述界面保持同一作用范围
- **AND** 被测 Preview 页面内容 SHALL 保持自身样式，宿主 Preview 工具栏和容器 SHALL 使用宿主视觉系统

#### Scenario: 开发者新增宿主样式

- **WHEN** 开发者为宿主组件新增重复视觉属性
- **THEN** 样式合约 SHALL 检查所有宿主 SCSS/CSS，并拒绝组件中的裸十六进制颜色、绝对字号、数字圆角与全局主题重定义
- **AND** 重复的间距、描边、阴影与动效 SHALL 消费共享基础值或已命名的组件类型规则；仅当尺寸由内容、图标几何或特定布局决定时 MAY 使用有明确责任的局部值

#### Scenario: Human 切换 Board、Specs 与 Principles

- **WHEN** Human 在同一窗口与侧栏宽度下切换 Board、Specs 与 Principles
- **THEN** 三个页面的正文起点 SHALL 使用公共内容容器的同一侧向留白，默认距离左侧主导航边界 20px
- **AND** Principles 的 scope tabs 和卡片列表、Specs 的列表 SHALL 不再因各自的最大宽度或自动居中而额外向右缩进

#### Scenario: Human 调整窗口或侧栏宽度

- **WHEN** Human 缩窄或放宽窗口，或调整左侧导航及右侧会话栏宽度
- **THEN** Board、Specs 与 Principles 的内容起点 SHALL 继续跟随公共内容容器，导航侧留白保持一致
- **AND** Principle 卡片 SHALL 保留既有尺寸与换行规则，Specs 的展开阅读和 Board 的列浏览 SHALL 保持可用

### Requirement: 扁平化层级通过语义表面与有限投影表达

系统 SHALL 以工作区底图、主工作表面、附属上下文、独立内容单元和临时浮层组织界面。明暗主题 SHALL 共用这些职责及布局、字号、操作资格和信息顺序，分别投影表面、轮廓与阴影。导航与列表普通行、附属上下文和内嵌材料 SHALL 保持平面；主工作表面与独立内容单元 SHALL 使用共享 card 表面规则，临时浮层 SHALL 使用共享 overlay 表面规则。组件 SHALL NOT 保存独立主题或依赖局部裸值。

light 的 card SHALL 使用浅投影与极弱轮廓，overlay SHALL 使用有限浮层投影；阴影 SHALL 只有 none、card、overlay 三档。dark 的 card、overlay、导航连接面及附属区域 SHALL 不使用装饰性外投影、内投影、文字阴影或 drop-shadow 发光，SHALL 通过中性暗色的明度差、留白与必要轮廓区分。无模糊、无位移的选中或非文本操作控件焦点内描边 MAY 保留状态责任；dark 空间连接处的旧装饰性 inset 阴影 SHALL 替换为底色关系；Main / Nav / Discussion Rail 连接区 SHALL 保留无永久分隔 border 和连续表面的既有约束。平台拥有的原生窗口阴影不属于宿主样式规则。

容器内部 SHALL 优先使用对齐、留白与文字层级，SHALL NOT 按 DOM 深度逐层提亮或嵌套投影。普通页面可见独立容器层级 SHALL 不超过主工作表面和内容单元两层；同角色嵌套 MAY 共用底色并由边界和间距区分。警告严重程度、悬停和按下 SHALL NOT 改变阴影等级、上浮或缩放。被测 Preview 内容 SHALL 保持自身样式。

#### Scenario: Human 使用不同交互状态

- **WHEN** Human 在明暗主题下悬停、按下、聚焦、选中或禁用宿主控件
- **THEN** 状态 SHALL 由对应语义表面、文字、标记或焦点轮廓呈现，hover SHALL NOT 抹去已选中身份
- **AND** 文本型 input、textarea、select、contenteditable 及包裹区域的焦点 SHALL 保持平面，编辑光标和中性表面提示 SHALL 不增加高亮边框、轮廓或环状投影
- **AND** 普通按钮和卡片 SHALL NOT 因悬停或按下产生上浮、缩放、发光或投影变化
- **AND** 既有不响应 pointer hover 的 Detail Tab SHALL 保留该行为；减少动态效果 SHALL 关闭非必要动效
- **AND** disabled SHALL 保持尺寸和可读的禁用原因，不响应 hover / pressed；pending SHALL 仅投影真实活动

#### Scenario: Human 打开覆盖层

- **WHEN** Human 打开菜单、弹窗或工具提示
- **THEN** light SHALL 使用共享 overlay 投影，dark SHALL 使用可区分的浮层底色和必要轮廓且无装饰阴影
- **AND** 真正 Modal SHALL 保留既有遮罩；非 Modal 菜单 SHALL NOT 为视觉区分新增阻断遮罩
- **AND** 关闭后 SHALL 恢复既有焦点、草稿、选中和滚动，不改变业务数据

#### Scenario: Human 阅读主表面与独立内容单元

- **WHEN** Human 查看 Board 卡片、Change Detail 主卡、完整 Requirement、当前阻塞或 Settings 分组
- **THEN** 同类独立容器 SHALL 使用同一 card 几何和主题表面规则；light 有共享浅投影，dark 无装饰阴影
- **AND** Requirement 的 Content / Evidence、日志与内嵌材料 SHALL 保持平面，原有折叠、滚动与操作 SHALL 保持可达
- **AND** 当前阻塞、失败和证明缺口 SHALL 使用可读正文、标题和语义标记，不只靠阴影或弱灰文字表达

#### Scenario: Human 查看附属上下文与临时浮层

- **WHEN** Human 查看 Detail 快捷状态、菜单、弹窗或浮动宿主控件
- **THEN** 快捷状态 SHALL 以无独立投影的附属表面贴合主卡，并与主卡底色可区分；浮层 SHALL 消费对应主题的 overlay 表面
- **AND** 导航、普通列表行与普通按钮 SHALL NOT 因统一而被强行卡片化
- **AND** 侧栏空间连接的几何 SHALL 保留，dark 的装饰性连接阴影 SHALL 不保留

#### Scenario: Human 切换主题和阅读密度

- **WHEN** Human 切换明暗主题、自定义颜色、调整 UI 字号或缩窄窗口
- **THEN** 表面、文字、轮廓和投影 SHALL 消费同一 Appearance 投影，文字与操作 SHALL 不被裁切
- **AND** 正常、失败和恢复后的同类容器 SHALL 使用同一主题规则，主题切换 SHALL 不丢失草稿、附件、折叠、选中、滚动或业务活动

#### Scenario: Human 在深色中区分相邻表面

- **WHEN** dark 下连续阅读背景相邻独立卡、附属状态相邻主卡或主卡相邻浮层
- **THEN** 默认及自定义主题的这三类底色组合 SHALL 各达到至少 1.15:1 的合成背景对比度，并通过对应场景的视觉观察确认可区分
- **AND** 此门槛 SHALL 明确标记为 SDable 表面区分规则，不作为 WCAG 门槛；同角色嵌套和装饰分隔 SHALL 不套用该数值

#### Scenario: Human 在浅色中阅读平面与卡片

- **WHEN** light 下连续阅读、浏览列表、独立内容单元和临时浮层
- **THEN** 连续正文、列表行及附属材料 SHALL 保持平面；card 与 overlay SHALL 保留各自共享投影，不把所有区域统一卡片化
- **AND** 改变 dark 策略 SHALL 不改变 light 的布局、圆角、字号和操作位置
