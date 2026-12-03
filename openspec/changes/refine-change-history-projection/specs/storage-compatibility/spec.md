## MODIFIED Requirements

### Requirement: 数据升级显式准入并在备份副本上完成

Host SHALL 在业务反序列化、句柄开放和所属后台工作前预检实际格式，并为精确识别、声明支持且可无损转换的来源自动准入绑定来源、执行器和目标的明确计划，无需 Human 逐项确认。执行 SHALL 停止受影响写入并取得有效排他 lease，在一致可恢复备份完成后，由所属存储的事务或完整暂存替换完成单步转换、验证及发布；SQLite 数据与版本可以在同一事务中提交，文件类型 SHALL 使用完整暂存结果。未知、损坏、未来版本、无法证明归属、计划失效或无法安全停写 SHALL 阻塞所属范围。自动准入 SHALL NOT 授权删除业务记录、推断业务决策或执行备份恢复。

首次对外发布前，已在专门 Change 中明确批准、限定精确来源和展示记录范围的一次开发期历史基线清理 MAY 随该登记步骤准入；它 SHALL 明示有损范围，复用上述备份、停写和发布边界，且 SHALL NOT 扩大为普通自动升级的删除授权。

#### Scenario: 执行已确认的升级计划

- **WHEN** Host 预检生成受支持的无损升级计划且准入重验通过
- **THEN** 执行器 SHALL 在租约下重验来源，先备份再转换，使用包含 WAL 已提交内容的一致 SQLite 备份，且 SHALL NOT 等待 Human 选择内部 Store
- **AND** 旧集合发布与恢复计划 SHALL 保留原身份与步骤；新逐版本执行 SHALL 每步以正式数据重新确认已提交版本；迁移函数 SHALL NOT 运行 Provider、网络操作或推断业务决策

#### Scenario: 来源变化或暂存转换失败

- **WHEN** 计划生成后来源发生变化，或备份/转换/目标校验失败
- **THEN** 系统 SHALL 拒绝发布并保留原数据与具体诊断
- **AND** 已知损坏 SHALL NOT 被默认值覆盖；重新执行 SHALL 先验证原计划仍适用

#### Scenario: Project 停写期间的新 Session 队列操作

- **WHEN** Project 维护已安装停写 fence，新的 Human 队列修订、恢复或后台待发消息 claim 尝试进入
- **THEN** Host SHALL 拒绝这些新操作，且已进入的队列写入 SHALL 在关闭存储句柄前完成
- **AND** 已执行 Turn 的结清回执 SHALL 保留原恢复路径，不得因停写而丢弃

#### Scenario: Project 停写覆盖尚未派发的子代理

- **WHEN** Project 维护安装停写 fence 时，子代理初始请求或 follow-up 已持久化，但对应 Turn 尚未登记为活动执行
- **THEN** Host SHALL 先使用 Session 所有者的取消路径关闭父级准入，再收口该父级下已接纳的未派发请求并持久记录结果
- **AND** 维护 SHALL 在这些请求与已登记 Turn 均完成收口后关闭业务句柄；收口失败 SHALL 阻塞发布，迟到派发 SHALL 拒绝，不得依赖下次启动补结清

#### Scenario: 已登记配置锁随原始集合保留

- **WHEN** 受支持的旧 Project 包含由其已发布配置写入协议产生的锁文件
- **THEN** 执行器 SHALL 仅识别该数据库与已登记配置类型对应的精确普通空锁文件，在原始集合和备份中保留它们，并继续同一升级或恢复请求
- **AND** 新激活集合 SHALL 由实际写入 owner 重新取得锁；未知名称、不同数据库或类型、非空文件、目录和链接 SHALL NOT 被宽泛锁文件规则放行

#### Scenario: 已发布 Project 保留准备与导入元数据

