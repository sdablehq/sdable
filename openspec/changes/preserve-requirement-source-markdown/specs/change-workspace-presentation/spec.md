## ADDED Requirements

### Requirement: 需求与验收保留来源 Markdown 和场景层级

系统 SHALL 从已校验的 OpenSpec delta 读取 Requirement 正文及各 Scenario 的原文 Markdown，沿 Definition 投影、持久保存、重载及阅读入口保留段落、缩进、硬换行、列表、代码围栏及场景标题。每个 Scenario SHALL 依原顺序隶属于同一 Requirement，保留自己的条件与预期结果。阅读既有记录 SHALL 保留已有内容；仅存场景正文时，按已保存的场景顺序分组，不推测缺失的标题或段落。

#### Scenario: 按原文阅读规范与多个具名场景

- **WHEN** 一个已校验的 Requirement 包含多段正文、嵌套列表、Markdown 代码示例及两个具名 Scenario
- **THEN** 阅读该 Requirement 时 SHALL 按原 Markdown 呈现段落、列表及字面代码，并在各自的场景标题下显示对应的 WHEN、THEN 和 AND
- **AND** 重开后 SHALL 读取已保存的相同正文和场景顺序

#### Scenario: 示例中的场景标题不拆分需求

- **WHEN** 围栏中的代码含有形似 Scenario 标题或 SHALL 关键字的行
- **THEN** 展示 SHALL 完整保留代码块，代码行 SHALL NOT 创建场景或替代正文的规范校验
