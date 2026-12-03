## MODIFIED Requirements

### Requirement: Steering 可用性按实际连接的协商契约确定

系统 SHALL 从 Agent 首次成功初始化后的进程内固定能力清单读取 Steering 支持结论。连接器 SHALL 对实际后端和安全空闲契约负责。Host SHALL 从现有连接、活动 Turn 和队列事实投影当前可用性，并在认领和投递时保护实际操作边界。可用性投影 SHALL NOT 被当作授权，当前对端无法履行既有契约时 SHALL 报告失败。

聊天区 SHALL 读取 Host 能力投影，不按 Agent 名称推断支持。

#### Scenario: 缓存能力随连接与 Turn 更新

- **WHEN** 连接协商完成、活动 Turn 开始或结束、Steering 进入在途或 Uncertain，或连接失效
- **THEN** Session/conversation 的 Steering 可用性 SHALL 只依据 Host 投影更新；Agent 支持结论 SHALL 不随这些事件改变；SHALL NOT 以 Agent 名称、历史成功或客户端版本猜测
- **AND** 缓存更新 SHALL NOT 改写已经提交的输入、Steering 结果或历史位置

#### Scenario: 内置 Agent 的显式 Steer 接入

- **WHEN** Sdable 定义一个可会话的内置 Agent
- **THEN** 其集成定义 SHALL 显式声明已验证的安全空闲 Steer 契约或未验证状态，缺少声明 SHALL 使构建或契约验证失败
- **AND** Claude、Codex、OpenCode、Cursor SHALL 分别经过该声明与运行时 ACP 协商；仅 Agent 名称或产品支持列表 SHALL NOT 使 Steer 可用，未验证的连接 SHALL 继续仅能 Queue

#### Scenario: 不支持或当前不可引导

- **WHEN** Agent 首次初始化未确认引导能力，或没有真实运行中的 Turn，或当前 Turn 为 review/compact，或存在尚未厘清的 Steering / Uncertain 输入
- **THEN** 发送路径 SHALL 使用普通队列回退，UI SHALL NOT 显示 Queue/Steer 模式选择或要求独立的“调整方向”操作
- **AND** Host SHALL 独立拒绝无效 Steering 调用；缓存与 UI 状态 SHALL 反映真实回退结果

#### Scenario: 派生连接器以实际身份协商安全引导

- **WHEN** 有已验证安全空闲契约的受管 Connector 初始化并声明 Steering
- **THEN** Host SHALL 校验实际安装包身份、版本、完整性及初始化声明，`agentInfo` SHALL 与实际启动制品一致；历史验证记录只表达覆盖范围
- **AND** Codex SHALL 在实际启动的 2.6.0 原包声明支持时使用其已验证的请求级安全空闲选项；缺少相符连接身份、版本或声明时 SHALL 进入普通队列

#### Scenario: 安全空闲扩展保留上游 Steering 默认行为

- **WHEN** 当前受管 Codex 原包通过协商，活动 Turn 在请求送达前结束或仍可引导
- **THEN** Host SHALL 在同一连接发送上游 `_session/steering`，并使用 `_meta.steering.idleBehavior = promptRequired`；原包 SHALL 在活动 Turn 存在时返回 injected，在空闲时返回 promptRequired 且不自行开始新轮次

#### Scenario: Codex 按实际后端接口声明能力

- **WHEN** 受管 Codex 原包初始化选定的 CLI 或 App 后端
- **THEN** Host SHALL 使用本次 ACP 初始化与已验证的接入能力；后端的 schema 或历史验证记录 SHALL NOT 授权当前 Codex 的 Steering

#### Scenario: 后端探测失败时保留普通队列

- **WHEN** 当前 Codex ACP 已就绪且没有已验证的安全空闲契约
- **THEN** Host 与 UI SHALL 投影 Steering 不可用，普通输入 SHALL 继续经过既有队列
- **AND** 系统 SHALL 不发送试探性业务消息、自动升级或以客户端版本猜测支持

#### Scenario: 新契约只经新初始化生效

- **WHEN** Human 更新具有已验证 Steering 接入的 Connector
- **THEN** 新安装 SHALL 继续遵循既有制品校验、在途占用和显式维护边界，并只在新 ACP 初始化确认能力后授权 Steering
- **AND** 旧连接的能力与未决消息 SHALL 不从新安装事实改写；既有 Uncertain 和 Suspended 消息 SHALL 继续遵守各自的明确恢复规则
