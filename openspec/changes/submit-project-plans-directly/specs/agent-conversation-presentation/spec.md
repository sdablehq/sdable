## ADDED Requirements

### Requirement: 方案固定入口投影当前会话的展示关联

右侧方案入口 SHALL 从当前 Session 的展示关联查询所属 Project 的方案，并独立于原聊天记录、创建 Turn 和创建 Session 生命周期读取正文。每次成功创建或编辑 SHALL 让来源 Session 展示该方案。确认 SHALL 使用实际显示的精确版本。

#### Scenario: 提交成功后当前 Session 显示方案入口

- **WHEN** 创建或编辑通过校验并提交版本及来源展示关联
- **THEN** 当前 Session 的导航刷新或重新打开 SHALL 显示方案入口，且正文 SHALL 读取同一已提交版本
- **AND** 其他 Session SHALL 仅在自身有有效关联时显示该方案。旧候选和旧保存记录 SHALL 不决定入口。尚未登记的方案 SHALL 不产生可读按钮或持久生成状态。

#### Scenario: 编辑成功使当前 Session 展示已有方案

- **WHEN** 用户从当前 Session 发起对同 Project 另一份方案的有效编辑
- **THEN** 当前 Session SHALL 能读取同一已登记方案，其他现存 Session 的关联 SHALL 保留

#### Scenario: 没有持久关联的旧 Session 不挂方案入口

- **WHEN** 旧 Project Session 没有有效方案关联
- **THEN** 界面 SHALL 不从候选历史或旧确认推导方案入口，也不提供补建关联的兼容入口
