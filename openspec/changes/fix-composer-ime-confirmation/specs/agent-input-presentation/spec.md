## MODIFIED Requirements

### Requirement: Composer 支持 Markdown 结构编辑

Composer SHALL 在支持原生 insertText 编辑事务的浏览器中保留 Human 编辑 Markdown 列表时的结构语义，同时继续使用现有受控 textarea 和 assistant-ui Composer runtime。输入法拥有的按键 SHALL 优先交由原生 IME 处理，SHALL NOT 触发发送、清空草稿或应用 Markdown 列表变换。

#### Scenario: 列表续项与层级编辑

- **WHEN** Human 在 Composer 中以 Shift+Enter 换行，且当前行是无序、有序或嵌套列表项
- **THEN** Composer SHALL 插入同级列表前缀；有序列表 SHALL 使用当前项之后的序号
- **AND** Human 按 Tab 或 Shift+Tab 时，当前列表项 SHALL 分别增加或减少一层缩进；有序项 SHALL 按目标层级的前项接续编号，新层级 SHALL 从 1 开始
- **AND** 非列表行的 Tab SHALL 保留浏览器默认输入导航行为

#### Scenario: 空列表项退出列表

- **WHEN** Human 在只包含列表标记的空列表项上按 Shift+Enter
- **THEN** Composer SHALL 删除该项的列表标记并插入普通换行
- **AND** 后续输入 SHALL 位于列表之外

#### Scenario: 粘贴 Markdown 结构

- **WHEN** Human 粘贴包含无序、有序或嵌套列表的 Markdown
- **THEN** Composer SHALL 保留剪贴板中的 Markdown 文本、换行、缩进和序号结构
- **AND** SHALL NOT 将其转换为 HTML、富文本节点或新的消息协议

#### Scenario: 原生输入、IME 与 Undo 边界

- **WHEN** Human 在 Composer 中输入、撤销或处于 IME composing 状态
- **THEN** 不属于 IME 的独立 Enter SHALL 继续触发现有发送边界，Shift+Enter SHALL 继续换行
- **AND** composing 期间 SHALL NOT 发送或应用列表变换，也 SHALL NOT 取消输入法需要的原生按键默认行为；浏览器原生 Undo SHALL 能撤销最近一次结构编辑

#### Scenario: 输入法确认先结束组合再派发回车

- **WHEN** Human 使用拼音等输入法选择候选词或原样固定组合文本，浏览器先结束 composition 再派发仍标记为 IME processing 的回车，即使该事件的 isComposing 为 false
- **THEN** Composer SHALL 保留输入法确认的文本，SHALL NOT 发送、清空草稿或应用列表变换
- **AND** 属于输入法的 Shift+Enter、Tab 与 Shift+Tab SHALL 同样保留原生行为

#### Scenario: 组合事件尚未开始的输入法按键

- **WHEN** 浏览器在 compositionstart 之前派发标记为 IME processing 的按键
- **THEN** Composer SHALL 将该按键交由输入法处理，SHALL NOT 发送、清空草稿或应用列表变换

#### Scenario: 确认后独立回车仍可发送

- **WHEN** 输入法完成候选词确认或固定文本，Human 随后独立按下不属于 IME 的 Enter
- **THEN** Composer SHALL 经既有发送路径提交一次完整草稿，包括刚确认的文本；SHALL NOT 因输入法保护而丢弃这次发送
- **AND** 普通 Shift+Enter、Tab 与 Shift+Tab SHALL 继续遵守既有换行、列表编辑和焦点导航规则