- **WHEN** 受支持的 Project 来源包含由原发布流程生成的 `preparation.json` 或 `import-plan.json`
- **THEN** 执行器 SHALL 按其原发布协议验证结构、Project 身份及 publication 身份；导入回执 SHALL 只属于原显式导入发布
- **AND** 一致备份 SHALL 保留这些文件的原始 bytes；升级或显式恢复 SHALL 使用新激活身份，不将原发布元数据复制成新集合的恢复权威
- **AND** 已完成备份而尚未发布的请求 SHALL 经同一维护回执续做，第二次启动 SHALL 不重复转换

#### Scenario: 发布元数据损坏或来源含未知条目

- **WHEN** 发布元数据结构损坏、身份不符、路径不安全，或来源包含未登记条目
- **THEN** 系统 SHALL 拒绝发布并保留来源、已有备份及原维护身份，返回具体诊断
- **AND** SHALL NOT 按文件名跳过损坏内容、删除未知条目或用默认值重建元数据

#### Scenario: 首次运行与缺失旧数据分开判断

- **WHEN** 数据路径缺失但存在原 Project 登记、激活身份、退役屏障或未结清维护回执
- **THEN** Host SHALL 识别离线、缺损或待恢复并保留身份，SHALL NOT 按首次使用创建空库
- **AND** 只有来源检查证明首次使用时 SHALL 创建当前格式的初始状态

### Requirement: 升级与恢复保持既有业务事实

迁移 SHALL 保持项目归属、业务身份、顺序、精确历史内容和命令回执，不得制造确认、执行或接受事实。被摘要或签名引用的原始 bytes SHALL 保持可核验。默认兼容性 SHALL 只提供向前升级；备份恢复 SHALL 是 Human 明确选择范围和备份的数据替换操作，不能由自动升级失败隐式触发。

唯一限定例外为首次发布前已明确批准并登记的一次开发期展示历史基线清理：它 MAY 删除该来源范围内的展示事件及派生索引，但 SHALL 保留业务对象、原决策、命令结果、恢复请求和原始备份；此例外 SHALL NOT 适用于新基线后的一般迁移或正常读取。

#### Scenario: 迁移历史与完整对象

- **WHEN** 对象、事件、材料和完整命令结果被转换到新工作格式
- **THEN** 目标 SHALL 保留可核验的原始内容、身份、关系与决策事实
- **AND** 无法无损转换的输入 SHALL 阻塞；历史缺口 SHALL NOT 被猜测填补

#### Scenario: 旧程序打开新数据或恢复备份

- **WHEN** 旧程序遇到更高版本，或 Human 选择恢复先前备份
- **THEN** 旧程序 SHALL 拒绝写入；恢复 SHALL 明示升级后写入会被替换并还原完整一致集合
- **AND** 恢复 SHALL 分配新快照/激活身份，不得混合旧库和新配置；未完成请求或应用准备代次回滚不满足原执行器约束时 SHALL 要求匹配的恢复环境；已完成 Project 备份 SHALL 按原计划、回执和快照验证后重建当前目标，不恢复旧布局后再循环升级

#### Scenario: 迁移包含未决 Agent 与子任务记录

- **WHEN** 来源包含已接纳未派发请求、未知投递、执行中断或未结清业务回执
- **THEN** 转换 SHALL 保持身份、原结果与已有恢复语义，由新版既有领域消费者处理
- **AND** 格式升级 SHALL NOT 重发 Provider 请求、伪造终态、丢弃请求或推断 Human 确认

## ADDED Requirements

### Requirement: 未发布历史摘要切换使用明确的开发期基线

本 Change SHALL 将当前 Project layout 6 的旧展示历史切换为 layout 7 的物化历史基线，并将新生产历史事件格式从 1 提升到 2；正式合入前 SHALL 核对目标版本仍未被其他已合入步骤占用，若发生占用 SHALL 修改本 delta 与唯一连续登记后再施工，SHALL NOT 使用同一版本表示不同格式。该步骤 SHALL 在历史 owner 与 Project 存储 owner 的既有停写、备份、单步事务及完整集合发布边界内执行。

