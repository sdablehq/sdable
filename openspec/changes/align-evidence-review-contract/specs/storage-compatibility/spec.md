## ADDED Requirements

### Requirement: 复核上下文使用后续 Project 布局转换

统一 Project 数据库 SHALL 在既有 layout 3→4 复核来源链转换之后，通过唯一的相邻 layout 4→5 转换保存复核 Preview 上下文及结构化失败诊断。既有 3→4 步骤身份、Ready 请求来源和 reviewer 关联 SHALL 保留。旧 Review 缺少的 Preview 事实与结构化诊断 SHALL 显式保存未知，不从当前环境、失败文字或聊天补造。所属模块 SHALL 以真实来源格式校验当前记录、历史事件及导入载荷，并在同一事务中提交完整转换与版本；新建数据直接采用当前版本。

#### Scenario: 已有来源链的复核升级

- **WHEN** 精确识别的 layout 4 包含 Ready 请求、reviewer 来源、已完成或失败 Review
- **THEN** 转换 SHALL 保留 requesterSessionId、readyRequestId、原始输入、结论、失败文字及历史顺序，补入未知的 previewContext 与 failureDiagnostic 并提交 layout 5
- **AND** 重新打开及二次启动 SHALL 不重复转换或改写这些事实

#### Scenario: 更早版本沿既有步骤升级

- **WHEN** 受支持的 layout 3 经统一升级入口转换至当前版本
- **THEN** SHALL 先执行原身份的 3→4 来源链转换，再执行 4→5 上下文转换，逐段保持各自真实来源与目标，不覆盖历史迁移身份

#### Scenario: 后置历史载荷失败时回滚

- **WHEN** 当前或历史 Review 的必要来源字段缺失、类型错误，或后置载荷转换及持久写入失败
- **THEN** 本段 SHALL 整体回滚，保留原 payload、layout 4 与来源原件，不留下部分 Review 或部分版本
- **AND** 修复可恢复的写入条件后 SHALL 从最近已提交版本重试，不能重复执行已提交的 3→4 步骤

#### Scenario: 导入和新建使用同一当前格式

- **WHEN** 新建 Project，或按已登记来源导入旧 Project 业务载荷
- **THEN** 新建 SHALL 直接采用当前已登记版本，4→5仅为明确的中间相邻转换；导入 SHALL 复用所属历史转换并保留已知来源和未知上下文，不通过当前 DTO 默认值猜测旧格式


### Requirement: 完整复核及执行结果来源使用后续相邻转换

统一 Project 数据库 SHALL 保留已登记3→4、4→5、5→6步骤的身份和实际历史输出，通过唯一layout 7→8相邻转换接入完整Review结果与本轮新增的结果来源/Accept依据。转换 SHALL 由实际所属payload owner执行，覆盖当前work、历史Review/Action/Ready及已登记导入来源；同一原子边界提交payload与版本，提交后重新读取验证。新建直接使用当前版本。

历史Review无正式Codebase结果 SHALL 保持无结论，旧逐Binding评估、Human接纳、来源、限制和当时环境不得被伪造成新逐R/代码通过。历史ImplementChange缺少实际结果来源Turn及旧Ready请求缺少requesterTurn时 SHALL 保持未知，不从receipt创建者、标题、时间或当前Session补造。旧Accept缺少本轮明确结果快照 SHALL 保留其历史事实而非假装Human曾看过新增结论。

#### Scenario: 历史复核没有独立代码结论

- **WHEN** 精确识别的 materialized-history layout7 包含旧Review、Binding结论与Human接纳
- **THEN** 转换 SHALL 保留原事实并把新增Codebase标为无正式结论，不默认true或false
- **AND** 新规则下必须取得当前精确独立复核，旧数据不得自动授权新Ready

#### Scenario: 历史执行和 Ready 来源缺失

- **WHEN** 历史ImplementChange或Ready请求没有实际结果来源Turn
- **THEN** 转换 SHALL 保留未知关联及原请求者Session，不从其他事实猜补
- **AND** 运行Tab仍可呈现合法attention，聊天不把旧结果归到任意Turn

#### Scenario: 新结果和接受依据重开后保持一致

- **WHEN** 完整Review、当轮环境、真实结果来源以及Human Accept所绑定依据已经保存
- **THEN** 重开后 SHALL 回读相同身份、代码/R结论与限制、定点反馈和来源，二次启动不改写或重复转换

#### Scenario: 历史接受计划在升级后继续恢复

- **WHEN** 受支持的 layout7 中已有未完成的 Human Accept 计划，升级后新呈现依据为未知
- **THEN** 同一持久 command 和 revision 的恢复 SHALL 保留未知依据并遵循既有 Effect 回执、目标 Git 和 Session 关闭条件，不补造代码/R结论或 Human 阅读事实
- **AND** 已完成集成但尚需关闭 Session 的恢复 SHALL 不要求已清理的工作区仍存在，也不得重放已完成集成
- **AND** 新 Accept command SHALL 仍要求当前完整复核依据，不得借历史未知值绕过准入

#### Scenario: 转换失败保留原版本和 payload

- **WHEN** 真实来源格式不符、后置历史转换或事务写入失败
- **THEN** 本段 SHALL 整体回滚，保留原件和来源layout7，不留下部分新结果或来源
- **AND** 恢复只从最近已提交版本继续，不重跑已完成3→4→5→6步骤

#### Scenario: 导入来源精确且无读取回退

- **WHEN** 显式导入已登记旧来源或新建Project
- **THEN** 导入 SHALL 经各自精确历史定义和相邻链，新建直接采用当前格式
- **AND** 正常读取不得用当前DTO默认值猜旧格式，未知来源保留原件并报错


