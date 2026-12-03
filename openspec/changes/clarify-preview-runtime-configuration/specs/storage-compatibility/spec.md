## ADDED Requirements

### Requirement: 空服务 Node 基础通过相邻 Runtime 转换明确表达

Runtime owner SHALL 将AttemptRuntimeBasis.node_runtime_basis扩展为可选身份，新创建的空有效服务图 SHALL 记录None表示不适用，不要求Node安装、不生成伪版本或伪digest。非空实际Service执行仍 SHALL 使用真实Node基础；空图的选择不因之后Node配置变化而重新冻结。

runtime10→11 SHALL 使用冻结10来源定义精确校验，再将每个历史String显式保留为Some(原字符串)，包括空服务图和空字符串。旧来源字段缺失、null或错误类型 SHALL 继续按原10格式拒绝，不得由可变current reader补默认或放宽。历史非空Some空字符串仅保留原记录未有Node身份的事实，不补当前Node也不赋执行资格；历史空图由其空effective_services判定Node不适用。

转换 SHALL 保留既有Basis digest、runtimeRevision、Binding.runtimeBasisDigest、Capture.verificationBasis及Evidence材料身份，不重新计算或重写历史观察。既有9→10转换的实际输出与步骤身份保持，其来源与目标验证不依赖本轮可变RuntimeStore类型。

Project layout7→8的统一SQLite发布 SHALL 是本次runtime10→11唯一物理执行者：精确 materialized-history layout7 来源在同一事务调用runtime owner converter并提交业务payload、runtime版本11与layout版本8；精确 review-result/runtime11 layout7 来源 SHALL 原样保留其已转换Runtime。StorageUpgradePackage/Host串行计划登记唯一7→8物理步骤，按正式版本与实际格式重读确认，不伪造旧11来源的10→11义务；新建直接使用当前版本。

#### Scenario: 新空图不需要 Node

- **WHEN** 新Attempt选择和有效服务图均为空
- **THEN** SHALL 保存Node不适用的None和真实空Basis，不探测或要求可执行Node来伪造身份
- **AND** 不创建虚构Service/Preview，真正需要Node的其他工具仍经过各自准入

#### Scenario: 历史空图与真实摘要保持

- **WHEN** runtime10含空图Basis及原nodeRuntimeBasis字符串
- **THEN** 转换 SHALL 保存Some原值与原digest，普通重开、恢复及Node变化仍保持空选择；显式再次运行可按 configure-services-for-next-run 重新采纳，转换自身不改写历史选择
- **AND** 不修改相关Capture/Evidence基础，不因版本变化撤销真实历史观察

#### Scenario: 历史非空 Node 事实不被猜测

- **WHEN** 非空图历史Basis的nodeRuntimeBasis为真实字符串或显式空字符串
- **THEN** 两者 SHALL 原样保留为Some；后者不被猜成当前Node也不自动形成运行资格
- **AND** 真正启动仍依据既有有效基础、资格及停止后重新冻结规则

#### Scenario: 非法来源保持原件

- **WHEN** runtime10字段缺失、null、非字符串、owner冲突或结构不符合冻结来源
- **THEN** 转换 SHALL 明确失败并保留原payload/版本，不用current Option反序列化吞掉错误

#### Scenario: 多段升级只执行各自转换一次

- **WHEN** 支持来源经runtime9→10及Project旧layout到6，保留既有layout6→7展示基线后再执行layout7→8
- **THEN** 9→10 SHALL 保持原诊断扩展语义，materialized-history来源的layout8事务只调用一次10→11转换
- **AND** 提交后重开与二次启动依据layout8/runtime11，不重复执行已提交步骤

#### Scenario: 两个版本与 payload 同时提交或回滚

- **WHEN** layout7→8转换已处理部分Review或runtime数据但后续写入失败
- **THEN** 事务 SHALL 整体回滚至layout6/runtime10，原Review、Basis、Capture及来源保持
- **AND** 恢复后从最近提交版本重试，成功回读全部业务不变量与两个正式版本
