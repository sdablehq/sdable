## MODIFIED Requirements

### Requirement: Agent catalog 通过最全面官方接口逐维映射

系统 SHALL 让每个 Agent Provider 使用当前认证身份、运行时版本和连接配置边界内最全面的官方读取接口，并将明确声明的模型、推理强度与速度分别映射到统一 catalog。任一维度未被结构化声明时，Host SHALL 保持上游模型标识原样且不推断该维度；该维度缺失 SHALL NOT 清除同一模型已明确声明的其他能力。Provider 返回的扁平 preset 或模型 slug MAY 作为不可分解的模型标识进入选择框，但 SHALL NOT 仅按名称后缀拆分为模型能力。

Cursor Provider SHALL 在模型菜单按需读取官方模型列表，并在用户选定模型时通过参数化 ACP 会话取得该模型的原生参数。Settings 与 Composer 复用同一映射，保留原生值、类型与配置项身份。

#### Scenario: Cursor 只将速度编码在模型标识中

- **WHEN** Cursor 的官方 catalog 返回不可分解的模型标识，同时为该条目明确声明可选推理强度但未独立声明速度
- **THEN** 系统 SHALL 保留 Cursor 完整模型 ID 和已声明推理强度，不从后缀推断速度。

#### Scenario: OpenCode 返回结构化 variants

- **WHEN** OpenCode 的最全面官方 catalog 为模型返回结构化 variants 或 Provider options
- **THEN** Host SHALL 只把其中明确声明且存在执行路径的推理强度或速度映射到对应能力
- **AND** 未知 variant SHALL 保持 Provider preset 语义，SHALL NOT 因名称相似而被推断为能力值

#### Scenario: catalog 没有声明附加能力

- **WHEN** Agent 的最全面官方读取接口只返回模型标识
- **THEN** 系统 SHALL 只有模型 ID 时仍可选择，未声明维度保持缺失。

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