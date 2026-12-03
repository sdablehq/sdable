# agent-collaboration/guide-discovery Specification

## Purpose

拥有项目材料读取权限的 Agent 会话在首轮收到本项目已接受指南的标题与标识，使 Agent 在执行任务前能发现已有经验，并按需读取获准访问的指南正文。

## Requirements

### Requirement: 首轮主动提供项目可复用指南目录

拥有项目材料读取能力的 Agent 会话 SHALL 在首次输入中直接收到本项目全部当前 Accepted 指南的 ID 和标题，以及按需读取说明。首轮目录不装入正文或历史 Impact；Agent 不需要先请求索引才能看见标题。后续访问使用既有批量读取入口，按当时的项目范围和可用修订提供内容。Guide 专属管理会话按其管理权限另行查询 Draft。没有适用指南可继续工作。

#### Scenario: 首次输入和按需选读

- **WHEN** 新会话开始，项目存在已接受指南及较新的 Draft
- **THEN** 首轮 SHALL 列出每条指南最新 Accepted 修订的标题和 id，排除 Draft、已删除及其他项目记录；按 id 读正文和当前 revision，发现和读取均不登记使用、不证明到达

#### Scenario: 批量读取中部分指南已不可用

- **WHEN** 首轮后指南被更新或删除，Agent 批量选读多个 id
- **THEN** 系统 SHALL 以一次当前快照逐项返回最新 Accepted 正文及 revision 或不可用错误，保留成功项，不改变指南状态
