## MODIFIED Requirements

### Requirement: 已绑定对话按新 Turn 快照应用受支持的模型配置

Host SHALL 在前一 Turn 结算后、下一 Prompt 前对照本 Turn 快照应用并核实当前 Provider 已接通的配置。仅热切模型、推理或速度时复用可用连接与原 Session。拒绝、超时、部分成功或确认不符时阻止 Prompt，返回原失败并保留原对话。Human 明确重试才重新配置；不得使用旧模型、重放消息或据其他 Provider 推定支持。原生历史归原 Provider，按 session-history 的绑定读取。

适配器 SHALL 根据目标会话的有效配置确认本次所需值。Host 以本次确认决定派发；目录可见或写请求已送达只按各自阶段记录。

#### Scenario: 已有对话切换模型并继续交流

- **WHEN** 所选 Agent 已有完成的 Turn，当前连接可用，且 Human 选择该运行时声明支持的另一模型并发送下一条消息
- **THEN** 下一 Turn SHALL 使用新模型及归一化后的附加能力
- **AND** Sdable Session 与 Provider Session 身份 SHALL 保持不变
- **AND** Agent SHALL 能继续使用原对话中仍可用的上下文
- **AND** Host SHALL NOT 仅因模型变化重建连接或重载历史
- **AND** 再次切回先前模型 SHALL 遵循同一规则

#### Scenario: 已有对话只调整推理强度或速度

- **WHEN** Human 在已有对话中只修改该模型支持的推理强度或 service tier 并发送下一条消息
- **THEN** 下一 Turn SHALL 在原可用连接与原 Provider Session 上使用该 Turn 的完整配置
- **AND** 返回默认选项 SHALL 使用该 Provider 为目标模型声明的默认语义
- **AND** 参数缺省 SHALL NOT 导致上一 Turn 的显式配置继续残留

#### Scenario: 会话配置失败后显式重试

- **WHEN** 新 Turn 的配置被拒绝、确认值不符、部分成功或在 Prompt 发出前响应中断
- **THEN** Host SHALL 记录该 Turn 的配置失败并阻止该 Prompt
- **AND** 原对话身份与已有历史 SHALL 保留
- **AND** Host SHALL 返回真实失败原因及未生效的配置结果
- **AND** Human 明确再次发送后，Host SHALL 重新核对新 Turn 的完整配置再发送
- **AND** 失败后的缓存 SHALL NOT 被当作配置已生效的证明

#### Scenario: 当前运行时不支持所选模型切换

- **WHEN** 已有对话准备发送新模型请求，但当前 Provider 没有声明所需模型配置能力或不再接受该模型
- **THEN** Host SHALL 在 Prompt 发出前拒绝请求并说明缺失或拒绝的能力
- **AND** 原对话身份、历史与 Human 选择 SHALL 保留
- **AND** Host SHALL NOT 改用默认模型、另一个 Agent 或替代对话继续发送

#### Scenario: 原连接失效后恢复原对话

- **WHEN** 已有对话的原连接确实失效，Human 明确发送模型切换请求，且所属 Provider 支持恢复原对话
- **THEN** Host SHALL 按该 Provider 的恢复合约，在原写入者释放后恢复同一 Provider Session
- **AND** Host SHALL 在恢复后完成新 Turn 的配置再发送 Prompt
- **AND** 原有历史与旧失败记录 SHALL 保留
- **AND** Host SHALL NOT 自动重放旧 Prompt

#### Scenario: 模型可选但正式会话仍使用原值

- **WHEN** 目录含模型 M，Human 选定 M，适配器在正式会话应用后取得的有效值仍为 N
- **THEN** Host SHALL 在 prompt 写出前报告配置不符并保留原输入、原会话及可重试选择。

### Requirement: Agent Turn 提交具有稳定且可判冲突的身份

Renderer SHALL 在提交前分配唯一 canonical Turn ID，Host SHALL 在 Provider dispatch 前将该 ID、精确输入指纹、Human intent 与 Turn claim 原子持久化。Provider 与界面 SHALL NOT 创建可竞争的提交身份或自动重放 outcome unknown 的 Turn。

#### Scenario: IPC 响应丢失后重试同一提交

- **WHEN** 一个 Turn 已持久结算，但 Renderer 未收到响应并以相同 Turn ID 与相同输入再次提交
- **THEN** Core SHALL 返回原 Session、Turn、治理锚点及已建立的执行结果，不重复派发。可视材料按 Provider 或同身份进程缓存的实际可用性读取。

#### Scenario: Turn ID 被不同输入复用

- **WHEN** 一个请求使用已存在 Turn ID 但 Session 或精确输入指纹不同
- **THEN** Core SHALL 明确拒绝该冲突
- **AND** SHALL NOT 修改既有 Turn、Transcript 或 Provider 状态

#### Scenario: 相同 Turn 仍在执行

- **WHEN** 一个匹配既有非终态 Turn 的重复请求到达
- **THEN** Host SHALL 报告该 Turn 仍在进行并保持原执行句柄
- **AND** SHALL NOT 建立第二个活跃 Turn 或第二次 Provider dispatch

#### Scenario: Human 显式重试 unknown Turn

- **WHEN** Human 在看到 post-dispatch unknown outcome 后选择重试
- **THEN** Host SHALL 以新提交身份开始新执行，保留原 unknown Turn 与治理锚点。本地可见消息独立保留，旧版缺失内容按原绑定补齐。

### Requirement: 未决输入的保留与结清

Core SHALL 保留继续或重试所需的未决输入和精确交付身份，在交付得到确认后清理已结清的待交付材料。

#### Scenario: 未决输入保留而已知交付清理

- **WHEN** 消息尚未提交、正在派发、正在引导或投递结果未知
- **THEN** Core SHALL 保留精确待交付内容、身份和原提交指纹
- **AND** 明确结清或移除后 SHALL 清理待投递副本，已发布的可见消息与原图独立保留，保留足以判重与判冲突的身份和摘要；未知结果 SHALL NOT 自动重放
