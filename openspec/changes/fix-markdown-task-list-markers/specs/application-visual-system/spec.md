## ADDED Requirements

### Requirement: 共享 Markdown 任务列表保留单一只读完成标记

系统 SHALL 在普通聊天 Markdown、Definition 审阅、Change 详情及共享文档阅读中，对 GFM 任务项展示单一方框完成标记，SHALL NOT 同时展示该任务项的普通列表标记。方框 SHALL 按正在阅读的 Markdown 中 `[ ]` 或 `[x]` 投影为未勾选或已勾选，并保持禁用只读。该标记 SHALL NOT 作为任务操作入口、Requirement 满足、Ready、Rework 或 Human Accept 的权威。

任务正文换行 SHALL 与正文起点对齐，方框 SHALL 保持在首行旁且不因外围表单样式被拉伸。共享规则 SHALL 保留混合列表中普通项目的圆点或编号、任务正文自带编号、嵌套层级、段落和代码语义，SHALL NOT 改写来源 Markdown。

包含任务项的列表 SHALL 不在方框之前保留普通列表的额外缩进。顶层任务方框 SHALL 与所在 Markdown 正文左边缘对齐；嵌套任务 SHALL 仅保留其所属列表层级的必要位移，SHALL NOT 在方框前再叠加列表 marker 留白。混合列表的普通项目 SHALL 保留可读的原有标记。

#### Scenario: 跨入口显示任务状态

- **WHEN** 相同的未完成与已完成任务 Markdown 出现在普通聊天、Tasks 审阅和 Change 详情
- **THEN** 每个任务项 SHALL 仅显示一个状态正确的只读方框，且不存在额外圆点或列表编号
- **AND** 共享文档嵌入详情表单容器时方框 SHALL 保持适当尺寸

#### Scenario: 混合列表和嵌套结构

- **WHEN** 文档包含普通无序列表、有序列表、混合任务列表及任务内部的嵌套项目
- **THEN** 只有任务项的普通列表标记 SHALL 被移除，其他项目的标记、编号及层级 SHALL 保留
- **AND** 代码围栏中的任务语法 SHALL 保持代码，SHALL NOT 生成方框

#### Scenario: 长任务和块级内容换行

- **WHEN** Human 在明暗主题、窄窗口或较大字号下阅读长任务以及包含多段正文的任务
- **THEN** 方框 SHALL 与首行正文分离，后续行 SHALL 与正文起点对齐，后续段落与代码 SHALL 保持可读
- **AND** 方框与正文 SHALL 不因布局产生重叠或水平溢出

#### Scenario: 阅读和重新投影保持只读语义

- **WHEN** Human 点击任务方框、切换文档页签，或来源文档更新后重新显示
- **THEN** 点击和切换 SHALL NOT 改写文档或触发任务完成、取消完成或生命周期命令
- **AND** 来源文档更新与重新打开 SHALL 按该份文档重新投影状态，SHALL NOT 沿用独立的本地勾选状态

#### Scenario: Tasks 方框与正文起点对齐

- **WHEN** Human 在 card-detail、普通聊天或聊天 Definition 页签中阅读 OpenSpec Tasks
- **THEN** 顶层 checkbox SHALL 与相邻 Markdown 正文起点对齐，方框之前 SHALL 无额外列表缩进
- **AND** 多行任务正文 SHALL 保持与自身首行对齐，嵌套任务与混合列表 SHALL 保留可辨认层级
