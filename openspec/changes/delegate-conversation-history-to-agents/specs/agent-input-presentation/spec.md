## MODIFIED Requirements

### Requirement: Composer 提交按 Turn 接纳边界清空与恢复

Renderer SHALL 在 Human 提交时保留当前 Composer 的精确 Markdown 草稿，并立即清空文本；清空动作 SHALL NOT 等待 Provider 或完整 Turn 结算。只有当同一 canonical Turn ID 能证明未被 Core 接纳时，Composer 才可恢复该精确草稿。已接纳但执行失败或 outcome unknown 的 Turn SHALL NOT 恢复草稿。Composer 的附件 SHALL 继续由 assistant-ui Composer/runtime 与其 Attachment Adapter 持有，恢复 SHALL 通过同一 runtime 完成，SHALL NOT 建立第二个附件状态源。

#### Scenario: Human 提交后 Composer 立即清空

- **WHEN** Human 提交一个包含 Markdown 文本或附件的 Composer
- **THEN** Composer SHALL 在等待发送请求或 Agent 响应期间保持空文本
- **AND** Host SHALL 使用提交前的精确文本作为该 Turn 的输入，不得以 UI 归一化后的文本替代

#### Scenario: Turn admission 失败恢复精确草稿

- **WHEN** 发送请求在 canonical Turn claim 持久化前失败，且当前 Composer 仍属于该提交、没有更新的文本或附件
- **THEN** Composer SHALL 恢复提交前完整 Markdown 草稿，包括空白、换行和列表结构
- **AND** assistant-ui SHALL 在同一 Composer runtime 中恢复本次提交的附件

#### Scenario: 已接纳的执行失败不恢复草稿

- **WHEN** canonical Turn 已持久化但 Provider execution 失败，或 dispatch 后 outcome 为 unknown
- **THEN** Composer SHALL 保持清空状态
- **AND** Core SHALL 独立保留该 Turn 的失败或不确定性诊断，供 Human 明确重试；正文仅在实际可恢复时显示

#### Scenario: 较新的输入或 Session 使旧提交回调失效

- **WHEN** Human 在提交后输入新文本、增删附件，或一个新 Session 使 Composer identity/key 发生变化
- **THEN** 旧提交的异步回调 SHALL NOT 清空、恢复或覆盖较新的 Composer 状态
- **AND** 新 Session SHALL 以自己的 Composer identity 接收后续输入

#### Scenario: 普通运行状态更新不阻止失败恢复

- **WHEN** 提交后仅发生发送状态、运行状态或模型投影更新，Human 未修改文本或附件且未切换 Composer
- **THEN** 明确的 admission 失败 SHALL 仍恢复精确草稿与附件
- **AND** 恢复资格 SHALL NOT 依赖 runtime 通知次数
