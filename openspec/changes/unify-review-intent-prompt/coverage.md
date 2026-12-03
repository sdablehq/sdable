# 验证范围

| Scenario | 对应验证 |
| --- | --- |
| 保存普通意图 Prompt | Settings 页面操作、保存失败重试与清空；草稿回读和配置比较；Host 配置和轮次捕获。 |
| 固定审查规则独立于用户提示 | Core 轮次准入验证纯规则和补充指导，拒绝替换策略；Host 从同一生效快照派发，接续使用本轮输入。 |
| 尝试修改证明复核 POLICY | Core 拒绝缺少完整策略的轮次快照；普通设置无法写入策略。 |

## 实际执行

- OpenSpec strict 校验通过。Catalog coverage 列出 Current 的「保存普通意图 Prompt」和「尝试修改证明复核 POLICY」。上表另外映射本 delta 新增场景。
- Settings 草稿及浏览器页面共 19 项通过。Review 保存失败时保留原文，重试成功后能回显并清空。桌面 TypeScript 增量类型检查通过。
- Core 的 Session 意图与上下文组装分别有 6 项、13 项通过。Host 意图测试 19 项通过，另有 1 项 Reviewer 接续后提交正式结果的测试通过。
- 真实 Codex ACP/MCP 定向用例 `reviewer_uses_custom_guidance_in_a_formal_result` 通过。隔离的零 Requirement 项目使用 Core 组装的审查规则和示例用户指导。Agent 通过受限工具报送，重新打开数据库读到的正式代码摘要以指定文字「审查记录」开头。该用例直接调用 Provider，不经过 Settings 或原生窗口。

- 原生 Host 首轮派发使用临时观测的本地 ACP peer。实收帧的 instructions 同时包含内置审查指令与配置的用户指导。恢复探针两次退出 101：工作轮接续准入报告 `Review requester Turn has not settled`，只生成第一个 Reviewer Turn。该探针未观察到第二轮派发或清空后的派发。临时观测代码已移除，原恢复断言保留。上述独立接续单测和真实 Agent 夹具各自的结果保留。
