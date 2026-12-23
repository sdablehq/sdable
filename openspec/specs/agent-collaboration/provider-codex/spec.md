# agent-collaboration/provider-codex Specification

## Purpose

TBD - created by archiving change sdable-provider-acp-e24a1439ef6f. Update Purpose after archive.

## Requirements

### Requirement: 受管 Codex 按实际制品和后端协商安全引导

Codex 适配器 SHALL 根据实际制品、初始化结果与后端契约解释原生回执，向 Host 报告本连接的资格和原操作的结果。

#### Scenario: 派生连接器以实际身份协商安全引导

- **WHEN** 有已验证安全空闲契约的受管 Connector 初始化并声明 Steering
- **THEN** 系统 SHALL 核对实际包身份、版本、完整性、初始化声明及 agentInfo，Codex 2.6.0 原包须匹配；不符只入队。

#### Scenario: 安全空闲扩展保留上游 Steering 默认行为

- **WHEN** 当前受管 Codex 原包通过协商，活动 Turn 在请求送达前结束或仍可引导
- **THEN** 系统 SHALL 在有效 Codex 原连接使用 _session/steering 与 _meta.steering.idleBehavior=promptRequired；活动注入时记录 injected，空闲返回 promptRequired，不自行启动。

#### Scenario: Codex 按实际后端接口声明能力

- **WHEN** 受管 Codex 原包初始化选定的 CLI 或 App 后端
- **THEN** 系统 SHALL CLI/App 能力取实际初始化和验证过的接入，不因后端 schema 或历史记录推定。

#### Scenario: 后端探测失败时保留普通队列

- **WHEN** 当前 Codex ACP 已就绪且没有已验证的安全空闲契约
- **THEN** 系统 SHALL 无安全契约时保留普通队列，不发探测性业务消息、不自动升级或按版本猜测。

### Requirement: Codex 用户历史中的内嵌图片标记原位映射为 ACP 图片

Codex Provider SHALL 将同一用户消息回放正文中每个完整且携带可解码内嵌图片数据的 `[@image](...)` 转为标准 ACP image，保留图片的 MIME、数据、原始相对位置以及标记外文字。普通用户手写的有效标记适用同一规则。

#### Scenario: 单独、行内或多个标记
- **WHEN** Codex 用户正文只有一个有效标记，或正文在 A、B 之间及末尾含有有效标记
- **THEN** 共享层 SHALL 在同一用户消息中分别收到一个 ACP image，或按源顺序收到 A、image、B、image；每个有效标记只生成一张图。

#### Scenario: 无效标记与有效图片共存
- **WHEN** 正文包含无效标记、空目标、仅外部地址或本地路径，同时含有另一个有效标记或原生图片
- **THEN** Codex Provider SHALL 保留无法转换的原文，其他图片继续按其位置返回；转换不触发读取外部地址或本地文件。

### Requirement: codex 的原生权限映射

所属适配器 SHALL 保留本家模式语义。

#### Scenario: 应用与核实所选权限

- **WHEN** 新建或恢复会话准备发送
- **THEN** 常规权限使用 agent，只有显式 fullAccess 才可提升。使用 config option 时 SHALL 核对 currentValue；使用原生模式切换时，须已声明并由原操作确认成功。

### Requirement: Codex 保留沙箱并关联当前工具审批

Codex 适配器 SHALL 按原生审批来源配对原工具和目标 Turn。

#### Scenario: Codex Reviewer keeps native policy

- **WHEN** a Codex Evidence Review Turn starts
- **THEN** Host SHALL apply the verified native approval and sandbox configuration and correlate the MCP approval to the exact published call
- **AND** the historical mode ID SHALL NOT be presented as a filesystem read-only proof

### Requirement: Codex 原包使用已声明的完整回放

Codex 适配器 SHALL 以原生绑定执行已协商的历史读取。

#### Scenario: Codex 原生分页与精确 Turn 阅读

- **WHEN** Human 请求对首版 Codex 原包使用原生分页或精确 Turn 阅读
- **THEN** Host SHALL 以当前连接能力报告该范围不可用；完整回放 SHALL 作为独立读取模式，SHALL NOT 被用于伪造本次原生分页或精确读取成功

#### Scenario: Codex 原包明确完整回放

- **WHEN** Human 打开原 Codex Session 且当前连接声明标准历史读取
- **THEN** 系统 SHALL 在原 ID 上执行 `session/load`，验证后发布内存快照，并提供有界展示
- **AND** 回放不发送 Prompt 或执行工具，失败保留有效内容；普通回放不授权精确 Turn 读取

### Requirement: codex 的输入上下文编码

适配器 SHALL 保留原提交的用户正文与附加上下文边界。

#### Scenario: 提交带原生上下文的输入

- **WHEN** 原输入及适用指令已获准交付
- **THEN** 使用已验证的原生指令与钩子。首条指令仅附加一次，分别核对钩子放行与后续输入的消费。用户正文与额外材料 SHALL 可分别核对。

### Requirement: codex 的内部重试证据

适配器 SHALL 分别解释已验证运行版本的过程通知与最终响应。

#### Scenario: 重试尚在进行或已收到最终响应

- **WHEN** 本家契约能关联消息与原操作
- **THEN** 适配器 SHALL 区分重试中、恢复和最终失败，保留原始原因；证据不足时保留未知。

### Requirement: codex 的受管连接器制品

受管接入 SHALL 使用目录登记的上游 ACP 原包。

#### Scenario: 校验受管原包

- **WHEN** 安装或显式升级本家受管连接器
- **THEN** 仅接受 @agentclientprotocol/codex-acp，目录 SHALL 给出精确版本和完整性。

### Requirement: Codex App 从包声明解析入口

适配器 SHALL 使用所选 App 的声明，不跟随链接接受包外目标。

#### Scenario: Codex App 声明入口由显式检测确认

- **WHEN** Human 在 Settings 检测 codex-app，系统应用登记、受支持包声明和唯一入口可用
- **THEN** Host SHALL 保存该入口和实际身份探测结果，后续连接直接消费它
- **AND** 应用或包目录移动后的重新发现 SHALL 只在下一次显式检测执行，不要求用户填写内部路径

### Requirement: codex 的发现来源与设置动作

适配器 SHALL 交付实际来源和可执行动作，供 Settings 投影。

#### Scenario: 读取本家配置

- **WHEN** 设置页请求当前入口和可用操作
- **THEN** 本家 SHALL 按登记来源提供结果。分别检测 CLI 与 App。

### Requirement: Codex service tier 按实际目录映射

可执行的速度选项 SHALL 取自所选模型声明。

#### Scenario: Human 为下一 Codex Turn 选择快速速度

- **WHEN** 所选 Codex 模型的已验证 catalog 声明 Fast service tier，且 Human 在首个 Turn 前选择 Fast
- **THEN** Agent Input SHALL 保留该选择，发送时创建的 Turn SHALL 持久化该 service tier
- **AND** Provider SHALL 只从该 Turn 快照写入对应的受支持配置，后续 Turn SHALL 分别复制各自创建时的 Agent Input 配置

### Requirement: Codex 原生结构化交互保留工具归属

适配器 SHALL 向 Host 传递已协商请求及原工具身份。

#### Scenario: Codex 原生结构化提问

- **WHEN** 已验证的 Codex 连接器以协商的 ACP elicitation 请求结构化回答并提供来源工具身份
- **THEN** 系统 SHALL 有真实协商和原请求时将有效选择、拒绝或取消一次回送原生请求；无效输入可更正，过期不重放，无自动答案或新增 Human Turn。
