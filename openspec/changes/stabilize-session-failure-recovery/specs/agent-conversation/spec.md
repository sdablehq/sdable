## ADDED Requirements

### Requirement: 历史与完成结果投影遵守同步执行边界

Host SHALL 通过等待完成的阻塞入口执行可能访问 Git 的 Session 历史投影，包括直接历史读取、已完成 Turn 回读和幂等提交回读。Host SHALL 在释放 Session 与活动 Turn 锁后校验 Definition 候选目标，并保留已提交的终态与原始错误身份。

#### Scenario: 异步打开项目候选历史

- **WHEN** 异步命令读取含项目级 Definition 候选的 Session
- **THEN** 同步 Git 校验在受等待的 worker 中执行，不重入异步 runtime，不因投影关闭项目存储

#### Scenario: 完成和幂等回读使用同一投影

- **WHEN** Turn 已提交终态或同一提交身份被再次读取
- **THEN** Host 使用相同投影边界，保留原 Turn，不再次派发 Prompt

#### Scenario: 投影失败保留终态

- **WHEN** 已提交 Turn 的结果投影失败
- **THEN** Host 传播真实结构化失败，已提交终态与历史事实不被回滚或伪装成再次执行
