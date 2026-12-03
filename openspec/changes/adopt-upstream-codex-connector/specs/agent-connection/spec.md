## ADDED Requirements

### Requirement: 受管 Codex 使用验证过的上游原包

Host SHALL 通过既有受管 Connector 目录取得经验证的 Codex 和 Claude Code 上游原包。目录 SHALL 固定实际包身份、版本与完整性；实际后端、协议和能力仍经既有初始化验证。Codex 首个候选 SHALL 为 `@agentclientprotocol/codex-acp@2.6.0`。替换完成后 Codex SHALL 只有一个有效受管包身份。

#### Scenario: Codex 精确原包连接所选后端

- **WHEN** 验收首版 Codex 候选
- **THEN** 系统 SHALL 验证实际 npm 制品与运行时身份，并分别记录 Codex CLI 和 Codex App 后端的连接结果
- **AND** 系统 SHALL 保留实际后端、权限模式、调用身份与观测范围

#### Scenario: MCP 审批维持原生语义

- **WHEN** Codex 发起有效 MCP 审批请求，且当前 Turn 的审批规则要求 Human 决定
- **THEN** 验收 SHALL 证明 Human 的原生决定发生在工具执行前；Host SHALL 按原 Session 和工具调用 ID 处理 ACP 请求，结合该调用已收到的更新呈现工具、实际操作及 Provider 提供的选项
- **AND** 无法确认请求归属或所需操作信息时，Host SHALL 拒绝提交允许决定；验收 SHALL 验证拒绝后无执行、允许后执行一次及实际终态

#### Scenario: 已发布 Reviewer 工具沿用本轮审批规则

- **WHEN** Reviewer 调用当前 TurnSurface 已发布的 `sdable_submit_evidence_review`，且 Codex 为该调用发出可精确关联的审批请求
- **THEN** Host SHALL 依据 `agent-tool-access` Current 的「Reviewer 调用已发布的正式结果工具」使用原请求的单次允许选项，并记录决定来自当前 TurnSurface
- **AND** 该调用 SHALL 继续经过原 Review 绑定、Turn 状态与结果校验；当前发布面之外的 Reviewer 请求 SHALL 按既有规则拒绝

#### Scenario: 原生策略直接允许的 MCP 调用仍经过 Sdable 准入

- **WHEN** Provider 按所选模式的原生策略直接调用 Sdable MCP 工具
- **THEN** Host/Core SHALL 按既有 Session、角色、范围和治理事实决定是否接纳，有效调用按其实际结果结算，越界调用不得产生业务写入
- **AND** Host SHALL 区分原生策略允许、Host 依据 TurnSurface 响应、Human 原生决定和 Sdable 准入结果；验收 SHALL 在真实工具上分别记录实际分支与执行效果
- **AND** 恢复 SHALL NOT 重放已结束或结果未知的调用

#### Scenario: 原会话经新进程恢复

- **WHEN** 原 Provider Session 已存在且 ACP 进程重启
- **THEN** Host SHALL 在既有工作区通过已协商的能力恢复同一 Provider Session，后续明确发送继续沿用该身份
- **AND** 恢复失败 SHALL 保留原绑定和诊断，不生成替代 Session 或重放未决输入
