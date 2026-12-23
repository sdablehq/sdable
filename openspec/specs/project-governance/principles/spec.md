# project-governance/principles Specification

## Purpose

治理原则记录一项规则的内容、适用范围与应用方式。稳定的原则标识和修订使项目能够组合全局与项目规则，并把每次分类编辑归到正确的版本。

## Requirements

### Requirement: 原则分类由同一修订记录提交

Principle 以稳定 key 标识，revision 标识其已保存版本。scope 表达 Global 或指定 Project，application 表达 Base 或 Optional。系统 SHALL 通过已有原则更新入口按当前 revision 提交选定维度的变更，保留另一维度、身份和正文。该项目可见的原则目录由全局及本项目的权威记录组成。

#### Scenario: 按一个维度重新分类

- **WHEN** Human 改变 application，或在 Global 与本项目间移动 scope
- **THEN** 更新后的同一原则 SHALL 保留另一维度并按新的归属和修订可读；过期写入 SHALL 被拒绝且保留已提交记录

### Requirement: 首次建库预置全局 ELI5

全新应用库 SHALL 在初始事务内创建一条普通原则，标题为 ELI5，正文为“Talk to me ELI5 by default and go deeper if I ask.”，scope 为 Global，application 为 Base。所有界面语言使用同一条英文内容。该记录 SHALL 使用普通原则身份、修订和后续编辑生命周期。

#### Scenario: 首次建库并在项目中使用

- **WHEN** 全新应用库初始化成功，Human 打开任意项目并创建变更
- **THEN** 各项目 SHALL 可见同一条 ELI5，按始终纳入规则进入适用变更；初始化事务失败后重试成功时仍恰有一条初始记录

#### Scenario: 重开已有应用数据

- **WHEN** 载入已有应用库，包括用户已修改、移动或删除 ELI5 后重启
- **THEN** 系统 SHALL 使用已保存目录及修订，不因初始默认值追加、复原或改名
