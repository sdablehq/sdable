## MODIFIED Requirements

### Requirement: 看板按稳定专项身份连接跨列阅读

Board SHALL 对同列连续可见的同专项卡片显示外框和稳定短号，并按专项身份打开完整视图。真实零成员的活动专项 SHALL 在 Draft 列各展示一个带标题的单行矮框，支持打开和拖入。

#### Scenario: 筛选或阶段分散

- **WHEN** 成员分别位于不同 rail 或被其他卡片、分页分开
- **THEN** 保留每列排序和阅读位置，每个可见分段均可查看完整专项及各成员真实阶段。

#### Scenario: 末成员离开后继续跟进

- **WHEN** 最后一个成员解除归属并重新打开 Board
- **THEN** 同一专项在 Draft 列显示可打开、可投放的矮框，Change 计数只统计卡片。再次纳入后恢复普通成员分段。仍有成员但筛选或分页不可见时不产生空框。

## ADDED Requirements

### Requirement: Board 拖放经确认变更专项归属

Board SHALL 以投放目标确定纳入或移出意图，确认后提交所见专项图的归属修改，并展示实际结果。

#### Scenario: 纳入或取消

- **WHEN** Human 将未归属 Change 投放到同项目的专项分段或矮框
- **THEN** 展示双方标题；取消维持原归属，确认后加入一个无前序成员。Change 保留其原阶段。

#### Scenario: 移出和并发变更

- **WHEN** Human 将成员投放于 Board 的非专项区域并确认移出
- **THEN** 同次提交解除归属和相连依赖，保留 Change 与专项。确认依据已变化时展示冲突和当前事实，重新确认后再提交。