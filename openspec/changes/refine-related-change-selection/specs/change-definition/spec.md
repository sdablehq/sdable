## ADDED Requirements

### Requirement: 关联 Change 的候选浏览与选择上限分离

系统 SHALL 在新建和 Definition 中将直接关联 Change 字段显示为“关联 Change”（英文“Related Changes”），不显示原有用途说明段落；未选择时只显示“暂无”（英文“None”）。编辑 SHALL 复用同一选择器，候选范围 SHALL 包含当前项目所有非 Cancelled 且非自身的 Change，包括 Done，不继承 Board 的时间范围。候选区域 SHALL 限定高度并在溢出时纵向滚动；超过单页的候选 SHALL 通过既有分页入口保持可达。最多五个的约束 SHALL 只作用于已选身份，SHALL NOT 截断候选集合。已有保存、取消、只读与错误恢复边界 SHALL 保持不变。

#### Scenario: 查看未选择的关联 Change
- **WHEN** Human 查看尚未选择关联 Change 的 Definition
- **THEN** 字段 SHALL 显示“关联 Change”与“暂无”，不显示原有描述性段落
- **AND** 英文 SHALL 对应显示“Related Changes”与“None”

#### Scenario: 编辑超过五个候选
- **WHEN** Human 编辑关联 Change，项目包含超过五个非 Cancelled Change
- **THEN** 选择器 SHALL 显示完整当前候选页，包含 Done 且排除 Cancelled 与自身
- **AND** 溢出候选 SHALL 在独立区域内可滚动访问，不以五个候选截断

#### Scenario: 选择达到上限后重新选择
- **WHEN** Human 已选择五个关联 Change
- **THEN** 系统 SHALL 禁止增加第六个但保留其他候选的可见性，并允许取消任何已有选择
- **AND** 取消一个后 SHALL 允许选择其他候选；未保存的取消编辑 SHALL 不改变原有已存关联

#### Scenario: 跨页浏览并恢复读取
- **WHEN** 候选超过单页且 Human 已作出选择后继续浏览
- **THEN** 系统 SHALL 保留已选身份并允许继续分页直到全部候选可达，返回首页仍可查看既有选择
- **AND** 读取失败 SHALL 显示既有错误和重试入口，重试 SHALL 保留选择且不将失败解释为空结果