允许清理的集合 SHALL 仅为来源中的 change_history_events、change_history_imports 及旧派生展示索引，包括旧 ChangeDeleted 展示事件；SHALL NOT 清理 Change、Action、Session、原决策、命令回执、cleanup / 外部请求、材料、配置或其他业务数据。每条保留的历史流 SHALL 保留身份及 lastSequence，historyVersion 增加一次，completeFromSequence 设为旧 lastSequence 加一并标明更早有缺口；该数值表示新覆盖下界，不要求它已经对应真实事件。SHALL NOT 新造 ChangeCreated、ImportedBaseline、ChangeDeleted、开始、结算或 Human 决定来填补空历史。

旧展示历史 SHALL 不回填、不兼容读取，不在首次打开时全量重放；新建数据库 SHALL 直接创建目标格式。新基线之后的原事件和投影 SHALL 继续遵守正常原子提交、不可覆盖及版本规则。原始备份 SHALL 保持，恢复 SHALL 只经已有显式备份恢复合约；本步骤 SHALL 不引入自动恢复、后台重建或普通读取修复。

#### Scenario: 支持来源只清理旧展示历史

- **WHEN** 已精确验证的 layout 6 来源执行登记的 6 到 7 步骤
- **THEN** 执行器 SHALL 在一致备份后原子创建摘要关系、清理限定旧展示记录并提交 layout 7，各流序号不归零且历史版本只增加一次
- **AND** 完整业务对象、历史决策源、幂等结果、配置、材料引用及待处理请求 SHALL 保持；不得把展示清理扩张为重置 Project

#### Scenario: 清理或新结构提交失败

- **WHEN** 新表创建、旧记录清理、目标验证或提交任一环节失败或进程在提交前中断
- **THEN** 正式来源 SHALL 保持上次完整版本和内容，既有维护回执与备份 SHALL 保留
- **AND** 重试 SHALL 依原请求与正式版本继续，不发布部分清空的历史或混合结构

#### Scenario: 已提交后响应丢失与二次启动

- **WHEN** layout 7 已提交或发布，但响应丢失，随后重启并已有新历史产生
- **THEN** Host SHALL 从正式版本及原维护合约识别已提交步骤，不再次清理历史或提升历史版本
- **AND** 新历史及其摘要 SHALL 保留，第二次正常启动 SHALL 不重复转换

#### Scenario: 基线之前的已完成删除重放

- **WHEN** 基线前 Delete 已完成且 Change 为 Cancelled，旧展示事件已由本步骤清理，原删除请求再次到达
- **THEN** 所属命令消费者 SHALL 返回保留的原业务结果，不新增 ChangeDeleted、重新清理资源或恢复历史
- **AND** 后续 Remove SHALL 仍按既有准入清除对象与新摘要关系；迟到 Action 写入 SHALL 继续拒绝

#### Scenario: 历史格式验证不随目标版本漂移

- **WHEN** 当前目标提高到 layout 7，同时检查受支持的旧布局、中间转换结果或已完成备份
- **THEN** 各来源 SHALL 由其冻结格式与实际版本校验；layout 6 的 Session 18 SHALL 不因目标提高而按 Session 17 验证，旧 schema SHALL 不被新增摘要表要求污染
- **AND** 既有相邻步骤输出、历史回执和 checksum SHALL 保持；未知来源、未知事件格式或缺失步骤 SHALL 拒绝而不套用当前类型默认值

#### Scenario: 新建数据与清理后缺口读取

- **WHEN** 全新 Project 创建目标数据库，或原 Project 完成基线清理后首次读取历史
- **THEN** 新 Project SHALL 直接使用目标格式且不伪造迁移；清理后的流 SHALL 显示真实覆盖缺口与空主线，不补造业务事件
- **AND** 基线后新事实 SHALL 从保留的序号继续并在同事务形成摘要，旧客户端游标 SHALL 因历史版本变化而拒绝
