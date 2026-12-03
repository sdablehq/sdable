## ADDED Requirements

### Requirement: Cancelled 详情提供用此方案新建草稿

Cancelled 详情的主操作区 SHALL 提供「用此方案新建草稿」（Create Draft from Plan）。来源清理进行中或该来源已有冲突操作时 SHALL 禁止提交。Remove SHALL 留在已有的移除区。

#### Scenario: 从 Cancelled 详情打开新草稿

- **WHEN** Human 发起创建
- **THEN** 同一操作在等待期间 SHALL 禁用重复提交，失败后重试 SHALL 沿用同一来源、revision 和命令身份
- **AND** 创建成功且用户仍在原详情时 SHALL 打开新草稿的详情；用户已离开时 SHALL 保持当前导航

## MODIFIED Requirements

### Requirement: Board 与 Detail 共享 Change 生命周期动作语法


系统 SHALL 让 Board card 和 Change Detail Header 按各自操作分区消费 Change 或 WorkRound 所属投影。共享动作 SHALL 复用所属操作的确认、执行及失败反馈；Running card SHALL 只提供 WorkRound 播放/暂停，Header SHALL 另提供当前 Change 的停止。New Session 和 Delete/Remove SHALL 仅保留在 Detail。操作的进行中状态 SHALL 绑定到 Change 和操作类型。Detail 的 Delete 入口 SHALL 使用 remove 并保留 destructive 最终确认。Change card 标题 SHALL NOT 展示没有产品语义的装饰圆点。

#### Scenario: Human 在 Board 与 Detail 查看同一 Change

- **WHEN** 同一 Running Change 分别显示在 Board card 与 Detail Header
- **THEN** 两处 SHALL 消费同一 Coordinator 的播放状态，Header SHALL 另在独立区提供当前 Change 的停止
- **AND** 当前 Change 停止 SHALL NOT 出现在 Board card

#### Scenario: Human hover Change 删除入口

- **WHEN** Human hover Change Detail 顶部的 remove 删除入口
- **THEN** 按钮 SHALL 保持默认边框颜色，不以 hover 边框高亮鼓励副操作
- **AND** 既有点击反馈、键盘焦点与 destructive 最终确认 SHALL 保持

#### Scenario: Human 查看各 Stage 动作

- **WHEN** Board 显示 Draft、Running、Ready 或终态卡片
- **THEN** Draft SHALL 提供准备和启动操作，Running SHALL 提供可用的 WorkRound 播放/暂停，Ready SHALL 提供适用的验收入口，Done SHALL 只提供查看，Cancelled SHALL 无推进动作
- **AND** Detail SHALL 按适用条件展示 New Session 和阶段专属操作。Draft 保留启动及其恢复，Ready 保留 Rework 和 Accept，Cancelled 提供用此方案新建草稿，并可按 capability Remove，Done 无生命周期操作
- **AND** 没有合法推进能力的 Running SHALL NOT 显示 Return to Draft

#### Scenario: 两个 Change 同时执行生命周期操作

- **WHEN** Change A 正在执行生命周期操作，且 Change B 具有合法生命周期动作
- **THEN** Change A 的对应操作 SHALL 显示自身禁用与进行中状态，文字按钮可用文案表达，图标按钮使用其可访问的忙碌状态
- **AND** Change B 的生命周期动作 SHALL 保持可操作且 SHALL NOT 显示 Change A 的操作文案
