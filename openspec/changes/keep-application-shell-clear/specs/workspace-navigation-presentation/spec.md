## ADDED Requirements

### Requirement: 应用顶部只呈现当前页面的导航

应用外壳 SHALL 只在正常内容流中装配当前 Projects 或 Project 工作区。应用页头 SHALL 只呈现当前页面的导航。普通操作的状态和结果 SHALL 由所属页面、对象行或操作弹窗投影。应用启动、项目打开、退出和更新的进度与恢复 SHALL 使用既有进度或操作弹窗；Projects 注册错误 SHALL 在 Projects 页面显示。真实异常 SHALL 继续进入独立于页面布局的统一错误报告出口，呈现遵循 error-reporting。

#### Scenario: 后台状态和结果不改变主界面布局

- **WHEN** Git 写入等待、权限请求变化、读取失败或 Preview 操作等待原请求结果
- **THEN** 应用页头 SHALL 保持仅呈现导航，主界面 SHALL NOT 因此位移
- **AND** 原有操作状态、审批和结果读取 SHALL 在所属界面保持可达

#### Scenario: 更新收束与失败沿同一进度界面呈现

- **WHEN** 已接纳的更新正在关闭应用、关闭失败，或重建界面读回未结束的更新关闭
- **THEN** 应用 SHALL 在更新进度弹窗呈现已知阶段与诊断，适用时保留“返回应用”
- **AND** “返回应用” SHALL 继续使用既有恢复路径，不自动重试安装
