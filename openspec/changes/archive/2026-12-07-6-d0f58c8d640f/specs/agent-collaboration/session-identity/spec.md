## MODIFIED Requirements

### Requirement: Session 获得有界的显式关联 Change 上下文

Session SHALL 消费固定范围内显式关联的 Change 身份与有界摘要。专项成员的施工 Turn 还按其 Subject 和已生效的专项关系取得专项目标及直接前序的有界交付摘要。关联移除由各自记录的提交 owner 写入。

#### Scenario: Human 选择多个关联 Change

- **WHEN** Human 创建 Session 并选择一个或多个关联 Change
- **THEN** 系统 SHALL 首轮提供直接关联的有界身份、Stage、Description、Requirement 及省略数量，不递归遍历或读取其余 Change 全文。

#### Scenario: 关联 Change 被删除

- **WHEN** 被其他 Change 或 Session 引用的关联 Change 被删除
- **THEN** 系统 SHALL Change 删除时移除 Session 自身引用并推进其 revision，后续上下文排除该目标；其他 Change 之间的关联及 revision 由 Change owner 提交。

#### Scenario: 施工轮次消费专项来源

- **WHEN** 专项内 D 开始施工，B、C 是其直接前序，Human 也手工关联了 C
- **THEN** 本轮给出专项标题与目标、D 自身执行范围，以及 B、C 的交付摘要和证据入口。相同身份合并并标明来源；摘要沿用既有范围与省略规则；成员移出后后续轮次按当前关系取材。