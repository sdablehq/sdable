# agent-collaboration/provider-opencode Specification

## Purpose

TBD - created by archiving change sdable-provider-acp-e24a1439ef6f. Update Purpose after archive.

## Requirements

### Requirement: OpenCode variants 逐维映射

OpenCode 适配器 SHALL 保留服务提供方与原生模型身份，按实际结构映射参数。

#### Scenario: OpenCode 返回结构化 variants

- **WHEN** OpenCode 的最全面官方 catalog 为模型返回结构化 variants 或 Provider options
- **THEN** Host SHALL 只把其中明确声明且存在执行路径的推理强度或速度映射到对应能力
- **AND** 未知 variant SHALL 保持 Provider preset 语义，SHALL NOT 因名称相似而被推断为能力值

### Requirement: OpenCode 按已确认的大版本读取模型与能力

OpenCode v1 SHALL 保留当前 v1 系列的模型读取和能力映射路径。OpenCode v2 SHALL 使用其支持的官方结构化模型读取接口，读取当前运行时、认证及配置范围内的模型，映射明确声明且有执行路径的推理选项及输入模态，并遵守既有逐维能力映射合约。两条路径 SHALL 仅由已确认的大版本确定，不进行失败后跨系列回退，不增加另一套连接协议。

#### Scenario: v1 继续工作

- **WHEN** 已确认 OpenCode 大版本为 1
- **THEN** Host SHALL 使用现有 v1 模型命令和元数据映射，模型标识及已有能力语义 SHALL 保持

#### Scenario: v2 模型与能力完整读取

- **WHEN** 已确认 OpenCode 大版本为 2，官方接口返回模型、数组形式的 variants 和输入模态
- **THEN** Host SHALL 映射原模型身份及明确声明的可执行推理选项和图片输入能力
- **AND** SHALL NOT 运行 v1 专属模型参数，或仅为恢复名称列表而丢弃已声明的能力

#### Scenario: v2 接口失败

- **WHEN** v2 官方模型读取失败或数据不可解析
- **THEN** Host SHALL 报告本次具体失败，SHALL NOT 试跑 v1 命令、切换运行时或发布空目录为成功
- **AND** Human 修复条件后显式刷新 SHALL 可重新取得目录，不重放历史消息

### Requirement: OpenCode 模型选择展示服务提供方

模型目录 SHALL 保留实际来源以及完整模型身份。提供同名选项时不能按显示名称猜测 Provider，保存和发送均沿用实际模型 ID。

#### Scenario: 不同服务提供方提供同名模型

- **WHEN** OpenCode 目录包含不同 provider 的两个同名模型
- **THEN** 系统 SHALL 保留不同 provider 的同名模型及完整 ID，以选中项原始 ID 发送。

#### Scenario: 单一来源及重新打开菜单

- **WHEN** OpenCode 当前选择属于一个已知 provider，且 Human 收起或重新打开模型菜单
- **THEN** 系统 SHALL 重开继续使用保存的完整模型身份，不因显示来源新增一次选择或改写绑定。

#### Scenario: 来源无法确定或目录读取失败

- **WHEN** 现有目录未能提供可确定的模型来源，或目录读取失败
- **THEN** 系统 SHALL 来源未知或无法读取时保留原 ID 与原错误，不猜 provider 或补造目录，也不据此宣称认证成功。

### Requirement: opencode 的原生权限映射

所属适配器 SHALL 保留本家模式语义。

#### Scenario: 应用与核实所选权限

- **WHEN** 新建或恢复会话准备发送
- **THEN** requestApproval 保留当前主 Agent；未声明的意图（含 approveForMe）在启动或派发前拒绝。使用 config option 时 SHALL 核对 currentValue；使用原生模式切换时，须已声明并由原操作确认成功。

### Requirement: opencode 的输入上下文编码

适配器 SHALL 保留原提交的用户正文与附加上下文边界。

#### Scenario: 提交带原生上下文的输入

