## REMOVED Requirements

### Requirement: 连接层以 ACP 为唯一协议并按协商结果启用能力
**Reason**: ACP 协商按实际 ACP 路径适用。
**Migration**: 场景并入「ACP 接入按本连接协商结果启用能力」。

### Requirement: 本地 Agent 接入统一 ACP Host 并按协议协商能力
**Reason**: Host 同时持有 SDK 执行绑定。
**Migration**: 场景并入「本地 Agent 按执行绑定选择正式接入路径」。

## ADDED Requirements

### Requirement: ACP 接入按本连接协商结果启用能力

Host SHALL 在已实现的 ACP 版本和实际初始化契约内接受声明。声明与运行可用性各按其来源解释。

#### Scenario: 协商出可用版本

- **WHEN** 客户端与外部 Agent 完成初始化
- **THEN** 系统 SHALL 记录实际协商版本与声明来源，仅启用适用能力。

#### Scenario: 协商失败或没有共同版本

- **WHEN** 初始化失败或双方没有共同版本
- **THEN** 系统 SHALL 失败关闭并保留诊断，不静默降级到未协商的私有路径

#### Scenario: 尚未稳定的协议版本

- **WHEN** 一个仍处于草案状态的协议版本可用
- **THEN** 系统 SHALL 通过显式开关启用，并保持既有稳定版本为默认

#### Scenario: 版本变化但能力契约仍成立

- **WHEN** Host 或客户端版本变化后完成新的 ACP 初始化，实际安装材料有效且对端仍满足适用的 Steering 能力与安全空闲契约
- **THEN** 在已适用的支持范围内，Host SHALL 按协商和安全契约处理 Steering，不因缺少精确版本实测而禁用。实际操作依据当前 Turn 和队列；实际版本与已有验证覆盖分开保留。

#### Scenario: 支持记录不能代替协商

- **WHEN** 目录或历史证据记录了 Steering，但当前连接未声明能力或不满足适用契约
- **THEN** 系统 SHALL 不能以目录或历史成功替代协商；无安全契约时普通消息可排队，不发送 Steering。

#### Scenario: 连接重建使用新的能力结果

- **WHEN** ACP 连接退出、重连，或连接器替换后端进程
- **THEN** 同一次 Host 运行中，同一 adapter 的首次成功初始化清单在同一已提交制品有效期间 SHALL 保持固定；普通重连仍须按当前连接判断活性、协议和操作安全。Host 重启或该 adapter 显式升级并提交不同制品后，首次成功初始化 SHALL 为当前材料重新建立清单。磁盘外部变动不打断既有 Turn，连接替换不重放未确认输入。

#### Scenario: 升级后新能力生效或旧能力撤回

- **WHEN** Host 使用新提交制品建立首个成功的 ACP 连接
- **THEN** 设置页、历史读取、Steering 和原生上下文派发等现有消费者 SHALL 采用新制品实际协商出的适用能力。新增能力可以使用，撤回能力按所属操作契约处理。旧握手晚到 SHALL NOT 覆盖该结果。

#### Scenario: 新连接未能完成握手

- **WHEN** 新制品已提交且首个握手失败
- **THEN** Host SHALL 保留新安装、具体错误和显式重试入口。旧清单及候选记录不能授予能力；成功重试后 SHALL 由新握手建立清单。

#### Scenario: 同一 Host 内升级后恢复原输入

- **WHEN** 原会话因缺少原生上下文通道在派发前保留输入，升级后新握手确认所需通道，Human 显式重试
- **THEN** Host SHALL 在原会话和已接纳输入身份下按现有规则派发一次，由实际 Turn 结算。会话恢复或协商失败 SHALL 保留原事实；已派发且结果未知的输入 SHALL 按既有核对流程处理，禁止因升级自动重发。

#### Scenario: 提交后主动验证与业务准备并发

- **WHEN** 已在运行的 Host 刚提交新制品，同时收到连接或业务准备请求
- **THEN** Host SHALL 立即启动并共享一次针对当前安装的初始化。安装状态、认证状态、协商结果及连接活性分别按真实事实投影。自动验证 SHALL NOT 创建业务 Turn、重发输入或宣称已有会话已经迁移。

### Requirement: 本地 Agent 按执行绑定选择正式接入路径

