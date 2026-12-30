## ADDED Requirements

### Requirement: 双向 RPC 消息按方向关联

传输层 SHALL 仅允许未携带 method 且包含结果或错误的响应参与请求关联。

#### Scenario: 双向编号碰撞

- **WHEN** 对端以本地等待中的编号发出请求，或发来带非字符串 method 的伪响应
- **THEN** 两者均不得结束本地请求，后续同编号的真实响应仍可交付。

#### Scenario: 逐行写入

- **WHEN** 一次调用中包含换行文本或写端刷新失败
- **THEN** 写端发出一行完整 JSON 并刷新，失败时向调用者返回原始 I/O 错误。
