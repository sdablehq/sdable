# spec-catalog/current-projection Specification

## Purpose

按项目内的完整能力路径定位 Current 规范文档，向阅读器、方案和覆盖消费者提供可重读的原文及官方行为投影。

## Requirements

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

### Requirement: Current 语义来自项目绑定的官方投影

规范目录 SHALL 通过受管 OpenSpec 的官方 JSON 按完整能力路径提供 Requirement 与 Scenario 的标题、正文及源顺序。整库读取须对应同一次观察的文档集合、内容和项目解释上下文。单文档语义读取 SHALL 仅针对所属项目及所选完整文档 key，按目标文件和项目解释上下文验证本次投影，无需枚举或解析其他 Current 文档。物理清单保留的原文用于精确取材，语义投影可重建，不持久化为第二内容权威。

#### Scenario: 检查包含多个 Requirement 和 Scenario 的 Spec

- **WHEN** 消费方检查具有多个 Requirement 和 Scenario 的 Current Spec
- **THEN** 返回该完整能力键的官方 Requirement 和 Scenario，保留各自标题、正文和源顺序

#### Scenario: Spec 文件内容在两次检查之间变化

- **WHEN** 文档在两次检查之间变化
- **THEN** 后一次语义读取使用变化后的权威文件；若投影期间材料发生变化，读取失败，可按当前材料重新读取

#### Scenario: Current Spec 语义 runtime 不可用

- **WHEN** 物理清单非空而受管入口不可用，或官方投影无法取得相符身份的有效结果
- **THEN** 返回运行时或投影失败及其诊断，不以空目录、旧正文、本地 Markdown 解释或全局 CLI 替代；空清单可直接返回

#### Scenario: 按完整文档 key 读取一份语义详情

- **WHEN** 项目有两份不同路径的同名叶子，调用方选择其中一份
- **THEN** Catalog SHALL 仅对所选目标取得官方语义，冷缓存时仅执行该目标的一次 `show`；另一份文件解析失败不影响本次读取
