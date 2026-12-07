## MODIFIED Requirements

### Requirement: Current 文档按完整路径查找

规范目录 SHALL 从指定项目的 `openspec/specs/<完整能力路径>/spec.md` 发现 Current 文档，以完整能力路径标识官方能力，以 `<完整能力路径>/spec` 标识文档。目录本身可以拥有 Spec。物理清单 SHALL 保留各文档的标题、逻辑路径、摘要和原文。标题用于目录展示，原文供精确材料读取。请求单一文档时，存在性查找 SHALL 仅检查该目标，实际读取 SHALL 返回此刻该目标的原文。目录接受项目内的 Spec 文件链接。调用方继续持有自己的授权、绑定和失败恢复；绑定 Session 对实际目标另有 Specs 子树范围限制。

Core SHALL 按消费范围读取能力 ID、标题、指定正文或完整原文。能力 ID 和路径枚举仅观察目录项。Current Spec 的材料读取独立于项目初始化归属清单。

#### Scenario: 父能力与两支同名子能力

- **WHEN** 一个父能力和两个不同前缀下的同名叶子各有 Spec，且目录中还有说明性 Markdown
- **THEN** 三份文档分别以目录项实际拼写的完整键可查，说明文件与纯目录不能作为 Spec 目标

#### Scenario: 读取已选中文档

- **WHEN** 调用方核对文档 key 后请求其原文，而另一份 Spec 正文不可读
- **THEN** 查找与读取仅访问所选目标及确定其归属所需的路径；选中文档更新后可读到新正文
- **AND** 无法定位或读取所选文档时返回该次查找或读取的失败，恢复文件后可用原逻辑 key 重试

#### Scenario: 工作区仅有运行目录

- **WHEN** 工作区有 .sdable/ 且无 manifest，规范与 Context 有效，Agent 读取材料或 Accept 预检校验 Context
- **THEN** 相关材料 SHALL 可读，OpenSpec 检查通过；Context 对端缺失时报告声明方和对端。

#### Scenario: 按调用目标回读

- **WHEN** 无关能力的正文不可读，调用方枚举 ID 或读取一组指定能力
- **THEN** 调用方 SHALL 取得能力 ID 或已指定的可读正文；Session 对尚无 Current 的新增能力提供提案，归档回读缺失或空目标时指出该目标。
