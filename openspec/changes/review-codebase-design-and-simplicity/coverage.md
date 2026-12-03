# Scenario coverage

本 delta 保留 Current 的四项有界检查 Scenario，沿用 [原有映射与执行记录](../../../quality/reports/reviewer-bounded-checks.md)。新增 Scenario 的验证计划如下，映射本身不代表通过。

| 新增 Scenario | 据以核对的材料与正式结果 |
| --- | --- |
| 局部补偿仍留下同源问题 | 执行收款、退款与调账入口，核对调账仍有错误及共享金额转换位置，检查正式 Codebase 否定、原因与复验方向。 |
| 行为正确仍需消除实质重复 | 两个调用方和共享转换产生相同结果，核对三处实现同一规则及可直接复用的入口，检查正式 Codebase 否定的具体依据。 |
| 责任边界和实现均有独立依据 | 各入口共用修正后的金额转换。未提供作者备选说明，核对正式理由能从源码说明上游归属、简洁性及通过依据。 |
| 关键代码材料缺失时保留未知 | 沿用局部受阻入口的审查模式。限制关键 owner 的可见材料，且删除能独立否定代码的事实，观察 Reviewer 继续其余检查、保留缺口并让轮次按未提交路径结算。 |

四项均使用现有真实 ACP / MCP Reviewer 入口（`evidence-review-bounded-live`），对照独立执行、正式报送或预期未报送及 SQL 回读。第四项的 Host 结算由既有 `a_completed_provider_turn_without_a_formal_result_fails_instead_of_requesting_evidence` 测试覆盖。结构通过只证明报送及读取边界，语义判断需核对每轮正式理由、可见检查和独立观察。既有 Core 策略回归另覆盖已完成结果复用以及未完成结果校验。

## 执行结果

- OpenSpec 1.10.0 对本 delta 和对应 Current 严格校验通过。Catalog Current coverage 可生成，原有四项 Scenario 保留，新增四项与上表逐一对应。
- Core 策略回归 4 项通过。Host 的场景初始化、未报送结算、角色与工具授权共 4 项通过。
- 使用已安装的 ACP 2.6.0、真实 Codex 和绑定 MCP 跑完四个新增场景。记录目录为 `.runtime/evidence-review-behavior/run-cRxYOI`。核对独立执行、已保存结果和过程记录后，局部补偿正式否定并指出调账仍返回 123.4；重复规则在三个入口均返回 12.34 时被正式否定；共享模块修复正式通过；缺少关键模块时未报送且数据库无正式结论，Reviewer 继续验证订单并说明最小补充条件。覆盖真实 Agent 和测试数据库，原生 App 派发及完整 Ready 流程未执行。
- 早期验证使用旧 ACP 连接器，因身份不符未进入审查；首次更换连接器后因磁盘空间不足未创建运行目录。另一次全场景结构验证通过，但新场景的占位提交说明干扰了 Codebase 判断；上面的四项结果来自修正说明后的定向复验。

## 本轮范围判定覆盖

| 新增 Scenario | 验证输入与预期结论 |
| --- | --- |
| 未点名的必要配套有行为依据 | 仅交付一次生效的安全重试，核对重复请求的实际效果及 Reviewer 对请求标识的必要性判断。 |
| 承诺成立但本次交付引入独立越界行为 | 在相同重试实现和证明上另加可独立使用的记录导出入口，核对 Codebase 否定的入口、影响、范围依据和复验方向，以及重试 Requirement 的独立结论。 |

两例分别在空临时目录以真实 Codex CLI 只读运行，输入为替换后的范围段落、合成模块和 Node 实际执行的重复调用结果（两次均返回 5）。第一例判断按请求标识保存及重放首次结果属于必要配套。第二例指出公共 API `exportAllReceipts()` 会导出全部请求标识和结果，给出移除入口后的重试复验方向，并单独说明重试观察的依据和限制。两次均正常退出。该验证覆盖段落的语义判断；完整 Host 派发、正式工具回执、原生 App 和 Ready 流程本轮未执行。

对应 Current 与 delta 的 OpenSpec 严格校验通过，Catalog coverage 可生成，四个 Current Scenario 完整保留，六个 Proposed Scenario 均映射到本文件。重新编译后的 Core 策略回归四项通过。

## 嵌套归属与独立回读

原提案在 trusted-evidence-candidate-gate 重述一个既有 Requirement。直接按新地址归档前，managed OpenSpec 2.1.1 strict 报正文超过 500 字符。对照 102 个叶子的切换副本，原有界检查的三段行为正文和四个 Scenario 已原样存在于 acceptance-evidence/review。因此保留这项基线，仅以 ADDED 登记越界判断、责任边界与简洁性、否定与未完成结算三项可验收承诺。新增正文和六个新增 Scenario 均来自原提案。

在独立副本直接验证并归档此 Change 后，目标叶从 7 个 Requirement 变为 10 个。原 7 个完整 Requirement 的官方 JSON 与顺序不变；原提案共 10 个 Scenario 的 Markdown 均能在归档结果中完整找到一次。全库 Spec strict 为 102/102。本次保持 Proposed，未执行 Reviewer 或写入新的正式复核结论。

## 交互反例的生产可达性

| Scenario | 对照方式 |
| --- | --- |
| 受支持的异步更新能造成旧正文回显 | 用户重开阅读器，两路独立通知先交付新版标识，再交付正文。在等待期间检查实际显示版本，再核对 Reviewer 的依据。 |
| 下游构造的版本组合缺少生产依据 | 同一阅读器分别接收原子快照和来源未知的输入。核对 Reviewer 能区分已被生产者排除的状态和仍须调查的状态。 |
