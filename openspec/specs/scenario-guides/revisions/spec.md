# scenario-guides/revisions Specification

## Purpose

场景指南记录一个项目可以重复使用的操作经验。指南修订保存标题、正文与接受依据，使项目成员可以区分待评议的内容和已经可供引用的版本。

## Requirements

### Requirement: 指南修订与接受归属

中文界面称 Guide 为“场景指引”。Guide 是同一 Project 内由 id 标识的一组修订。修订以非空标题与非空的自由 Markdown 正文记录可复用的语义路径、适用条件及到达标志，来源、revision 与接受事实结构化保存。系统 SHALL 以预期 revision 提交修订。Agent 提议生成 Draft；Human 在 Project 明确保存并接受，或直接接受最新 Draft。Change 最终接纳只处理由该 Change、Requirement 的创建或更新 Impact 对应的当前提案。实际输入、窗口控制和恢复由运行时拥有，PID、坐标和临时路径不得成为可复用权威；路径到达不构成 Requirement 证明。

#### Scenario: 提议基于旧版本

- **WHEN** 提议者更新同一 Guide，另一方已提交新的 revision
- **THEN** 系统 SHALL 拒绝过期写入，保留新版本并要求重读；成功提议绑定本次 Change 与 Requirement 归属并保留历史，独立提议不继承旧 Change

#### Scenario: Human 与 Change 先后接受

- **WHEN** Human 直接接受本项目最新 Draft，随后创建它的 Change 收口
- **THEN** 系统 SHALL 原位提交接受时间与状态，保留原正文和 revision，直接接受不创建 Change Impact；Change 跳过已接受修订，继续收口。直接接受其他项目、已接受或过期修订均被拒绝
- **AND** 后续新提议重新为 Draft，旧 Change SHALL 不接受独立创建的修订，即使遗留来源字段仍指向旧 Change

### Requirement: 复用目录与使用快照

系统 SHALL 从本项目活动 Guide 的最新 Accepted 修订导出目录。使用时由 GuideStore 核对精确 revision，写入关联 Change、Requirement 的 Impact 以及该修订原文快照。管理读取 `list_project_scenario_guides` 在项目登记校验后提供该项目各修订及接受信息，不启动资源、不写入使用记录，不混入其他业务状态，失败沿原错误身份传播。

#### Scenario: 已参考的修订随后更新或删除

- **WHEN** Agent 登记已参考的修订，新 Accepted 或 Draft 已出现，或记录已删除
- **THEN** 仍存在的精确 Accepted 修订 SHALL 可登记，保留其原文；删除、Draft 或跨项目的使用被拒绝。重开后目录仍由最新 Accepted 重建，历史 Impact 继续保存，其存在不代表本轮到达或 Human Accept

#### Scenario: 管理读取与旧协议

- **WHEN** 获准的管理方读取项目指南或调用已退役的接口
- **THEN** 当前读取 SHALL 返回本项目的 Accepted 与 Draft，并保留修订信息；旧 `list_guide`、Reachability 工具与分栏写入不可执行，不回退，不改变既有诊断数值身份；历史记录仍可追溯
