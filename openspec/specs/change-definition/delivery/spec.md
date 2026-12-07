# change-definition/delivery Specification

## Purpose

规定 Host 如何将明确确认的版本交付给原 Change，并依据原命令回执恢复中断的保存。创建 Draft 后的物化、文件冲突及回传中断都可按原目标与回执分别核对。

## Requirements

### Requirement: 保存命令交付同一份已确认材料

Host SHALL 直接使用已接纳命令的精确版本及材料交付给所属 Change。已登记方案的保存不要求再派发 Provider、开启 Turn 或重复取得 Human 批准。Change Authority 持有创建命令及 Change 身份；同一次保存只绑定该目标。正式结果来自权威提交及对应回执。从已确认 Plan 或已完成清理的 Cancelled 方案创建独立 Draft 时，Host SHALL 按该请求的固定目标提交校验所选正文，为新 Draft 保存本次推导的 Definition 和 Requirements。

#### Scenario: 建立 Draft 后物化失败

- **WHEN** 从 Plan 或 Cancelled 创建的命令已经建立 Draft，后续文档写入、校验或提交失败
- **THEN** 系统 SHALL 保留创建回执、Change 身份、命令、材料和具体失败。恢复先核对已成立效果，仅沿该命令向原目标续做；原材料不可读或目标冲突时拒绝并保留现场。每次 Authority 写入核对原 revision 或同命令的部分回执；保留并发产生的较新修改。未确认的新版和更广的写入范围均须另行确认。

#### Scenario: 提交已完成而回传或步骤结算中断

- **WHEN** Authority 已提交 Definition，而 Action 或观察端仍显示处理中或结果未知
- **THEN** 系统 SHALL 返回原持久命令的 Change revision、Definition fingerprint 和 Requirements。当前保存仅就地结算一次自己的 Action；展示失败保留诊断，读取或重放不为成功回执补写展示，也不重复冻结或创建 Change。没有成功回执且原 owner 已消失时，明确重试才沿原命令继续。

#### Scenario: 已批准修订仍有文档待交付

- **WHEN** 文件投影失败或结果未知，原确认仍可证明
- **THEN** 系统 SHALL 保留原决定、目标与未完工作，按原绑定核对实际写入基础。冲突不得覆盖外部变更，恢复成功后仅结算原投影。工作区消费时点由相应协议决定。

#### Scenario: 用保留的方案在相同材料上创建独立草稿

- **WHEN** Human 从 Cancelled 选择原本有效的完整方案，目标提交及影响校验的输入与原方案相同
- **THEN** 新 Draft 获得独立身份、当前适用的方案和属于自己的要求；校验结果与新草稿绑定，用户无需再次保存。来自原 Change 的执行状态和准备标记不随正文带入。

#### Scenario: 保留的正文需要修订

- **WHEN** 新草稿已建立，Cancelled 提供的正文在本次目标材料上得到确定的校验拒绝
- **THEN** 保留来源原样、新草稿可读的正文、创建回执和校验问题，沿新草稿修订。材料或工具失败而无法取得结论时，记入原故障并支持沿原命令恢复同一目标。

### Requirement: Definition 保存进度覆盖真实工作与文档层级

Human 确认后的完整 Definition 保存 SHALL 复用原 Host 命令、DefineChange Action 与受管进度合约。各步骤 SHALL 围绕实际执行职责上报开始、结果与诊断；进入临时材料归属恢复、资源准备及 worktree 创建之前 SHALL 使所属准备步骤可观察为进行中，准备完成 SHALL 以真实准备结果为依据，SHALL NOT 仅在后续读取 OpenSpec 目录时补报准备开始。排队或尚未取得执行归属时 SHALL 保留实际命令状态，不提前显示步骤已开始。

#### Scenario: 准备 worktree 的真实开始可观察

- **WHEN** Description 核对已完成，保存 owner 将进入材料归属恢复、使用保护或实际 worktree 准备
- **THEN** 所属准备步骤 SHALL 在这些工作发生前发布进行中，并在真实准备及必需目录读取完成后结束
- **AND** 准备变慢或失败时 SHALL 持续归属于该阶段并保留具体原因；界面 SHALL 不依赖后续 OpenSpec 目录读取才能显示准备开始

#### Scenario: 文档写入归属于同一父步骤

