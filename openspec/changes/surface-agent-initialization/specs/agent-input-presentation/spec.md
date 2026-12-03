## ADDED Requirements

### Requirement: Composer 投影 Agent 运行期初始化

统一 Composer SHALL 投影 Host 拥有的当前 Agent 运行期初始化事实，明确区分初始化中、初始化失败、就绪与未配置。界面 SHALL NOT 从空模型目录或空 resolved intent 推断未配置，SHALL NOT 自建初始化计时器或第二状态源。消息发送仍 SHALL 遵循既有配置、目录、连接与 Session 准入。

#### Scenario: 新讨论等待初始化

- **WHEN** Human 打开新讨论且选中 Agent 正在初始化，即使尚无 resolved intent
- **THEN** Composer SHALL 显示正在初始化及忙碌反馈，允许编辑文本草稿并保留已添加附件，新增附件 SHALL 仍遵循已知模型能力，并暂时禁用依赖目录的发送
- **AND** Principles 新讨论、Running Change 新会话和无 Session 的 Change 讨论页签 SHALL 能打开草稿并展示当前初始化状态，不以发送资格阻止草稿入口
- **AND** 页面切换或组件重挂 SHALL NOT 重新启动探测，目录就绪后 SHALL 显示正常模型选择

#### Scenario: 初始化失败由 Settings 恢复

- **WHEN** 当前 Agent 初始化失败
- **THEN** Composer SHALL 显示初始化失败状态及对应 Agent 的 Settings 入口。具体原因、诊断复制和重新初始化在 Settings 展示
- **AND** 重新初始化 SHALL 调用同一 Host 能力并投影新的初始化中，进行中重复操作 SHALL NOT 启动第二轮
- **AND** 成功后 SHALL 恢复正常目录准入，失败后 SHALL 保持明确失败终态

#### Scenario: 已有 Session 等待和恢复

- **WHEN** Human 查看已绑定 Agent 的 Session，而该 Agent 初始化中或初始化失败
- **THEN** 系统 SHALL 保留历史查看、Session 切换、草稿、附件及不可变 Agent 绑定，并在同一 Composer 展示当前初始化状态与适用恢复动作
- **AND** 初始化状态更新 SHALL NOT 清空或替换 Human 草稿，当前 Turn 的停止操作 SHALL 继续遵循既有 Turn 事实
- **AND** 后续发送 SHALL 等待当前目录准入满足，不自动替换模型或 Agent

#### Scenario: 未配置与局部失败分开

- **WHEN** 未配置 Agent，或一个已配置 Agent 初始化失败而另一个 Agent 已就绪
- **THEN** 系统 SHALL 仅对真实未配置事实提供去配置指引；初始化失败 SHALL 提供到对应 Agent 的 Settings 入口
- **AND** 新 Draft SHALL 仍能选择就绪 Agent 并按既有准入发送，已有 Session SHALL 保留自身绑定
