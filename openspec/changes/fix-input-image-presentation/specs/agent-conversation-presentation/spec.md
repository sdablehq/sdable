## ADDED Requirements

### Requirement: 用户消息展示真实图片并隔离加载失败

用户消息 SHALL 沿现有 assistant-ui 内容上下文显示 Host 投影的图片，正文 SHALL 保持原有文本展示；图片 SHALL 受消息宽度约束，刷新和 Session 切换 SHALL 使用当前事件图片。界面 SHALL NOT 从普通文本、图片数量或其他消息推断图片，也不将图片字节展示为正文。

#### Scenario: 图片输入发送后及历史重载

- **WHEN** 当前用户事件带有一张或多张真实图片
- **THEN** 同一消息 SHALL 显示全部图片及原正文，只有图片的消息仍可见；保持身份的刷新 SHALL 不丢图或重复图片
- **AND** 图片源变化或切换 Session 后 SHALL 显示对应的新内容，不保留旧图片

#### Scenario: 图片无法加载与后续恢复

- **WHEN** 当前图片源无法被浏览器解码或协议不适合直接显示
- **THEN** 该图片 SHALL 显示局部不可用状态，其他文字、图片、Composer 和导航继续可用
- **AND** 同一源的普通刷新 SHALL 不循环重新加载或反复产生全局错误；来源更新为可读图片后 SHALL 恢复显示
