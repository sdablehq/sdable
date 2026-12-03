## ADDED Requirements

### Requirement: 项目界面按打开范围读取事实

Projects 列表 SHALL 读取应用级项目摘要，SHALL NOT 为展示列表而读取全部已登记 Project 的 Session 或其他业务存储。工作台 SHALL 在所属 Project 的 Host 准备就绪后读取该 Project 的事实，并复用既有首屏读取、缓存、在途合流与更新订阅。页面挂载、项目列表变化以及会话和未读状态更新 SHALL NOT 触发无展示消费者的跨项目业务存储遍历。首屏之外的历史 SHALL 保留既有按需分页；界面读取 SHALL NOT 代替 Project 准备或启动 Agent、Preview。

#### Scenario: Projects 列表包含尚未打开的项目

- **WHEN** Human 进入 Projects 列表且一个或多个已登记 Project 的业务存储尚未激活
- **THEN** 界面 SHALL 展示项目摘要而不读取这些 Project 的 Session 存储
- **AND** SHALL NOT 因正常的未打开状态报告会话投影失败

#### Scenario: 打开项目并展示所属会话

- **WHEN** Human 打开健康项目 A，而其他登记项目 B 尚未打开或无法准备
- **THEN** 系统 SHALL 完成 A 的必要 Host 准备，再独立读取当前消费的 Board、Session Rail 或目标详情；未打开的项目规范和隐藏窗口 SHALL NOT 成为打开门槛
- **AND** SHALL NOT 为展示或刷新 A 而读取 B 的业务存储

#### Scenario: 已打开项目的会话事实更新

- **WHEN** A 的会话或未读事实更新且工作台收到所属投影通知
- **THEN** 界面 SHALL 通过 SessionController 的有界导航投影和精确通知同步 A 的会话状态
- **AND** SHALL NOT 启动跨项目会话聚合；读取失败、重试和迟到结果 SHALL 继续遵循既有投影恢复与项目隔离规则
