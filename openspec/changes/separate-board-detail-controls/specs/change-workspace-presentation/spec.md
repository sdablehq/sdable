## ADDED Requirements

### Requirement: Change Detail Header 按删除、主操作与视图 Tab 分区

Change Detail Header SHALL 将操作区至少分为最左侧的 Delete/Remove 区与其后的主操作区，并使用垂直线分隔；视图 Tab 切换 SHALL 保持在操作区右侧作为独立区域。Delete/Remove 区 SHALL 对全部非终态 Change 提供既有 Delete（Cancelled 的既有 Remove 按 capability 保留），SHALL NOT 与主操作混排。主操作区 SHALL 以 New Session 为最左动作（Done、Cancelled 与没有可用 Agent 时除外），随后按 Stage 展示专属操作：Draft 为 Approve & Run；Ready 为 Rework 与 Accept，Rework 在 Accept 左侧；Running 为 Coordinator play/stop 与「停止当前 Change」。Cancelled 的主操作区 SHALL 按「Cancelled 详情提供用此方案新建草稿」Requirement 展示新建入口。Running 的「停止当前 Change」SHALL 使用与 play/stop 同一图标按钮风格的 destructive pause 按钮，显示为红色圆角方形，并 SHALL 只在 Detail 出现；Board card SHALL NOT 展示该按钮。普通再次运行 SHALL NOT 出现在 Header；Running 的空闲推进由 Coordinator play/stop 承担，中断恢复由同一 Play 控制进入既有恢复确认或恢复边界。分区、分隔线和图标样式 SHALL NOT 改变各动作的 Core/Host 准入、确认、失败或进行中语义。

#### Scenario: Draft 详情操作区

- **WHEN** Human 查看 Draft Change 的 Detail Header
- **THEN** 最左 Delete/Remove 区 SHALL 展示既有 Delete 入口（capability 允许时）
- **AND** 主操作区 SHALL 依次显示 New Session 与 Approve & Run
- **AND** 两区之间 SHALL 有垂直分隔线，视图 Tab SHALL 位于右侧

#### Scenario: Ready 详情操作区

- **WHEN** Human 查看 Ready Change 的 Detail Header
- **THEN** 最左 Delete/Remove 区 SHALL 展示既有 Delete 入口（capability 允许时）
- **AND** 主操作区 SHALL 依次显示 New Session、Rework 与 Accept，Rework 在 Accept 左侧
- **AND** 两区之间 SHALL 有垂直分隔线，视图 Tab SHALL 位于右侧

#### Scenario: Running 详情操作区

- **WHEN** Human 查看 Running Change 的 Detail Header
- **THEN** 最左 Delete/Remove 区 SHALL 展示既有 Delete 入口（capability 允许时）
- **AND** 主操作区 SHALL 依次显示 New Session、Coordinator play/stop 与红色圆角方形 pause「停止当前 Change」
- **AND** 「停止当前 Change」SHALL 只在 Detail 出现并保持 Change 范围停止语义

#### Scenario: Board Running 不出现 pause

- **WHEN** Human 查看 Board 的 Running card
- **THEN** card SHALL 只显示 Coordinator play/stop
- **AND** SHALL NOT 显示 Change 级停止、Delete/Remove 或普通再次运行

#### Scenario: 恢复不静默执行

- **WHEN** Running Change 的权威状态要求启动恢复或工作区恢复，Human 点击同一 Play 控制
- **THEN** 系统 SHALL 进入既有恢复确认或恢复边界
- **AND** SHALL NOT 直接切换 playing、跳过确认、静默重建工作区或显示独立恢复按钮

#### Scenario: 终态 Detail

- **WHEN** Human 查看 Done 或 Cancelled 的 Detail Header
- **THEN** Done SHALL 不展示 Delete/Remove 或主操作
- **AND** Cancelled SHALL 按 capability 在 Delete/Remove 区展示既有 Remove，并按 workspace-navigation-presentation 的「Cancelled 详情提供用此方案新建草稿」Requirement 在主操作区展示新建草稿

#### Scenario: Draft 启动中断保留原恢复边界
- **WHEN** Draft 的权威状态要求恢复尚未完成的 Approve & Run
- **THEN** Header SHALL 通过既有 Approve & Run 操作位置进入原启动恢复边界，并显示适用的进行中或恢复文案
- **AND** 系统 SHALL 保留原启动身份、精确批准依据与已完成步骤
- **AND** 系统 SHALL NOT 为 Draft 增设 Running Play 或普通再次运行入口

#### Scenario: 没有可用 Agent 时保留其余操作
- **WHEN** 非终态 Change 没有可用于新建 Session 的 Agent
- **THEN** Header SHALL 不展示 New Session
- **AND** 其余操作 SHALL 按各自 Core capability 与进行中事实展示，不因 New Session 缺失而改变顺序或确认边界
