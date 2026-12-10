## ADDED Requirements

### Requirement: 首次建库预置全局 ELI5

全新应用库 SHALL 在初始事务内创建一条普通原则，标题为 ELI5，正文为“Talk to me ELI5 by default and go deeper if I ask.”，scope 为 Global，application 为 Base。所有界面语言使用同一条英文内容。该记录 SHALL 使用普通原则身份、修订和后续编辑生命周期。

#### Scenario: 首次建库并在项目中使用

- **WHEN** 全新应用库初始化成功，Human 打开任意项目并创建变更
- **THEN** 各项目 SHALL 可见同一条 ELI5，按始终纳入规则进入适用变更；初始化事务失败后重试成功时仍恰有一条初始记录

#### Scenario: 重开已有应用数据

- **WHEN** 载入已有应用库，包括用户已修改、移动或删除 ELI5 后重启
- **THEN** 系统 SHALL 使用已保存目录及修订，不因初始默认值追加、复原或改名