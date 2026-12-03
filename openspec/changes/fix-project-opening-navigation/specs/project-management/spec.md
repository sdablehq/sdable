## MODIFIED Requirements

### Requirement: Project 初始化以显式进度建立最小可用状态

系统 SHALL 在 Human 确认注册新 Project 或打开已注册 Project 后，以 Host 的实际准备、存储准入和必要设置建立项目外壳；准备完成后 SHALL 自动进入 Board 或恢复目标路由。Board、Session Rail 和目标详情各自读取并反馈状态；项目打开和路由恢复 SHALL NOT 等待隐藏页面、所有列、项目规范目录或与目标无关的读取。失败 SHALL 保留失败阶段与底层原因，并提供重试与返回 Projects；尚未准备完成 SHALL NOT 宣称项目可用。新注册的管理同意，以及 Host 建立管理目录、Git 与 OpenSpec 的既有职责 SHALL 保留。注册提交前的管理同意和失败 SHALL 在管理入口呈现，注册后必要准备及 OpenSpec 建立 SHALL 进入同一打开反馈。普通已注册项目的打开 SHALL NOT 重复注册、创建既有结构或要求管理与升级确认。

#### Scenario: 从 Projects 打开期间保留选择页

- **WHEN** Human 从 Projects 点击可用的已注册 Project，打开操作仍在等待或需要重试
- **THEN** 打开进度框 SHALL 在原项目列表与 Sdable 品牌横幅上方显示，背景遵循系统透明度偏好，模态期间仅对话框接受交互
- **AND** 打开成功后 SHALL 切换到工作区；选择返回时 SHALL 直接恢复项目列表交互

#### Scenario: 新 Project 初始化成功

- **WHEN** Human 确认管理一个满足前置条件的新 Project
- **THEN** 界面 SHALL 在管理同意之后以真实 Host 准备进度建立可用项目外壳并自动进入 Board
- **AND** Board 与 Rail SHALL 各自加载，未返回的分区不得将占位数据呈现为真实事实

#### Scenario: Project 初始化失败

- **WHEN** 注册提交、Git、OpenSpec 建立、管理目录或必要存储准备失败
- **THEN** 注册尚未成功时 SHALL 在管理入口保留原失败；注册成功后的打开视图 SHALL 保留已完成步骤、失败步骤和嵌套诊断
- **AND** Human SHALL 能关闭对话框返回可恢复入口，系统 SHALL NOT 将失败 Project 宣称为初始化完成

#### Scenario: 同一窗口重新打开 Project 保留已选择的目标

- **WHEN** Human 在同一桌面窗口中离开 Project，然后重新打开该 Project，且窗口状态已有一个 Change 详情或已建立的 Session 目标
- **THEN** 系统 SHALL 保留目标身份并在准备完成后恢复该目标，不得先挂载 Board 来重建该身份
- **AND** 新建的未提交会话不会被当作已建立 Session 恢复

#### Scenario: 自动路由不等待无关的 Board 首屏

- **WHEN** Project 准备完成且存在自动恢复的 Change 详情或 Session 路由
- **THEN** 系统 SHALL 进入并仅按身份加载该目标，Board 及项目规范目录不参与路由门槛
- **AND** 目标读取失败 SHALL 在目标范围提供错误和重试；旧项目或旧打开尝试的迟到结果 SHALL NOT 恢复当前路由

#### Scenario: 模型目录不参与 Project 打开

- **WHEN** Host 已完成项目外壳的必要准备，而一个或多个 Agent 的模型目录尚未加载
- **THEN** 工作区 SHALL 先进入 Board 或恢复目标路由，Host 在工作区可见后启动本进程的首次自动目录发现
- **AND** 目录的加载、失败与重试 SHALL NOT 阻塞 Project、Board 或无目录依赖的操作；目录诊断在 Settings 按 Agent 呈现

#### Scenario: Project 准备完成通知丢失时继续打开

- **WHEN** 当前打开尝试已收到 Host 对 Project 准备请求的确认，仍在等待其结束
- **THEN** 界面 SHALL 在事件之外按低频节奏读取同一 Project 的 Host 快照，复用在途读取，不重发准备命令
- **AND** 以当前请求的真实终态进入 Board、恢复目标路由或展示 Host 失败；临时补读失败 SHALL NOT 将准备标为失败
- **AND** 请求结束、切换目标、返回 Projects 或进入退出恢复时 SHALL 停止该等待期的补读，迟到结果 SHALL NOT 取得打开权限
