## MODIFIED Requirements

### Requirement: Draft 准备标记在 Board 与方案页一致呈现

Board 的 Draft 卡片操作区 SHALL 在左侧仅显示准备标记 checkbox，不显示可见标签、info icon 或描述性 hover 提示。checkbox SHALL 保留“准备就绪”的可访问名称。现有生命周期动作 SHALL 保持原有操作区域。checkbox 与操作按钮 SHALL 保持同一行、垂直居中对齐，SHALL NOT 因准备文案占宽而分成上下行。受支持窄窗口中控件 SHALL 保持可见可操作，不重叠、不以隐藏按钮或裁切实现同行。错误说明可另行呈现，SHALL NOT 使 checkbox 与按钮分行。

Change 详情的方案 Tab SHALL 让“准备就绪”标记与描述标题及其编辑入口共享首行，描述标题在左，标记在右，垂直居中对齐。标记 SHALL 不在描述标题上方单独占行。读写错误 SHALL 可在标题行下独立显示。两个入口 SHALL 读写 change-definition 定义的同一用户事实，并具备鼠标、键盘及忙碌反馈，不在整卡导航按钮内嵌交互控件。点击标记 SHALL 不打开详情或触发启动。

详情标签或相邻 info icon 的 hover 与键盘提示 SHALL 说明：“标记此方案已完成准备。开启托管后，系统可自动推进已勾选的 Draft，并使用启动时最新保存的内容。”相关当前界面中引用此标记的文案 SHALL 使用“准备就绪”。提示 SHALL 不把标记写成系统校验通过或 Definition 确认。“准备就绪” SHALL 仍表示 change-definition 定义的用户准备标记，不表示 Ready 生命周期阶段。非 Draft SHALL 不显示可编辑 checkbox。

两个入口的 checkbox SHALL 使用统一的自定义外观，以 Sdable 青色表达选中状态，勾形长端 SHALL 略微伸出方框边界且不被裁切。选中与未选中 SHALL 可通过勾形区分；键盘焦点、禁用和忙碌状态 SHALL 可辨认，并遵循既有主题与非文本控件焦点规则。

#### Scenario: Board 打标独立于卡片导航
- **WHEN** 用户点击 Draft 操作区左侧 checkbox 或使用键盘切换
- **THEN** 系统 SHALL 只提交该标记修改，保持当前页面；详情读取 SHALL 同步结果
- **AND** 保存中 SHALL 防止同一标记重复提交，失败 SHALL 显示实际错误并保留可重试入口

#### Scenario: 方案 Tab 读取与提示
- **WHEN** 用户打开 Draft 方案 Tab 并 hover 或聚焦标记提示
- **THEN** 描述标题行的右侧 SHALL 显示真实勾选值和“准备就绪”标签，标记提示 SHALL 说明托管含义，用户能够在托管关闭时独立使用该标记
- **AND** 受支持窄窗口中，描述标题和标记 SHALL 继续同行且不重叠；标记错误 SHALL 在标题行下展示，标记仍在标题行右侧

#### Scenario: Board 仅呈现勾选框
- **WHEN** 用户查看或悬停 Draft 卡片准备标记
- **THEN** 标记区域 SHALL 仅显示 checkbox，不显示可见标签、info icon 或描述性 hover
- **AND** 辅助技术 SHALL 能读取“准备就绪”名称及真实勾选状态

#### Scenario: 自定义勾形与交互状态
- **WHEN** 用户在明暗主题中查看两个入口的选中、未选中、键盘聚焦、禁用及保存中状态
- **THEN** 两个入口 SHALL 使用同一自定义方框与 Sdable 青色勾形，选中勾形长端略微伸出框外且完整可见
- **AND** 用户 SHALL 能区分选择及操作状态，窄窗口中勾形与焦点不被裁切

#### Scenario: 卡片勾选框与按钮同行居中
- **WHEN** 用户查看 Draft 卡片，并在受支持范围内收窄窗口或调整字号，或标记进入保存中及失败状态
- **THEN** checkbox 与操作按钮 SHALL 保持同一行、垂直居中，按钮保留原有顺序和操作语义
- **AND** 控件 SHALL 不重叠、不隐藏或被裁切；失败说明可独立占行，checkbox 与按钮仍保持同行
