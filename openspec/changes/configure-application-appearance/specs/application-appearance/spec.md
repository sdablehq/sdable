## ADDED Requirements

### Requirement: 自定义配色保留完整语义角色与可恢复性

系统 SHALL 在现有 Appearance 边界统一拥有默认颜色、语义表面和可读性校验；Settings 默认色板与根级投影 SHALL 消费同一默认值目录。现有 v4 配置结构 SHALL 保持，明暗主题仍各拥有 accent、background、foreground、contrast，SHALL NOT 新增组件级颜色配置、独立聊天主题或新持久化表面字段。派生颜色 SHALL 来自同一完整主题输入，card、附属面和 widget SHALL 保留各自责任，不因自定义 background 而变成同一底色。

contrast 的全范围 SHALL 保留 application-visual-system 的文字、焦点与必要表面下限；更高 contrast SHALL 不新增阴影等级、发光或局部边框规则。系统 SHALL 校验完整候选并原子提交单个 mode，SHALL NOT 静默改写 Human 明确提供的颜色种子，也 SHALL NOT 在页面端补色。默认与自定义 accent SHALL 不接管 focus / caret。

#### Scenario: Human 自定义主题并调整对比度

- **WHEN** Human 在选中或未选中的 mode 修改颜色、颜色选择器或 contrast 的 0/50/100 值
- **THEN** 候选 SHALL 在同一投影中产生有区别的表面与可读的文字、状态和焦点，dark 无装饰阴影、light 保留有限投影
- **AND** 无法满足门槛 SHALL 显示具体失败原因，保持上次有效投影、持久值与可修正输入；成功提交 SHALL 仅更新对应 mode

#### Scenario: Human 读取不再满足可读性的已保存主题

- **WHEN** 现有 v4 主题的字段合法但无法满足新增的主题门槛
- **THEN** 系统 SHALL 明确显示该 mode 的主题未应用，并使用该 mode 的安全默认投影，保留原始值可供查看、复制与修正
- **AND** 其他有效 mode、字体与辅助偏好 SHALL 保留；原始持久值 SHALL 不被启动、切换或重试保存自动覆盖
- **AND** 只有 Human 提交有效修正或明确恢复该主题后，系统 SHALL 以该决定保存对应颜色

#### Scenario: Human 在多窗口和系统配色间恢复设置

- **WHEN** theme / system 配色变化或窗口接收 storage 事件
- **THEN** 各窗口 SHALL 从同一偏好投影对应主题，不因主题更新丢失既有草稿、附件、选中、折叠、滚动与业务活动
- **AND** 窗口重新加载 SHALL 恢复已持久化的主题偏好；会话与草稿继续遵循原所属模块的既有恢复语义，不新增主题模块的会话持久化责任
- **AND** 存储失败 SHALL 可见且可显式重试，不声称未持久化值已经保存；跨窗口事件 SHALL 不丢失待重试的本地修改，并保留来自其他窗口的无冲突设置；单主题恢复 SHALL 不改变共享字体与另一主题

#### Scenario: Human 使用半透明侧栏

- **WHEN** Human 开启侧栏半透明或系统要求减少透明度
- **THEN** 透明区域 SHALL 按实际合成背景验证文字和必要状态；系统减少透明度时 SHALL 使用同主题实色
- **AND** 透明度 SHALL 在现有上限内按背景黑 / 白端点的最坏情况合成对比度确定性派生，不采样桌面；无可行半透明值时 SHALL 使用实色侧栏并显示辅助偏好说明，保留偏好，配色修正后重新计算；被测 Preview 内容 SHALL 不继承宿主颜色

## MODIFIED Requirements

### Requirement: 外观配置由单一偏好边界拥有
系统 SHALL 在 appearance-settings 提供应用与聊天共用的一份外观配置。浅色与深色主题分别配置颜色及对比度，表面与阴影表达由 application-visual-system 统一规定；UI、内容及代码字体、字重和字号跨主题共用。主题模式及辅助偏好同属这一配置边界。设置即时生效并保存于本机；不提供 App/聊天范围切换。旧 v3 双配置不读取、不迁移，新统一配置使用独立存储版本。默认设置使用 application-visual-system 定义的明暗主题策略并保留 14px UI 基线；代码字号继续独立配置，不因 UI 默认值变更而自动变化。聊天内容的 Regular 档以 450 的视觉字重投影，Medium 与 Semibold 档及已保存的字重选择保持其原有语义。

#### Scenario: Human 配置两个主题
- **WHEN** Human 修改浅色或深色外观并切换主题或重新打开应用
- **THEN** 每种主题 SHALL 恢复自身颜色配置，字体、字重、字号及侧栏半透明 SHALL 不随主题改变
- **AND** system 模式 SHALL 随系统配色变化应用对应配置

#### Scenario: Human 保存与恢复设置
- **WHEN** Human 调整外观或恢复默认
- **THEN** 当前界面 SHALL 即时投影对应偏好，恢复默认 SHALL 清除自定义投影
- **AND** 存储读写失败 SHALL 显示对应提示；写入失败 SHALL 保留待保存修改并允许显式重试；读取失败 SHALL 不覆盖未读取的持久值，允许重新读取或明确恢复全部默认
- **AND** 重新读取 SHALL 以持久值为准恢复，不将读取失败期间的临时预览宣称为已经保存
- **AND** 非法存储值 SHALL 不进入样式投影

#### Scenario: Human 导入或复制主题
- **WHEN** Human 复制主题或粘贴 SDable 主题 JSON 导入
- **THEN** 系统 SHALL 复制或原子更新选定明暗主题配置
- **AND** 非法 JSON、未知字段、非法颜色或数值，以及无法满足主题可读性与表面区分门槛的完整候选 SHALL 被原子拒绝并保留既有有效设置和可修正输入
- **AND** 剪贴板失败 SHALL 明确提示且允许重试

#### Scenario: 主题只导入和恢复颜色
- **WHEN** Human 导入、复制或恢复任一明暗主题
- **THEN** 仅颜色与颜色对比度 SHALL 被操作，字体、字重、字号与侧栏偏好 SHALL 保持不变
- **AND** 含旧字体或侧栏字段的主题 JSON SHALL 原子拒绝，旧 v2 偏好 SHALL 不读取或迁移
