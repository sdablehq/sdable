## ADDED Requirements

### Requirement: DefinitionRevision 提供概览和变更视图

共享 DefinitionRevision 阅读面 SHALL 默认打开概览，显示可用性和比较基础提示、同一提案的原因与关键影响引文以及已记录的实际采纳影响。概览 SHALL 显示提案提供的标题；未附 OpenSpec 时，概览 SHALL 直接显示提案提供的 Description。变更视图 SHALL 集中展示标题、Description、已记录的待处理描述和所附 OpenSpec 的区域对比；目录 SHALL 用于在同一变更视图中定位区域。省略字段与文档时 SHALL 明示保留语义。

#### Scenario: 从概览定位到变更区域

- **WHEN** Human 打开修订并用键盘或指针切换到变更视图，再选择一个目录项
- **THEN** 概览 SHALL 默认显示，变更视图 SHALL 同时提供全部适用区域，目录 SHALL 定位到相应区域
- **AND** 原处理入口 SHALL 保持可用，切换和目录定位 SHALL 不提交处理命令
