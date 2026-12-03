## ADDED Requirements

### Requirement: 送审 Git 观察按 Project 数据版本保存

Project SQLite SHALL 在创建正式评审的同一事务保存 Ready 准备阶段已观察的工作区与目标提交，仅供派发比较。历史输入不反推当前分支或 verification-basis。

#### Scenario: 旧 Project 升级并恢复读取
- **WHEN** 版本 58 的 Project SQLite 升级到 59
- **THEN** 相邻步骤原子建立观察存储并保留原有 Review，无旧观察时读为未知，失败回滚并允许重试
