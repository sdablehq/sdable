## ADDED Requirements

### Requirement: Codex 首版原包使用队列和明确完整回放

Codex 原包 SHALL 使用既有队列与真实 Turn 准入，当前连接 Steering 可用时按「已接纳消息按当前 Turn 能力引导或排队」默认引导。Host SHALL 在连接实际支持标准完整回放时选择 `session/load` 作为 Codex 的首版历史读取模式，并由既有内存缓存提供有界展示。完整回放、续聊、精确 Turn 与分页 SHALL 分别按实际能力呈现。

#### Scenario: 运行中输入进入普通队列

- **WHEN** Codex 原包仍有运行中 Turn 但本次连接未通过 Steering 协商或当前不可引导，且 Human 提交后续输入
- **THEN** 后续输入 SHALL 依既有队列顺序等到下一次真实准入，不向原 Turn 发 Steering 请求

#### Scenario: 单个 Worker 或 Reviewer 会话完整回放

- **WHEN** Human 打开一个已结束或空闲的原 Codex Session 并读取历史
- **THEN** Host SHALL 在原 Session 上完整回放，保持可证明的消息边界、顺序及工具关联，只在成功后发布内存快照
- **AND** 历史读取 SHALL 不发送 Prompt 或执行工具；中断 SHALL 保留有效旧快照和诊断
- **AND** 首版验收 SHALL 以交替工作流的实际单会话样本衡量首次读取时延、更新数、正文传输量和进程峰值内存，并明确样本是否足以支撑发布
