## MODIFIED Requirements

### Requirement: 主 Composer 按当前输入切换运行中动作

系统 SHALL 根据当前 Session 是否存在运行中的 Turn，以及 Composer 是否有正文或附件，投影末端的停止或发送按钮。当前页面 SHALL 消费所选 Session 的 Core Turn 决定停止资格；未读到 Turn 时 MAY 消费本页提交或该 Session 的活动投影。按钮与停止命令 SHALL 使用同一状态，项目级活动列表 SHALL NOT 决定当前 Composer 的动作。同一 Composer 内的停止与发送 SHALL 互斥，SHALL NOT 同时提供可操作的停止和发送按钮。仅有空白正文且没有附件 SHALL 视为空输入；发送准入条件 SHALL NOT 改变输入是否为空的判断。

#### Scenario: 运行中空输入与非空输入互斥

- **WHEN** 当前 Turn 正在运行且 Composer 为空输入
- **THEN** 末端 SHALL 只显示停止按钮，点击后 SHALL 使用既有的停止当前 Turn 操作
- **WHEN** Composer 有正文或附件
- **THEN** 末端 SHALL 只显示 Enter 发送按钮；运行中发送 SHALL 按已协商的可用性默认 Steering 或进入 Session 队列，Composer SHALL NOT 提供跟进方式选择；键盘发送与按钮 SHALL 走同一准入路径

#### Scenario: 无运行中 Turn 时显示发送操作

- **WHEN** 当前 Session 没有运行中的 Turn
- **THEN** 末端 SHALL 只显示发送按钮，不显示停止按钮
- **AND** 空输入时发送按钮 SHALL 禁用；有正文或附件时 SHALL 沿既有准入与调度规则发送，空闲发送继续按既有规则启动下一轮

#### Scenario: 有输入但暂不可发送

- **WHEN** Composer 有正文或附件，但既有模型、连接、权限或单次接纳等发送准入条件尚未满足
- **THEN** Composer SHALL 仍显示发送按钮并将其禁用，SHALL NOT 因暂不可发送而切换为停止按钮
- **AND** 键盘发送 SHALL 遵守同一准入限制；条件恢复满足后 SHALL 恢复发送可用性

### Requirement: 队列与聊天时间线按 Turn 输入发布分离

界面 SHALL 将普通输入投影到互斥的队列表面与聊天时间线，并在两者之间按 Core 的 Turn 输入发布事实与 Host 的 Steering 事实迁移。空闲发送与 Draft 首条 SHALL 在提交时进入聊天时间线。存在运行中 Turn 时，界面 SHALL 读取 Session/conversation 缓存的 Steering 能力：可用时该输入 SHALL 作为所属 Turn 内的 Steering 条目进入聊天流，以同一持久消息身份认领并注入当前 Turn，SHALL NOT 显示为等待下一 Turn 的队列条目，也 SHALL NOT 要求“调整方向”；不可用时尚未成为任何 Turn 输入的运行中追加、暂停保留与提交结果未确认的输入 SHALL 只显示在 Composer 上方队列中，并可检视完整正文、真实状态和适用操作。Core 将该输入持久写入 Transcript 作为 Turn 的 user-message 后，界面 SHALL 只显示其时间线气泡。迁移 SHALL 只发生一次，SHALL NOT 依据提交动作、等待时长、气泡挂载或历史读取结果推断。已发布输入 SHALL 按 Core 顺序插入当时时间线末尾；发布后即使派发、准备或执行失败、暂停或重试，SHALL NOT 回到队列或产生第二条气泡。队列与气泡 SHALL 共用既有 Session 队列、提交身份和正文事实，SHALL NOT 建立第二队列、第二正文副本或派发权威。Steering 条目 SHALL NOT 被当作新 Turn 的起始输入；其 pending 位置在当前尾部，Host 记录边界后按该边界定位。由已建立 Steering 条目产生的 Suspended 或 Uncertain 输入 SHALL 在原聊天流条目保留原文、真实状态与诊断，SHALL NOT 改建队列副本，也 SHALL NOT 自动重放。

#### Scenario: 运行中追加停留在队列

- **WHEN** Session 存在运行中的 Turn 且 Steering 不可用，Human 提交追加消息
- **THEN** 该消息 SHALL 在 Composer 上方队列中显示完整正文、图片数量与真实状态，并提供适用操作
- **AND** 在成为 Turn 输入前 SHALL NOT 在聊天时间线显示该输入或占位

#### Scenario: 发布时在时间线末尾建立一次

- **WHEN** 队列中的消息被 Core 持久写入 Transcript 作为下一 Turn 的 user-message
- **THEN** 队列条目 SHALL 移除，聊天时间线 SHALL 在当时末尾按 Core 顺序建立一次该输入的气泡
- **AND** 准备、运行、失败、中断、执行未知与暂停 SHALL 继续更新同一气泡，不重复插入或移动

#### Scenario: 空闲发送与 Draft 首条立即进入时间线

- **WHEN** Session 没有运行中的 Turn，或 Draft 收到首条消息
- **THEN** 界面 SHALL 在提交时立即建立右对齐的普通用户气泡；接纳、队列快照、派发和正式正文到达期间持续使用同一气泡
- **AND** 队列组件、编辑和删除操作 SHALL 仅出现在 Composer 的真实未派发队列中；已进入时间线的气泡 SHALL 只显示真实异常诊断，不因瞬时 pending 快照改为队列布局；接纳失败 SHALL 按既有草稿恢复规则处理

#### Scenario: 乐观输入在写入会话记录后原位变色

- **WHEN** 共享聊天时间线乐观插入任一用户输入，包括常规消息、Draft 的普通或预设首条消息及同轮 Steering
- **THEN** 同一气泡 SHALL 使用主题适配的中性灰底，直到收到对应输入的 Transcript 序号或同一身份的正式用户消息，再原位切换为「发送气泡统一浅青色并限制宽度」规定的已发送浅青底，并保留预设消息的标题、正文与展开状态
- **AND** 接纳、建立 Session、Agent 开始输出及等待时长 SHALL NOT 作为写入凭据；同轮多条输入 SHALL 分别确认；已写入的历史直接使用已发送表面，未确认或失败保留既有诊断与恢复入口

#### Scenario: 暂停、未确认与重启后留在队列

- **WHEN** 未进入 Steering 的输入尚未成为 Turn 输入且队列暂停、提交结果未知，或应用重启后仍有未派发消息
- **THEN** 该输入 SHALL 继续显示在 Composer 队列中并展示真实原因、诊断与适用恢复入口
- **AND** SHALL NOT 显示为时间线气泡、自动发送或伪装为已送达

#### Scenario: Steering 成功后进入时间线

- **WHEN** Steering 可用时 Human 在运行中的 Turn 发送普通消息，并收到 injected
- **THEN** 该输入 SHALL 按 Host 记录的 Steering 边界在时间线定位同一条目，不要求先在队列中点击“调整方向”
- **AND** 注入失败或结果未知 SHALL 在同一聊天流条目保留真实诊断，SHALL NOT 复制条目或自动重放

#### Scenario: 发布后失败不回队列

- **WHEN** 已发布输入在准备、派发或执行阶段失败、暂停或重试
- **THEN** 其正文与诊断 SHALL 只在该时间线气泡上更新
- **AND** SHALL NOT 重新创建队列条目或第二条气泡
