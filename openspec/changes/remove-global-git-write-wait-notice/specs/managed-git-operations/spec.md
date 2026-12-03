## ADDED Requirements

### Requirement: Git 写入等待不占用应用顶部

桌面界面 SHALL NOT 在应用外壳顶部为 Git 写入排队插入全局提示或预留空间。已有操作进度 SHALL 继续在所属操作中展示等待阶段。超时、取消或持久占用 SHALL 通过原操作结果提供结构化诊断。

#### Scenario: 排队事件不改变当前页面布局

- **WHEN** Host 报告一个或多个 Git 写入请求正在排队、更新或结算
- **THEN** 应用外壳顶部 SHALL NOT 插入等待提示或改变当前页面的位置
- **AND** 原操作的已有进度和结构化结果 SHALL 继续可用
