## ADDED Requirements

### Requirement: MCP 以正常结果解释已观察的 Git 材料变化

MCP SHALL 使用 Git owner 已分类的材料变化以及所属操作已比较的精确材料事实。已证明的材料变化 SHALL 返回 isError=false、可识别的 basisChanged 和操作所需的下一步，且 SHALL NOT 建立故障身份。Git 查询、读取、权限、I/O、回执写入、清理或无法确认效果的失败 SHALL 保留原故障证据。Definition 已经绑定的不可变提交由原准备请求规则负责。

#### Scenario: 返工现场变化时继续读取其他上下文

- **WHEN** 单项或批量上下文组装期间 Git 发现返工工作区材料变化
- **THEN** 工具 SHALL 保留可读目录和符合精确版本的其他正文，并提供工作区材料已变化及如何重新观察的提示
- **AND** 当前精确工作区观察 SHALL 标明暂不可用，历史结论 SHALL 保留原材料身份；工作区稳定后的再次读取 SHALL 能提供新观察

#### Scenario: 依赖当前材料的 MCP 操作报告变化并保留结果边界

- **WHEN** Evidence 提交或绑定、独立 Review 提交、Candidate 校验准备、Preview Capture 或 Ready 确认所需材料已变化
- **THEN** Agent SHALL 获得具体状态和适用的重新读取、重新采集或重新校验指引；Ready SHALL 沿用 continue 结算和查询规则
- **AND** 未通过一致性核对的材料 SHALL 不产生新的成功 Evidence、Review、Capture 或 Ready 结论，已成立事实 SHALL 保留其原身份

#### Scenario: Candidate Gate 运行期间材料变化

- **WHEN** Candidate Gate 已开始运行，结算时确认验证材料已变化
- **THEN** Host SHALL 保留取消的 Action 回执，不记录验证通过
- **AND** MCP SHALL 返回正常结果，在主消息中说明材料变化与如何重新验证，同时保留原 Action 回执及其 basisChanged 结果

#### Scenario: Git 变化伴随真实失败

- **WHEN** 工作区不可读取、Git 执行失败，或已观察材料变化后又发生清理、回执或其他必需处理失败
- **THEN** 系统 SHALL 保留所属异常诊断和已有材料事实，SHALL NOT 返回普通材料变化结果
