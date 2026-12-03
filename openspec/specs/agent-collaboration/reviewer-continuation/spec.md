# agent-collaboration/reviewer-continuation Specification

## Purpose

规定未完成 reviewer 在原 Session 接纳下一审查 Turn 的边界。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: 原 reviewer 的显式接续保留范围与单一活动 Turn

现有 reviewer 的显式接续 SHALL 保持实际 reviewer Session、Agent、模型及审查身份。Host 只在持久审查依据仍有效、审查未正式结算且原执行已停止时接纳下一 Turn。例行查看不得发起工作。业务正式结论由接受证据的 owner 判断。普通消息不得构成正式结论、Definition 修改、Evidence 接纳或权限授予，不得修改冻结依据或代替独立判断。

#### Scenario: 暂停后在原 reviewer 继续审查

- **WHEN** reviewer 已停止或失败并完成收束，尚无正式结果，当前审查依据和原会话仍可用，Human 在其详情明确发送新消息
- **THEN** Host SHALL 在同一 reviewer Session 接纳一个新 Turn，并交付原审查输入、历史过程及该 Human 消息
- **AND** 消息和后续输出 SHALL 只属于原 Reviewer，不改写 worker 对话

#### Scenario: 活动 reviewer 的停止与重复输入

- **WHEN** reviewer 仍有活动 Turn 或收束未完成，Human 重复发送或请求停止
- **THEN** 系统 SHALL 拒绝并发新 Turn；停止 SHALL 只收束该 reviewer 的现有工作，等待真实结算后才允许新的明确输入
- **AND** 停止 SHALL 不启动 worker、删除审查历史或自动重发原消息

#### Scenario: 正式结果到达后关闭交互

- **WHEN** 正式结果已保存或与 Human 发送并发
- **THEN** Host SHALL 依实际持久结果拒绝已完成审查的新输入，已保存的否定结论同样结束接续资格。

#### Scenario: 失效或无法恢复的审查仍可查看

- **WHEN** 来源不明、依据失效、会话归档或运行环境不可恢复
- **THEN** Host SHALL 返回原身份的具体不可继续原因，读取不创建替代 reviewer、不启动审查也不猜测来源。

#### Scenario: 普通委派与 reviewer 权限保持分离

- **WHEN** 普通委派子或既有 reviewer 收到越过原边界的继续请求
- **THEN** 普通子 SHALL 保留原父的控制范围。reviewer 只能沿原角色与审查依据核查和报送正式结论；消息不得增加写入、委派或 Ready 工具。