Host SHALL 按注册的 Provider 实例及接入路径（ACP 或官方 SDK）建立运行绑定，持有运行资源。每次发送、追加、交互回应、取消与恢复 SHALL 核对原会话、原执行及适用能力。Provider 解释本家操作、位置证据和诊断。ACP 路径复用标准编解码与协商，SDK 路径在所属适配器内使用官方客户端及原生执行句柄。

#### Scenario: Provider 支持 Session resume

- **WHEN** 已连接 Agent 在 ACP 初始化时声明 `session/resume` 且持久化 Provider Session 的 Workspace 身份仍匹配
- **THEN** 系统 SHALL 同工作区原绑定声明 resume 且适用时可显式恢复同一 Provider Session；分别报告续聊与历史可回放。

#### Scenario: Provider 不支持 Session resume

- **WHEN** 已连接 Agent 同时缺少 `session/load` 与 `session/resume`，或既有 Provider Session 无法安全恢复
- **THEN** 系统 SHALL 无 load/resume 或无法安全恢复时保留原身份与原因，不新建替代会话、不从本地正文补造、不在重启后续派。

#### Scenario: Provider 请求 Permission

- **WHEN** ACP Provider 在 Turn 中请求文件系统、命令或 Tool Permission
- **THEN** 系统 SHALL 只沿原请求的真实操作、选项和范围回应，验证 Session/Turn/角色与选项；原生批准不改变领域权限，不单凭路径在项目外拒绝正常原生请求。

#### Scenario: Provider 能力不完整

- **WHEN** 一个已发现 Provider 无法证明文本流、结构化 Tool 生命周期、Stop、错误分类、持久化往返和 Session continuation 的完整合约
- **THEN** 系统 SHALL 缺少文本、工具生命周期、Stop、错误、持久化往返或 continuation 证明时仅允许配置/检测，不授予 Chat-capable。

#### Scenario: 协议版本不被支持

- **WHEN** Agent 在初始化时协商出本 Host 未实现的协议版本，或没有返回版本
- **THEN** Host SHALL 失败关闭并报告协商到的版本与支持版本
- **AND** SHALL NOT 使用未协商的私有路径继续连接

#### Scenario: 断开的旧连接收到迟到事实

- **WHEN** 同一 Sdable Session 已绑定新连接，旧连接的对端请求或结果迟到
- **THEN** Host SHALL 保持原连接和原操作的归属，只向有效原请求回应；迟到事实不能结算新操作。

#### Scenario: 同一业务动作在不同运行绑定上执行
- **WHEN** 页面提交同轮输入，实际绑定为一个支持该动作的 ACP 或 SDK 执行
- **THEN** Host SHALL 沿原绑定结算同一认领，根据适配器报告的消费事实和输出位置发布锚点；运行绑定失效时保留原归属与诊断。

## MODIFIED Requirements

### Requirement: Agent 内部重试由所属 Provider 解释

系统 SHALL 通过原执行绑定接收 Agent 内部重试与终止失败事实，由所属 Provider 按实际支持的原生契约解释，再提供给公共会话投影。重试执行、退避与原生恢复 SHALL 继续归 Agent 所有；Host SHALL NOT 为观测而重发 Prompt、切换模型或建立第二连接协议。未获证实的连接保留未知。支持范围 SHALL 区分实际协议、运行版本与验证覆盖。

#### Scenario: 不同 Agent 提供同一类重试事实

- **WHEN** 适用连接明确报告当前轮次内部重试
- **THEN** 所属 Provider SHALL 将其映射为同一公共观测语义，保留源原因及可取得的进度
- **AND** 公共层 SHALL 不解释各家私有字段或控制原生重试策略

#### Scenario: 未提供重试观测

- **WHEN** 当前 Agent 或运行版本没有明确且适用的重试观测契约
- **THEN** 系统 SHALL 没有可验证原生重试观测时，保持该能力未知或无支持，不从静默或普通输出猜测重试或计时。

#### Scenario: 最终响应携带失败事实

- **WHEN** 已支持的 Provider 在最终响应元数据中明确报告当前轮次失败，即使协议停止原因为普通结束
- **THEN** 所属 Provider SHALL 将该明确失败传递给既有结算 owner，保留同一来源诊断
- **AND** 系统 SHALL 不仅凭普通结束字段将其当作成功，也不将有明确终态的失败改写为未知结果