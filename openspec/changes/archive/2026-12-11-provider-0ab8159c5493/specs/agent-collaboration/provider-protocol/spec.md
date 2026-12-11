## MODIFIED Requirements

### Requirement: Provider 能力矩阵显式化且方言解析归属 Provider

已初始化的协议连接 SHALL 提供可查询的 supported、unsupported(reason)、unknown 与 failed 能力事实。适配器解释 Provider 方言，公共 Session 和工具消费归一化结果。适用性不得仅由品牌推得。私有回执的适用范围和含义 SHALL 由所属适配器依据该连接的契约解释。不同连接器使用相同字段时，各家分别提供本次操作成立的依据。原生等待、放行与收尾归拥有该操作的适配器；公共结算只依赖原输入的归属、投递结果与可回放位置。

#### Scenario: 初始化后能力矩阵可查询

- **WHEN** 一个 Provider 连接完成 ACP 初始化和能力协商
- **THEN** 系统 SHALL 提供协商与当前适用契约的矩阵并区分四种状态；支持状态与本 Turn 当下可用性分别记录。

#### Scenario: 单 Provider 能力不要求其他 Provider 补齐

- **WHEN** 某一能力仅由单个 Provider 适配器实现且其他 Provider 已证实不支持
- **THEN** 该单 Provider 实现 SHALL 被视为有效能力，其他 Provider SHALL 保留 `unsupported(reason)` 或 `unknown`
- **AND** 其他已成立能力 SHALL 继续可用，SHALL NOT 要求不支持的 Provider 伪造实现或返回占位数据

#### Scenario: 不支持或未知不伪造事实

- **WHEN** 聊天用时、完成时刻、消息阶段、elicitation、MCP 身份或其他可选事实对应的能力为 `unsupported` 或 `unknown`
- **THEN** 系统 SHALL 缺失能力不产生估算的原生事实；消费方保留缺失或未知。

#### Scenario: Provider 方言只在适配器解释

- **WHEN** Provider 发送私有原生事实、MCP 调用/授权标记、工具命名、elicitation 或空闲关闭信号
- **THEN** 只有所属 Provider 适配器 SHALL 解释该方言并映射为公共契约
- **AND** 中央逻辑 SHALL 消费归一化事实；新增或移除 Provider 时 SHALL NOT 需要修改中央 Provider 名称分支

#### Scenario: 未知不被当作不支持

- **WHEN** 某能力尚无实际声明、实现或探测证据
- **THEN** 系统 SHALL 明确不支持和未能确认分别返回，未知不是永久禁用或授权依据。

#### Scenario: 安装声明与目标声明不一致

- **WHEN** 当前安装的连接器声明缺少 Host 已实现的某项能力，而仓库目标连接器声明包含该能力
- **THEN** 系统 SHALL 将差异记录为连接器交付/升级事实，并保留当前连接的真实能力状态
- **AND** SHALL NOT 因 Provider 名称、历史成功或目标声明而宣称该能力已支持，也 SHALL NOT 将其解释为 Provider 永久不支持

#### Scenario: 两家连接器返回同形的私有回执

- **WHEN** 两家连接器使用同名私有字段，只有其中一家对本次操作协商了该字段的消费确认语义
- **THEN** 只有该家的适配器 SHALL 在核对原操作归属后据此报告已消费；另一家的同形字段不能据此结算输入
- **AND** Host SHALL 按各自适配器报告的事实处理原输入，消费未知时保留原身份与诊断