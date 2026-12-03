## ADDED Requirements

### Requirement: 常用桌面操作由控件和布局表达

项目列表、创建表单、规范、原则、会话栏和设置 SHALL 由现有操作控件、字段标签、选择态及实际结果表达用途。没有可展示条目时 SHALL 保留适用的添加、创建或配置入口。失败、恢复及确认所需的条件和后果 SHALL 保持可读。

#### Scenario: 浏览入口和表单

- **WHEN** Human 打开空项目列表、空规范或原则页面、空会话栏、新建 Change 表单或设置
- **THEN** 添加、创建或配置 SHALL 由现有控件表达，表单 SHALL 保留字段名称、默认选择与输入行为
- **AND** SHALL 不重复呈现同一标题、常用控件的教程或会话创建说明

#### Scenario: 查看常用 Agent 与工作区准备

- **WHEN** Human 浏览常用 Agent 选择或编辑项目准备命令
- **THEN** 常用 Agent SHALL 以选择计数表达容量，并保留简短的启动连接说明
- **AND** 准备设置 SHALL 说明命令可选、实际工作目录和执行时机，重试仍由对应 Change 的现有恢复入口提供

#### Scenario: 在桌面对话输入消息

- **WHEN** Human 打开可输入的桌面对话
- **THEN** 空输入框 SHALL 显示本地化品牌文案，中文为“与Sdable共同构建”，并拥有独立于占位文案的本地化消息输入名称
- **AND** Definition 的有效确认 SHALL 由动作名称表达保存或创建，修订及失败状态 SHALL 保留相关说明

#### Scenario: 在看板拖动可托付 Change

- **WHEN** Human 将可托付的 Change 拖到托管区域
- **THEN** 可放入的区域 SHALL 通过轮廓表达目标，禁止放入时 SHALL 提供可读原因
- **AND** 拖放资格、回读与键盘托付入口 SHALL 遵循现有托管合约