- **WHEN** 原输入及适用指令已获准交付
- **THEN** 在同一 prompt 中附 assistant-only 文本块。用户正文与额外材料 SHALL 可分别核对。

### Requirement: opencode 的内部重试证据

适配器 SHALL 分别解释已验证运行版本的过程通知与最终响应。

#### Scenario: 重试尚在进行或已收到最终响应

- **WHEN** 本家契约能关联消息与原操作
- **THEN** 适配器 SHALL 区分重试中、恢复和最终失败，保留原始原因；证据不足时保留未知。

### Requirement: OpenCode 从同一入口核对版本和接口分支

适配器 SHALL 按已保存的实际版本选择 v1 或 v2。

#### Scenario: OpenCode 首次显式接入确认版本

- **WHEN** Human 显式发现或接入所选 OpenCode 入口，程序返回可识别的 v1 或 v2 版本
- **THEN** Host SHALL 保存该入口的实际版本及对应大版本，后续接口调用 SHALL 使用该记录
- **AND** 同次接入已获得版本时 SHALL NOT 再运行一次相同探测

#### Scenario: 显式刷新重新确认大版本

- **WHEN** Human 显式刷新 Agent 信息或模型，外部 OpenCode 已从 v1 升级到 v2
- **THEN** Host SHALL 在本次请求内重新确认并保存 OpenCode v2，失效旧运行时的模型目录与进行中的旧发现结果，并使用该版本路径读取新目录
- **AND** 未显式刷新前 SHALL 继续消费保存的版本；旧接口真实失败 SHALL 保留原因并提示显式刷新，SHALL NOT 在失败后自动重新探测或试跑另一系列

#### Scenario: 未知版本或刷新失败

- **WHEN** OpenCode 没有可识别的已保存版本、报告未支持的大版本，或显式版本刷新失败
- **THEN** 需要版本分流的操作 SHALL 返回具体未知、不支持或探测失败原因，并提供显式刷新入口；SHALL NOT 猜测为 OpenCode v1 或 v2
- **AND** 旧记录 SHALL 保留其原观测含义，失败 SHALL NOT 发布为新的成功记录或阻断独立的真实 ACP 连接尝试

### Requirement: opencode 的发现来源与设置动作

适配器 SHALL 交付实际来源和可执行动作，供 Settings 投影。

#### Scenario: 读取本家配置

- **WHEN** 设置页请求当前入口和可用操作
- **THEN** 本家 SHALL 按登记来源提供结果。一个入口检测供版本分流复用；认证入口打开 Provider 配置并复查。

### Requirement: OpenCode 按目标 Turn 的消息切换认定同轮消费

OpenCode 适配器 SHALL 将 injected 解释为接纳。在缺少可关联的直接消费回执时，Sdable SHALL 接受以下推定：同一认领、同一原 Turn 的助手输出首次从当时的 messageId A 切换到 B 时，该输入被认定已由原 Turn 消费，位置为 A 之后、B 之前。推定归 OpenCode 适配器，Host 使用既有投递结果与位置接口。

#### Scenario: 接纳后原 Turn 的助手输出切换消息

- **WHEN** 可引导的原 Turn 接纳一条认领输入且助手输出从 A 切换到不同的 B
- **THEN** 适配器 SHALL 将该输入报告为已消费，并关联 A 与 B 之间的位置。Host SHALL 按原身份发布一次，冷回放依原生顺序呈现。重复分块、相同正文或迟到回包不得产生第二个锚点。

#### Scenario: 原 Turn 结束前只有接纳或同一段输出

- **WHEN** 接纳后尚无有效切换，或原 Turn 停止、结束、断连后其他 Turn 才产生新消息
- **THEN** 适配器 SHALL 保留已知事实并沿用未消费或未知的恢复规则；不能借用另一 Turn 的输出确认原输入，也不能由恢复查询触发重发。已结算输入仍沿原位置回放。
