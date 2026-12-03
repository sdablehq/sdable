## MODIFIED Requirements

### Requirement: 全局操作按钮由动作目的决定完整配方

系统 SHALL 定义全局 `button-cmp`，并 SHALL 让调用方只按产品责任选择 `entry`、`advance`、`manage`、`assist`、`remove` 或 `destructive` 动作目的。每个 purpose SHALL 在组件内部固定合法的 size、tone、emphasis、composition 基线和交互状态，而 SHALL NOT 让调用方直接传入或自由组合 emphasis、tone、size、颜色或阴影。`entry` SHALL 是 36px 高、随 UI 基线的 Large 一级入口；`advance`、`manage` 与 `destructive` SHALL 是 32px 高的 Medium 动作；`assist` 与 `remove` SHALL 是 28px 高的 Small 低干扰动作。`remove` SHALL 使用 danger 文字、透明默认表面和透明默认边框，仅在 hover 显示 danger 轮廓，并在 pressed 使用浅 danger 表面；`destructive` SHALL 使用实心 danger 表面，并只负责执行、最终确认删除或立即停止等危险承诺。六类 SHALL 统一使用 `650` 字重、`-0.01em` 字距与 6px 圆角。Theme SHALL 在 light/dark 下分别完整拥有每类动作的 surface、border、text、icon、hover、pressed 与 focus 表达；普通按钮 SHALL 无装饰性阴影、上浮或缩放。New Session 与 Board 页头以外带文案的 New Change SHALL 使用 `entry`；Board 页头的手动新建 Change 图标按钮 SHALL 使用 `assist`；Specs“提议修改” SHALL 使用 `assist`。Navigation、disclosure、tab、switch、segmented selector、card/list selector、drag/status surface 与整卡导航 SHALL 保留所属交互模式的独立表面，且 SHALL NOT 被 `button-cmp` 收编。

Board 操作容器 SHALL 使用限定的尺寸约束：Board 页头 New Change 图标按钮为 36px，各 Stage card 操作按钮统一为 32px；其他位置继续使用上述 purpose 尺寸基线。该约束 SHALL NOT 覆盖 purpose 的颜色、表面或交互状态，也 SHALL NOT 增加自由 size 参数。

所有独立的普通桌面操作 SHALL 使用同一个原生按钮实现；纯图标入口 SHALL 复用该实现并有可访问名称。已有明确交互模式的 Composer 发送/停止、复合图表节点、图片查看器、内嵌预览内容与局部编辑决策组 SHALL 保持其所属模式；独立的重试、重读、搜索提交、分页、设置管理与打开详情操作仍适用共享配方。

调用方 SHALL 只从原操作 owner 提供当前按钮自身是否正在执行。共享按钮 SHALL 在该状态使用原生 disabled 和可访问的忙碌语义，保持字重、文字大小和几何规格，通过一个表面强度降低有底色按钮的底色与描边；透明按钮可降低其前景强度。调用方提供进行中文案时，按钮 SHALL 以两句文案自然预留同一宽度。因资格不足或其他动作被限制的按钮 SHALL 使用既有普通禁用配方，不显示为正在执行。真实业务命令、表单提交、焦点和失败恢复 SHALL 继续走各自原入口。

#### Scenario: 页面呈现操作按钮

- **WHEN** 页面需要创建一级对象、推进流程、执行普通管理、提供低干扰辅助动作、发起删除流程或确认破坏性操作
- **THEN** 调用方 SHALL 只选择对应的 `entry`、`advance`、`manage`、`assist`、`remove` 或 `destructive` purpose
- **AND** `button-cmp` SHALL 从 purpose 确定完整视觉和交互配方
- **AND** `entry` SHALL 保留 New Session 的轻巧外框—文字比例与表现性 hover
- **AND** 带文案的 `assist` SHALL 使用灰色低干扰表面且 SHALL NOT 产生 hover/pressed 位移或阴影
- **AND** icon-only `assist` SHALL 在默认与 hover/pressed 状态均保持透明表面，并在 hover 时使用 theme-owned 强调色，且 SHALL NOT 产生缩放、布局位移或阴影
- **AND** `remove` SHALL 以持续可见的 danger 文字表达删除意图，在默认态保持透明表面与边框，只在 hover 显示 danger 轮廓，且 SHALL NOT 产生位移或阴影
- **AND** 界面 SHALL NOT 通过局部 class 复制或覆盖按钮 surface、border、颜色、阴影与交互态

#### Scenario: Human 发起需要确认的删除

- **WHEN** Human 从 Change 卡片或 Principle 查看态首次选择删除
- **THEN** 初始删除入口 SHALL 使用 `remove` purpose
- **AND** 该入口 SHALL 只进入既有确认边界，不得提前执行删除
- **AND** 确认边界内执行删除的按钮 SHALL 使用 `destructive` purpose
- **AND** 本次视觉分层 SHALL NOT 改变既有删除命令、禁用状态、失败语义或结果投影

#### Scenario: Human 在不同 Theme 使用操作按钮

- **WHEN** Human 在 light、dark 或跟随系统的 theme 中查看或使用任一 `button-cmp`
- **THEN** 该 purpose 的默认、hover、pressed、focus、disabled 与 icon 表达 SHALL 引用当前 theme 的完整语义 token
- **AND** 切换 theme SHALL NOT 改变动作 purpose、尺寸、可用性或业务结果

#### Scenario: 页面使用 button 实现结构性控件

- **WHEN** 页面使用 HTML button 实现 navigation、disclosure、tab、switch、segmented selector、card/list selector、drag/status surface 或整卡导航
- **THEN** 该控件 SHALL 继续由所属交互模式定义结构和状态
- **AND** 该控件 SHALL NOT 因底层元素是 button 而继承 `button-cmp` 配方

#### Scenario: Human 使用普通桌面操作

- **WHEN** Human 使用卡片、弹窗、设置、工作区或错误提示内的普通文字、文字加图标或仅图标操作
- **THEN** 原生按钮 SHALL 从同一共享组件获得相同 purpose 的配方，并保留原名称、提交或点击入口及键盘行为
- **AND** 导航、折叠、选择和复合控件 SHALL 保持自己的交互模式

#### Scenario: 普通操作进入进行中

- **WHEN** 同一操作进入实际执行中，或因资格及其他动作而无法操作
- **THEN** 共享按钮 SHALL 区分操作自身的忙碌与普通禁用
- **AND** 正在执行的文字按钮 SHALL 保持文字与位置，仅淡化表面或透明按钮的前景；替换文案 SHALL 使用预留宽度
- **AND** 忙碌 SHALL 禁止鼠标和键盘再次触发，结算后 SHALL 按现有状态恢复交互
