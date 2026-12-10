# agent-collaboration/provider-cursor Specification

## Purpose

TBD - created by archiving change sdable-provider-acp-e24a1439ef6f. Update Purpose after archive.

## Requirements

### Requirement: Cursor 档位读取复用或释放所属原生会话

Cursor 适配器 SHALL 在原生会话内取得所选模型档位，按 Host 提供的草稿或单次查询作用域交接或关闭会话。

#### Scenario: Composer 草稿复用已准备的 Cursor 会话
- **WHEN** Human 在 Composer 为草稿选定 Cursor 模型
- **THEN** Host SHALL 为该草稿准备原生会话并读取所选模型档位；同一草稿改选 Cursor 模型时复用会话。首发接纳后，同一原生会话 SHALL 交给正式对话并用于发送。
- **AND** 放弃草稿、切换 Agent 或关闭项目时，Host SHALL 收束该草稿尚持有的连接。

#### Scenario: Settings 读取 Cursor 档位后释放资源
- **WHEN** Human 在 Settings 的 Agent 意图中选定 Cursor 模型
- **THEN** Host SHALL 在临时会话读取该模型的档位，读取结束即关闭并回收该连接。Settings 以返回的选项完成选择并保存偏好；其后该意图的真实发送使用正式会话确认和应用已保存的值。

#### Scenario: 应用退出时收束 Cursor 档位选择所用连接
- **WHEN** 在 Composer 或 Settings 档位加载中或加载完成后正常退出 App
- **THEN** Host SHALL 从进程创建时起跟踪对应资源，包括尚待 session/new 响应的连接；退出时由当前持有方完成原生会话的协商关闭以及连接和进程回收，App 完成正常退出。

### Requirement: Cursor 目录与会话档位映射

Cursor Provider SHALL 在模型菜单按需读取官方模型列表，并在用户选定模型时通过参数化 ACP 会话取得该模型的原生参数。Settings 与 Composer 复用同一映射，保留原生值、类型与配置项身份。

#### Scenario: Cursor 只将速度编码在模型标识中

- **WHEN** Cursor 的官方 catalog 返回不可分解的模型标识，同时为该条目明确声明可选推理强度但未独立声明速度
- **THEN** 系统 SHALL 保留 Cursor 完整模型 ID 和已声明推理强度，不从后缀推断速度。

#### Scenario: 首条消息前选择 Cursor 模型及其档位

- **WHEN** Human 在 Composer 或 Settings 中打开 Cursor 模型菜单，再选定一个模型
- **THEN** Host SHALL 按上游列表展示模型；选定后展示该模型在 ACP 配置中声明且已接通的推理与速度选项，切换模型后更新档位。
- **AND** 当运行时只提供扁平 ACP 选项时，Host SHALL 原样提供这些值及其已声明的维度。

#### Scenario: Cursor 切换模型后确认依赖参数

- **WHEN** 下一 Turn 的快照选择了不同的 Cursor 模型及档位
- **THEN** Host SHALL 先应用目标模型，从返回的完整配置读取目标模型的参数项，再按其原生值应用所选档位；模型和档位的 currentValue 均与快照一致后才发送 Prompt。
- **AND** 收到 config_option_update 后，Host SHALL 以该会话的新配置核对后续发送。

#### Scenario: 目录中的选择在正式 Cursor 会话中失效

- **WHEN** 正式会话缺少所选值，或设置后的 currentValue 与请求不符
- **THEN** Host SHALL 在 Prompt 前返回原配置错误并保留输入；Human 重新选择并发送后，Host SHALL 根据该会话的最新配置确认并继续。

### Requirement: cursor 的原生权限映射

所属适配器 SHALL 保留本家模式语义。

#### Scenario: 应用与核实所选权限

- **WHEN** 新建或恢复会话准备发送
- **THEN** 受支持意图使用 agent；缺少原生自动 reviewer 时，启动或派发前拒绝 approveForMe。使用 config option 时 SHALL 核对 currentValue；使用原生模式切换时，须已声明并由原操作确认成功。

### Requirement: Cursor 回放分离用户正文与附加块

Cursor 适配器 SHALL 在解码时恢复原提交的可见内容与有序附件。

#### Scenario: 回放 Cursor 附加块与用户同名标签
- **WHEN** Cursor 返回拆块或合并的用户消息，用户正文也可含 `<sdable>` 字样
- **THEN** Cursor Provider SHALL 根据对应提交及正文边界，仅移除 Sdable 自己发送的附加块和块间分隔，保留用户原文、换行和附件。界面只消费还原后的可见消息。

### Requirement: cursor 的输入上下文编码

适配器 SHALL 保留原提交的用户正文与附加上下文边界。

#### Scenario: 提交带原生上下文的输入

- **WHEN** 原输入及适用指令已获准交付
- **THEN** 在同一 prompt 中附独立的 <sdable> 文本块。用户正文与额外材料 SHALL 可分别核对。

### Requirement: cursor 的发现来源与设置动作

适配器 SHALL 交付实际来源和可执行动作，供 Settings 投影。

#### Scenario: 读取本家配置

- **WHEN** 设置页请求当前入口和可用操作
- **THEN** 本家 SHALL 按登记来源提供结果。App 和 CLI 标签归同一个检测动作；认证为账户登录。
