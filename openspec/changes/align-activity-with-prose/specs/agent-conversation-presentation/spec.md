## MODIFIED Requirements

### Requirement: Conversation emphasizes prose over auxiliary activity

Assistant SHALL use a readable content-relative prose size, restrained heading emphasis, a bounded reading column and muted compact activity rows. User messages SHALL use a subtle surface without a prominent border. Activity titles SHALL use the interface font; code remains in the code font. These changes SHALL preserve appearance preferences, keyboard disclosure, original message order and whole-turn process disclosure.

Auxiliary activity headings, expanded group and item containers, Plan activity containers, generic tool detail containers and the raw-data disclosure SHALL share the prose container's left edge without additional horizontal padding or indentation. Prose and auxiliary activity SHALL retain their existing theme text colors as the visual distinction. Tool category icons and disclosure controls SHALL remain available; field labels, code whitespace and list structure SHALL retain their content semantics.

#### Scenario: Read prose beside expanded activity

- **WHEN** Human reads an answer with expanded tools at desktop or narrow width
- **THEN** prose SHALL remain visually primary, short input/result fields SHALL share lines, and long values SHALL remain accessible without horizontal page overflow

#### Scenario: Activity headings share the prose left edge

- **WHEN** Human reads ordinary, SDable, standalone, grouped, Plan or generic tool activity beside prose
- **THEN** expandable headings and static headings SHALL start at the prose container's left edge without extra horizontal padding
- **AND** existing muted activity colors, category icons and keyboard disclosure SHALL remain available

#### Scenario: Expanding activity does not accumulate indentation

- **WHEN** Human expands an activity group, an individual tool and its raw-data disclosure
- **THEN** each expanded container and the raw-data entry SHALL retain the prose container's left edge
- **AND** details, diagnostics and original payloads SHALL remain readable after collapsing, reopening or restoring the conversation, in both themes and at desktop or narrow width

## ADDED Requirements

### Requirement: 聊天分段沿用同一输出的轮次操作

聊天正文 SHALL 紧邻输出用时或过程标题下方的分隔线。同一输出被 Steering 分段时，终态操作栏 SHALL 仅在其最后一个可展示的助手段出现，继续使用原输出及其关联的持久 Turn。

#### Scenario: 分隔线与正文紧凑相邻

- **WHEN** Human 查看静态用时或已收起的过程标题后的正文，或者展开过程查看其内容
- **THEN** 分隔线下方 SHALL 使用紧凑留白，并保留用时、过程折叠和内容顺序

#### Scenario: 同一轮多次 Steering 后只显示一个终态操作栏

- **WHEN** 同一个 Assistant 输出被一条或多条 Steering 分段，并且关联 Turn 进入持久终态
- **THEN** 末段 SHALL 提供唯一一处复制与适用的完成时刻；较早的段落 SHALL 不显示操作栏
- **AND** 复制 SHALL 读取原始输出的完整正文；重读历史或开始下一轮 SHALL 保留原输出的操作归属
