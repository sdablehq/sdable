# application-platform/local-preferences Specification

## Purpose

说明应用与聊天共用的本机外观如何保存和恢复、配置向导完成记录如何保留，以及如何从运行中的应用包取得版本信息。

## Requirements

### Requirement: 外观配置由单一偏好边界拥有

应用和聊天 SHALL 共享一份本机外观，明暗主题各自拥有颜色与对比度，字体、字重、字号、透明侧栏及辅助偏好共用。只读当前统一格式，旧双配置不迁移。UI 默认 12px，已保存的有效字号保持不变，代码独立默认 12px；空值、非整数和越界字号拒绝写入。

#### Scenario: Human 配置两个主题

- **WHEN** Human 修改浅色或深色外观并切换主题或重新打开应用
- **THEN** 每种主题 SHALL 恢复自身颜色配置，字体、字重、字号及侧栏半透明 SHALL 不随主题改变
- **AND** system 模式 SHALL 随系统配色变化应用对应配置

#### Scenario: Human 保存与恢复设置

- **WHEN** Human 调整外观或恢复默认
- **THEN** 当前界面 SHALL 即时投影对应偏好，恢复默认 SHALL 清除自定义投影
- **AND** 存储读写失败 SHALL 显示无法保存或读取的提示，并允许再次保存恢复
- **AND** 非法存储值 SHALL 不进入样式投影

#### Scenario: Human 导入或复制主题

- **WHEN** Human 复制主题或粘贴 Sdable 主题 JSON 导入
- **THEN** 系统 SHALL 复制或原子更新选定明暗主题配置
- **AND** 非法 JSON、未知字段、非法颜色或数值 SHALL 被拒绝并保留既有设置
- **AND** 剪贴板失败 SHALL 明确提示且允许重试

#### Scenario: 主题只导入和恢复颜色

- **WHEN** Human 导入、复制或恢复任一明暗主题
- **THEN** 仅颜色与颜色对比度 SHALL 被操作，字体、字重、字号与侧栏偏好 SHALL 保持不变
- **AND** 含旧字体或侧栏字段的主题 JSON SHALL 原子拒绝，旧偏好 SHALL 不读取或迁移

#### Scenario: 首版键切换后的恢复与同步

- **WHEN** 已有有效外观完成首版切换，随后重开应用或在两个窗口修改外观
- **THEN** 应用 SHALL 从当前正式键恢复对应设置，其他窗口 SHALL 收到同一键的有效变更。

### Requirement: 向导完成偏好保持原值

Host SHALL 以应用级 setupGuideCompleted 作为首次使用引导的唯一持久标记，沿用已保存的值。跳过或显示收尾蒙层时将其置为 true，各项目共享结果。步骤、会话及气泡状态仅在本次引导有效。

#### Scenario: 首次进入或重开项目

- **WHEN** 用户进入可用项目工作区
- **THEN** 完成位为 false 时从语言页开始，为 true 时直接工作。中途关闭应用且未触达完成条件，再次进入项目从语言页开始，设置读取已保存的值。

#### Scenario: 跳过或看到收尾蒙层

- **WHEN** 用户在 Agent 配置完成页选择跳过，或进入引导会话后离开并看到收尾蒙层
- **THEN** 两者写入同一完成位；后续进入任一项目均不重播。

### Requirement: 运行版本来自应用包

应用 SHALL 提供当前运行应用报告的版本。

#### Scenario: 无法取得运行版本

- **WHEN** 运行包版本读取失败
- **THEN** 应用 SHALL 保留不可用结果，不猜测或回退到源码常量，不影响独立维护入口。
