## ADDED Requirements

### Requirement: 助手 Markdown 使用普通自动换行

助手消息的 Markdown 标题和段落 SHALL 在流式输出和结算后使用同一种普通自动换行策略。段尾追加 SHALL NOT 触发浏览器为平衡行长而重新选择前文断行位置。文字宽度、内容结构或可用宽度变化时 SHALL 允许正常重排。

#### Scenario: 追加文字和结算时保持前文断行

- **WHEN** 助手在宽度、字体和 Markdown 结构不变的正文中追加文字，随后结束输出
- **THEN** 标题和段落 SHALL 始终采用普通自动换行
- **AND** 已能容纳的前文 SHALL 不因优化行长或结算状态变化而移动
