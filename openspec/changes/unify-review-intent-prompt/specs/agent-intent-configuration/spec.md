## MODIFIED Requirements

### Requirement: Prompt 按意图配置且保留 Core 授权语义

系统 SHALL 允许 Human 在 Settings 的同一编辑入口保存或清空 discuss、draft、execute 和 review 各自的用户活动 Prompt。Settings SHALL 只展示该意图的用户文本，不展示内置审查规则或增加规则查看入口。用户 Prompt SHALL NOT 替代 Core 的阶段指令、复核策略、证据标准、权限、工具边界或 Human 确认。系统 SHALL 保留内部 Stage 指令和原有的用户 Stage Prompt 退役语义。

#### Scenario: 保存普通意图 Prompt

- **WHEN** Human 成功保存或清空任一意图的 Prompt
- **THEN** Settings SHALL 回显该意图的保存值，保存失败 SHALL 保留草稿供重试
- **AND** 后续新捕获的 Turn SHALL 使用当时的用户指导，已接纳和已入队的输入 SHALL 保留原快照

#### Scenario: 固定审查规则独立于用户提示

- **WHEN** Host 接纳新的审查 Turn 或接纳已有 reviewer 的新接续输入
- **THEN** 系统 SHALL 注入 Core 的完整审查规则，非空用户指导 SHALL 作为单独标识的补充内容送达 Agent
- **AND** 清空指导 SHALL 保留完整规则；旧的纯规则快照 SHALL 仍按原输入执行。用户指导 SHALL NOT 改变规则身份、冻结材料、结果校验或工具权限

#### Scenario: 尝试修改证明复核 POLICY

- **WHEN** 用户通过自定义提示词要求替换审查规则或免除证据要求
- **THEN** 这段文字 SHALL 只作为用户指导；Core 的 POLICY、资格校验和 Reviewer 权限 SHALL 继续独立生效
- **AND** Review 的模型选择 SHALL 仍可配置并经能力校验
