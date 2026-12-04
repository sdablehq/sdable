## MODIFIED Requirements

### Requirement: Agent input preserves user and Harness source boundaries
Core SHALL 在接纳输入时区分用户正文、附件与 Sdable 指令；Host 按一次逻辑提交交给所选 Provider。Provider SHALL 按其公开接口及指令作用域交付该输入并保留用户身份和顺序。已排队输入使用接纳时快照。Evidence Review 沿用受限 POLICY 与 ReviewInput。首条必需指令只交付一次。

#### Scenario: A normal or governed Turn is sent
- **WHEN** 派发普通、预设、委派或 Evidence Review 输入
- **THEN** 原生用户输入 SHALL 保留已接纳的正文与附件，Provider SHALL 通过该版本文档指定的接口在同一次逻辑提交中交付必需指令。

#### Scenario: A later Turn refreshes its context
- **WHEN** 同会话再次提交相同正文而当轮事实已变，包括恢复后接纳新输入
- **THEN** 新提交 SHALL 使用本次快照，已排队输入保留其接纳时快照。

#### Scenario: Provider 按其公开入口交付内置上下文
- **WHEN** 已接纳输入带有 Sdable 内置上下文
- **THEN** Host SHALL 交给所属 Provider。Codex、Claude Code 复用原生指令与钩子；OpenCode 通过同一 prompt 的 assistant-only 文本块发送；Cursor 通过同一 prompt 的独立 `<sdable>` 文本块发送。公共层 SHALL NOT 要求连接统一声明 TurnSupplement。

#### Scenario: A Provider has no verified native context channel
- **WHEN** 操作需要所选 Provider 的公开协议确实无法交付的内容
- **THEN** Host SHALL 说明缺少的交付能力并保留输入；只需普通内容的操作继续。


#### Scenario: 未接纳的补充不进入下一轮
- **WHEN** 带补充的输入被明确拒绝，随后同会话发起有效提交
- **THEN** 新输入 SHALL 仅取得对应的当轮补充。

#### Scenario: 首条指令交付后同轮普通跟进独立处理

- **WHEN** Codex 首条指令已返回，原 Turn 仍可继续，Human 提交同文或异文的普通 Steering
- **THEN** Sdable SHALL 让后续输入按自身消息身份进入该 Turn，首条指令仅附加一次；钩子放行与该条输入的原生消费分别核对。

#### Scenario: 首条关联失败或取消后收到回调

- **WHEN** 待交付首条输入与已登记内容不匹配，或已取消的提交收到迟到回调
- **THEN** 钩子 SHALL 拒绝此次交付；取消继续生效，先前的成功回执只归属原提交。

#### Scenario: SDK 要求拆分一次提交
- **WHEN** SDK 要求将同一次用户提交拆成多个原生项或消息
- **THEN** 系统 SHALL 允许该映射并保留用户内容的相对顺序、同一提交的关联以及原有用户身份。Provider SHALL 按公开合约发送该次必需指令；会话中已生效的指令沿用既有作用域。
- **AND** 用户看到一次提交；SDK 拆项本身 SHALL NOT 触发独立用户操作或将系统指令改写为用户正文。