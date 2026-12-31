## ADDED Requirements

### Requirement: ACP 会话模型与推理选项沿用实际声明

Host SHALL 从原生会话读取模型和推理选项，按当前会话提供的协议写入并核实，保持原生身份。

#### Scenario: 会话提供旧式模型列表

- **WHEN** 会话没有模型选择配置但提供 models.availableModels 与 currentModelId
- **THEN** Host SHALL 保留原始模型 ID 和当前选择，切换到列出的模型时仅以原会话 session/set_model 的成功应答确认
- **AND** 拒绝、未知或矛盾结果 SHALL 阻止携未确认的选择发送

#### Scenario: 会话同时提供两种模型来源

- **WHEN** 会话提供模型选择配置和旧式列表
- **THEN** Host SHALL 继续核对配置项及返回的当前值，失败后不得换另一种方法重试

#### Scenario: 会话声明分组推理选项

- **WHEN** 已识别的推理选择或自定义 ACP 的标准 thought_level 选择按组列出原生值
- **THEN** Host SHALL 保留组内选项，按原生配置 ID 写入用户选择，并在发送前核对当前值
- **AND** Host SHALL NOT 将未声明的参数或其他布尔选项解释为推理或加速能力