- **WHEN** 同一完整方案初始化 OpenSpec Change，并写入实际的方案文档，其中可以有零个、一个或多个 capability 的 Spec 差量
- **THEN** 这些真实工作 SHALL 由同一写入父步骤及其子步骤表示，沿同一受管边界接纳和结算；Specs SHALL 能展开定位实际 capability
- **AND** 父步骤的开始、结束及失败 SHALL 由其真实责任结算，不创建额外 Action、不要求 Agent 维护层级、不以父步骤完成作为子步骤开始条件
- **AND** 方案目录初始化与该版本实际产物的写入 SHALL 归属于同一“写入方案”父步骤，使用现有可选父子节点、受管执行与共享投影。每类文档及实际 capability 的写入 SHALL 可作为真实子步骤定位；父节点 SHALL 不凭子项计数自动完成。没有 Spec 差量时 SHALL 保留真实无差量结果，不虚构文件写入。校验、Requirement 派生、临时材料收束、Core 持久提交和回执结算 SHALL 仍由各自现有 owner 执行，并由所属真实阶段或失败收束诊断保持可观察；不得在后台实际工作期间仅留下已完成前一步和未开始后一步，或以界面计时补齐缺失阶段。

#### Scenario: 无 Spec 差量或单个文档写入失败

- **WHEN** 方案没有 Spec 差量，或某个实际文档子步骤写入失败
- **THEN** 无差量 SHALL 表达真实无写入内容；失败 SHALL 关联准确文档及原结构化错误，依赖工作 SHALL 按原执行规则保持未执行或受阻
- **AND** 不存在的文件 SHALL 不显示为已写入，部分写入 SHALL 不形成正式 Definition；所属临时材料仍 SHALL 按原规则收束

#### Scenario: 文档完成后的验证提交与收尾

- **WHEN** 文档子步骤已结束，而 strict 校验、Requirement 派生、临时材料清理、Authority 提交或 Action 回执结算仍在执行
- **THEN** 对应实际阶段 SHALL 保持可观察，整体 SHALL 不提前显示保存成功；失败时 SHALL 保留主结果与适用的次生处理诊断
- **AND** Authority 已提交后发生回执或观察失败 SHALL 依据精确命令回执恢复，不撤销或重复已成立的 Definition

#### Scenario: 创建 Draft 前可观察本次执行

- **WHEN** Host 已接纳所见方案版本并即将执行 Draft 创建，此时尚无新 Change 身份
- **THEN** Host SHALL 按原命令发布含“创建 Draft”及已知后续保存步骤的进度。实际创建开始和结果由创建 owner 报告；创建失败定位于该节点，成功后同一次操作继续向回执中的 Draft 保存方案。

#### Scenario: 新建 Draft 的部分成功与已有 Draft 保存

- **WHEN** Project 已持久创建 Draft 但方案物化失败，或已有 Draft 正在保存完整方案
- **THEN** 前者 SHALL 保留真实 Change 身份及原保存恢复入口，后者 SHALL 只显示实际保存职责
- **AND** OpenSpec 目录初始化 SHALL 不冒称 Core Change 创建，失败重试 SHALL 不再创建另一个 Draft
- **AND** Project 的 Core Draft 创建回执与临时目录中的 OpenSpec Change 初始化 SHALL 保持不同含义。文档写入成功、资源清理成功或子步骤全部完成 SHALL NOT 单独表示 Definition 已保存。完成、失败及恢复 SHALL 遵循「保存命令交付同一份已确认材料」与 change-definition/temporary-material 的「Definition 临时材料由所属执行收束」与既有受管父子进度规则。新执行 SHALL 使用新的责任层级；真实旧执行 SHALL 保留其原计划、身份、结果与已知时间，由精确历史生产者规则读取和恢复，SHALL NOT 从当前计划补造历史父子关系或执行事实。

#### Scenario: 子步骤更新后父步骤结算与重连

- **WHEN** 子步骤接纳或结果更新已经推进同一执行的 revision，随后父步骤结束，或消费者断线后重读
- **THEN** 父子结算 SHALL 使用现有受管更新顺序并保留子步骤事实，不能用父步骤开始时的过期 revision 覆盖或拒绝合法子步骤结果
- **AND** 重连、展开及读取 SHALL 恢复同一执行的真实层级、状态和诊断，不重放写入或重新派发 Agent

#### Scenario: 旧平铺记录的读取与原命令恢复

- **WHEN** 系统读取由旧 Definition 生产者实际持久化的平铺计划，或 Human 显式重试其中未完成的原保存
- **THEN** 系统 SHALL 精确识别该历史计划并保留原步骤、命令、确认与材料身份；恢复 SHALL 复用同一保存实现及已有回执，不重复已提交业务效果
- **AND** 新命令 SHALL 只生成新的责任层级；历史记录 SHALL 不被改造成虚构的已执行父子计划，未知计划 SHALL 保留原件并报告具体错误

#### Scenario: 交付包含自定义产物的已确认版本

- **WHEN** 已确认方案包含外部工作流声明的 review.md，保存后中断或重启
- **THEN** Host SHALL 按原版本路径和原文完成 Change 目录物化，并用既有回执恢复同一次操作。普通方案文件随 Change 归档；行为 Spec 和 Sdable 声明沿各自已有发布路径处理。