### Requirement: 两种已知 Layout 7 精确转换到统一 Layout 8

Project owner SHALL 以冻结 SQL 结构、Runtime 版本和所属 payload 验证共同识别 materialized-history/Runtime10 与 review-result/Runtime11 两种 layout7。唯一 7→8 SHALL 在同一事务提交数据与版本。前者保留 v2 历史并转换业务与 Runtime；后者保留业务事实与 Runtime11，将 v1 转为唯一 v2 并建立展示投影。旧 6→7 身份 project-unified-v6-to-materialized-history-v7 及清理范围 SHALL 仅用于原 layout6。未知、混合格式 SHALL 拒绝保留原件，正常读取不得增加 v1 双轨。

#### Scenario: 旧结果布局历史转换保留真实身份

- **WHEN** 旧7 v1 ActionStepRecorded 缺少 actionKey
- **THEN** 迁移 SHALL 仅从同 execution 的 ActionStarted.key、ActionSettled receipt.kind 或正式 work_actions.kind 获取真实身份，并验证所有已存在来源一致
- **AND** 不得猜测；仅声明新增格式字段，其他未改 payload 列与正式业务 receipt 保留原字符串，包括空串

#### Scenario: 身份缺失或冲突拒绝旧历史转换

- **WHEN** 同 execution 身份来源缺失、查询失败或冲突
- **THEN** SHALL 在修改前拒绝保留原件与版本，不补造未知 key、不清理历史

#### Scenario: 两种旧布局按提交边界恢复

- **WHEN** 转换写入失败或提交后返回丢失
- **THEN** 失败无部分提交，正式业务回读验证成功后重启从已提交版本继续，二次启动不重复转换
- **AND** layout6 多步升级先保留原6→7限定行为再执行唯一7→8

### Requirement: Evidence 短摘要与 admission 退役经过显式版本转换

Evidence summary、正式 Codebase/Requirement summary 及当前 Binding admission 的删除 SHALL 由实际持久 owner 在施工时核对已登记版本后，登记唯一连续的后续相邻转换。SHALL 复用 StorageUpgradePackage、Host 停写、原子提交、备份及恢复边界，不改写已有步骤身份，不猜定版本号，也不在普通读取中双轨兼容。当前账本、可恢复命令回执、ReviewInput/结果、Accept 依据和实际历史/导入来源 SHALL 逐一按其真实版本处理；冻结历史原件及其摘要 SHALL 按既有历史格式保留，而不被伪造成新契约的生产结果。

旧数据没有作者提交的 summary 时 SHALL 显式为无摘要；旧 contentSummary 只是历史机械截取片段，不得迁为作者摘要。旧来源、Human 接纳、reviewer 结论、Binding 身份及其关联 SHALL 保留在所属历史事实中，当前 Binding 不再携带 admission。未知或冲突来源 SHALL 在修改前拒绝并保留原件。新写入一律遵守新契约，不保留旧输入 Schema、当前 admission 或摘要生成回退。

版本转换 SHALL 保留历史 inputDigest、semanticDigest、原件 contentHash 及其真实格式含义；不得重新生成摘要让旧结果冒充新输入。旧结果的当前适用性 SHALL 由同一 Core owner 按可证明的精确语义输入判定并保留当时规则身份；仅 App 或规则摘要升级 SHALL NOT 撤销已完成正式结果。无法确认输入时明示不适用并允许按新契约取得新复核；不能仅因摘要缺失把历史否定改成通过。已受理且未完成的业务恢复 SHALL 沿原请求与已记录结果继续，不借升级另行授权或重复执行。转换数据与版本 SHALL 在同一原子边界提交并重新回读，失败无部分转换，重启仅从最近已提交版本继续。

#### Scenario: 旧 Evidence 和 Review 缺少作者摘要

- **WHEN** 明确登记的旧来源仅有自动 contentSummary、长 reason 或旧 admission
- **THEN** 转换 SHALL 将作者 summary 标为缺失，保留完整材料、既有来源、历史接纳与正式结论，当前模型移除 admission
- **AND** 重开后 SHALL 可按当时版本回读历史，旧截取文字不冒充新摘要，既有不利结论不丢失

#### Scenario: 快照与回执身份经过版本转换

- **WHEN** 已保存 ReviewInput、Review、Accept 依据或提交回执包含旧 Binding 格式
- **THEN** SHALL 按实际所属历史定义处理其输入、结果和引用，保留历史摘要及原请求身份，不把旧结果冒称为按新规则评审；已完成结果仍按精确输入判断适用性，不因规则版本差异自动失效
- **AND** 已提交操作的回执重读及未完成恢复 SHALL 不重复执行，当前读取不得靠兼容旧 admission 填充当前 DTO

#### Scenario: 转换失败后恢复及二次启动

- **WHEN** 相邻转换在任一 payload 或版本写入失败，或提交后发生进程中断
- **THEN** 未提交步骤 SHALL 整体回滚，已提交步骤 SHALL 可重新回读，恢复只从最近已提交版本继续
- **AND** 二次启动 SHALL 不重复转换、不丢失来源、summary、Binding 或原件引用；未知来源不得补默认值

#### Scenario: 新提交与历史读取分别验证

- **WHEN** 升级后 Agent 新提交 Evidence 或完整正式复核，并从 Human 详情及 Agent 目录回读
- **THEN** SHALL 严格接纳新 summary 契约，同源回读且当前 DTO 无 admission 或 contentSummary 回退
- **AND** 真实来源多步升级、故障重启、业务回读、原生 App 与真实 Agent 证据 SHALL 分别记录；fixture 不替代原生或 Agent 验证
