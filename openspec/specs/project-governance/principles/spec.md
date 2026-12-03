# project-governance/principles Specification

## Purpose

治理原则记录一项规则的内容、适用范围与应用方式。稳定的原则标识和修订使项目能够组合全局与项目规则，并把每次分类编辑归到正确的版本。

## Requirements

### Requirement: 原则分类由同一修订记录提交

Principle 以稳定 key 标识，revision 标识其已保存版本。scope 表达 Global 或指定 Project，application 表达 Base 或 Optional。系统 SHALL 通过已有原则更新入口按当前 revision 提交选定维度的变更，保留另一维度、身份和正文。该项目可见的原则目录由全局及本项目的权威记录组成。

#### Scenario: 按一个维度重新分类

- **WHEN** Human 改变 application，或在 Global 与本项目间移动 scope
- **THEN** 更新后的同一原则 SHALL 保留另一维度并按新的归属和修订可读；过期写入 SHALL 被拒绝且保留已提交记录
