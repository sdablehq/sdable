## MODIFIED Requirements

### Requirement: 迁移步骤不可变且随拥有格式的发布物交付

受支持的数据升级 SHALL 由唯一身份、owner、来源、目标及确定顺序的步骤和所属格式验证器组成。步骤身份与来源/目标契约 SHALL 稳定；已有源码摘要仅保留为历史审计数据；新执行 SHALL 不计算源码指纹，既有序列化 checksum 字段 SHALL 使用空字符串，SHALL NOT 作为构建、升级准入、续做、正常打开或备份恢复的冻结条件。业务兼容性 SHALL 由已登记支持链、正式数据版本和实际读者验证确定。兼容性清单 SHALL 从模块声明生成并随拥有格式的发布物交付，不依赖临时下载脚本或双轨业务 Store。

#### Scenario: 已发布步骤被修改或迁移链缺失

- **WHEN** 构建或执行检测到已登记步骤身份、owner、来源或目标契约被替换，或支持链缺失、分歧、循环
- **THEN** 系统 SHALL 拒绝发布或执行并标明问题
- **AND** 只改变源码、文件位置、测试装配或审计摘要而保持转换契约的改动 SHALL NOT 被此门禁拒绝；真实数据合约变化仍 SHALL 按所属格式版本登记转换

#### Scenario: 发布兼容性能力

- **WHEN** 发布物宣称支持一组历史数据格式
- **THEN** 发布物 SHALL 包含对应的执行器、稳定步骤身份、来源/目标与实际转换验证依据
- **AND** Host SHALL 在业务前使用发布物内的维护执行器；正常业务 Store 的 open/load SHALL NOT 隐式兼容或转换旧 Store

#### Scenario: 新执行器取代旧目标转换

- **WHEN** 已精确登记的历史集合适配器需要由新身份步骤将其来源转换至明确目标，旧步骤仅供已有回执核验
- **THEN** 清单 SHALL 分开登记当前可执行步骤与历史步骤，并保留其稳定身份、来源和目标；新生成清单的 checksum 为空，已有持久回执、历史记录和发布锁中的审计值 SHALL 原样保留
- **AND** 当前受支持来源 SHALL 仍具有唯一完整执行链；已登记数字版本之间 SHALL 继续执行相邻转换，不得据此跳步；历史步骤 SHALL NOT 被新执行器冒用或被当作当前可执行路径


#### Scenario: 已完成数据打开不依赖历史执行器源码

- **WHEN** 已完成迁移的数据通过所属版本、归属和实际读者验证，但回执中的执行器源码摘要与当前构建不同
- **THEN** Host 和 Bundle SHALL 打开正式数据，不因该审计摘要重复转换或阻塞
- **AND** 原请求、历史摘要及业务事实 SHALL 保留；未完成维护与恢复仍 SHALL 按所属请求和发布阶段处理

#### Scenario: 未完成升级按原请求跨源码改动续做

- **WHEN** 维护中断后当前构建仍登记相同的步骤身份、owner、来源/目标及顺序，且原请求、实际来源与备份验证通过
- **THEN** 执行 SHALL 使用原请求和既有恢复原语继续，不比较历史执行器源码摘要与当前源码
- **AND** 未发布转换 SHALL 从已提交来源重新构建；已持久目标 SHALL 依据实际版本、目标身份与发布阶段结清，不重复转换或混用部分结果
- **AND** 原请求本身的材料绑定 SHALL 使用原请求所记录的字段验证，不以当前审计摘要重算旧请求身份

#### Scenario: 显式恢复不依赖当前转换源码

- **WHEN** 已授权恢复指定原升级请求，原备份、被替换目标、作用域和发布状态均满足既有恢复契约
- **THEN** 恢复 SHALL 接纳历史执行器摘要不同的回执，并使用原备份完成恢复
- **AND** 备份损坏、目标存在未授权的新写入、错误请求或不支持格式 SHALL 继续拒绝；恢复 SHALL NOT 回写旧摘要或自动补造新确认

### Requirement: 未发布升级请求可显式中止并重新规划

Project 升级 SHALL 保留原计划身份、步骤身份与来源/目标契约。Human 或受授权的离线维护操作 MAY 指定唯一请求，结清已备份但未发布、原步骤契约已不受支持或执行器不可用的失败尝试。Core SHALL 在排他 writer lease 下核验原计划自身身份、回执绑定、原激活集合及一致备份，只有 phase 为 backedUp、正式来源及备份与记录一致且旧集合尚未移出时，才将原回执标记为 aborted。此操作 SHALL NOT 改写原计划、原 checksum、业务数据或备份，亦不得伪装成 Completed 或备份恢复。

#### Scenario: 执行器变化后的未发布请求显式中止
- **WHEN** 显式离线操作指定 backedUp 请求且当前已登记步骤契约不能继续原计划（仅源码摘要变化不构成此条件），Core 核验唯一待决请求、原激活身份、来源及备份校验和一致且未进入集合移动
- **THEN** Core SHALL 原子持久化 aborted 终态，原计划、备份和暂存证据 SHALL 保留
- **AND** 普通准备 SHALL 从原来源生成绑定当前受支持步骤契约的新请求，SHALL NOT 复用已中止身份或修改旧 checksum

#### Scenario: 缺少未发布证明时拒绝中止
- **WHEN** 请求仍为 preparing、已 sealed/completed、原计划身份不一致、来源或备份变化/缺失、存在集合移动、多个待决请求、路径不安全或无法取得 writer lease
- **THEN** 中止 SHALL 拒绝并保留原回执及所有来源，SHALL NOT 删除维护文件、恢复旧库或放松原续做校验
- **AND** 当前步骤身份、来源/目标和顺序仍匹配时 SHALL 要求按原请求重试，不制造相同身份的新尝试

#### Scenario: 中止回执提交中断与重复操作
- **WHEN** 中止操作在持久回执写入前后中断或响应丢失
- **THEN** 重试 SHALL 读取原持久状态；backedUp SHALL 重验全部前提，aborted SHALL 幂等返回原终态
- **AND** 即使后续新请求已经发布，旧 aborted 身份 SHALL 不再参与待决恢复且不得重新发布；其备份 SHALL 不被标为已完成升级备份

#### Scenario: 新尝试发布后再次打开
- **WHEN** 经中止原尝试后由当前执行器完成新请求
- **THEN** 新请求 SHALL 完成既有备份、转换、目标校验及集合发布，旧请求与备份 SHALL 保持可审计
- **AND** 再次打开 SHALL 不重复迁移，治理事实及确认依据 SHALL 由既有目标校验与回读证明；离线副本成功 SHALL NOT 被表述为正式项目或原生 Agent 验收


### Requirement: 会话所有权转换保留治理依据并退役正文副本

会话所有权转换 SHALL 在明确版本化的 Project 维护中执行，使用现有停写 lease、一致备份、暂存验证和原请求发布机制。转换 SHALL 保留 Session/Turn/Provider 路由、输入指纹、命令及 Action 回执、未决交付和可证明的治理依据；旧完整正文仅保留于升级备份，正常加载 SHALL NOT 兼容读取或回退。该规则 SHALL NOT 允许删除正式数据来完成开发验证。

#### Scenario: 旧布局转换并再次打开

- **WHEN** 已登记旧 Project 布局完成来源验证
- **THEN** 执行器 SHALL 提取独立 Review、交互、委派及轻量锚点，逐项验证身份、摘要、顺序、未决输入、外键与完整性后发布当前库
- **AND** 重新打开与第二次启动 SHALL 不再次转换、不恢复普通 Transcript 表，Authority 与配置内容保持不变

#### Scenario: 旧治理材料无法归属

- **WHEN** 已确认提案缺少原材料、回执引用无法配对、格式未知或转换验证失败
- **THEN** 执行器 SHALL 拒绝发布并保留来源与备份和具体诊断
- **AND** SHALL NOT 猜测 Human 决策、造空 Store 或将未绑定历史材料变成当前可确认提案

#### Scenario: 旧交互缺少可选展示锚点

- **WHEN** 已识别旧交互未保存 `assistantEventId`，但 Host 生成的请求身份严格符合 `input:<完整 Turn ID>:<十进制计数器>`
- **THEN** 转换 SHALL 从请求身份精确提取 Turn ID，并验证该 Turn 存在且属于原 Session；Turn ID 内的冒号 SHALL 保留
- **AND** 转换 SHALL 保留请求与事件身份、顺序、原回答和已有问答配对，仅作为 `LegacyRendered` 历史事实；缺失的展示锚点 SHALL 保持缺失，不推断位置或重放为权限/Provider 响应

#### Scenario: 早期交互直接保存回答正文

- **WHEN** 已识别的旧 Host 交互没有 Parts，回答原文直接保存在事件 content，且请求身份能证明同 Session 的来源 Turn
- **THEN** 转换 SHALL 原样保留该正文为 `LegacyRendered`，使用中性的交互类型标记，不从回答文本推断 Questions、Form、URL 或 Permission
- **AND** 仅含已知预定义标题却没有回答 Part、正文为空或归属不能证明时 SHALL 拒绝；SHALL NOT 用标题充当丢失的回答

#### Scenario: 旧交互来源冲突或无法证明

- **WHEN** 请求身份中的 Turn 与已有 `assistantEventId` 归属冲突，或身份格式、计数器、Turn 存在性、Session 归属无法验证
- **THEN** 转换 SHALL 拒绝发布并保留来源、备份及具体交互诊断，SHALL NOT 按时间、相邻事件、最近 Turn 或正文猜测来源
- **AND** 没有 Host 编码请求身份时，已有明确展示锚点 MAY 证明同 Session 的唯一 Turn；存在的错误或冲突依据 SHALL NOT 被另一依据静默覆盖

#### Scenario: 历史 Review 的旧意图字段显式转换

- **WHEN** 已识别的旧 Session Review 使用历史 version 1 的 `contract` 字段，且原提案、完成 Turn、Human 确认与材料依据可验证
- **THEN** 离线转换 SHALL 将该顶层字段明确映射为 `description`，保留其字符串与全部文档、身份及确认依据，原始历史材料保留在备份
- **AND** 同时含有 `contract` 与 `description`、未知字段、错误类型或未知版本 SHALL 拒绝；文档正文中的同名文字 SHALL NOT 被替换，普通运行时 SHALL 继续拒绝旧协议别名

#### Scenario: 没有 Agent 历史副本

- **WHEN** 合法旧正文已进入升级备份，但 Agent 后续不能恢复该会话
- **THEN** 界面 SHALL 按历史不可用呈现，同时保留治理材料
- **AND** 正常读取 SHALL NOT 使用备份或本地正文重新构造 Provider Session

#### Scenario: 已发布步骤保持不可变

- **WHEN** 增加本次 Project 布局与 Session 语义版本
- **THEN** 已登记迁移步骤身份、来源与目标契约 SHALL 保持，新增转换按真实数据格式登记；历史 checksum SHALL 原样保留而不冻结当前源码
- **AND** 未停写、实际来源变化、未来版本或步骤契约失配 SHALL 拒绝执行；源码摘要变化 SHALL NOT 构成拒绝条件

#### Scenario: 旧未完成转换不得替换执行器

- **WHEN** 重启发现目标仍为旧布局的未完成转换请求
- **THEN** 系统 SHALL 保留原请求和备份并明确拒绝用新布局执行器冒充完成；已进入 sealed 发布边界的请求须按原请求、已持久目标及发布阶段收束，不因当前源码不同拒绝
- **AND** 仅已备份且可证明尚未发布的请求 MAY 经显式中止合约结清，再以新身份准备；已完成旧步骤的校验值及备份读取资格 SHALL 保持不变

### Requirement: Completed SQLite history is independent of the current executable

Completed Authority and Session histories SHALL retain their original step ID,
source version, target version, record kind and checksum. Normal opening SHALL validate the formal data version, ownership and reader format,
without requiring a complete historical ledger or a particular audit checksum representation. A completed checksum is executor audit data, not a checksum of
the formal business data; normal opening SHALL NOT compare it with current
source bytes or require a catalog of past executable fingerprints.
Current executable declarations SHALL remain authoritative for new execution;
historical completed identities SHALL NOT be selected as executable substitutes.
Schema, ownership, integrity and business payload validation SHALL still apply.

#### Scenario: Old converter output opens in a newer build

- **WHEN** a supported old executable has completed conversion and the formal
  data passes its version, schema, ownership and domain checks
- **THEN** the new build SHALL admit the complete valid result without changing
  any history checksum, repeating conversion or deleting records
- **AND** normal preparation, business readback and a second open SHALL succeed
  even when current executable source bytes differ

#### Scenario: Completed audit rows do not decide normal opening

- **WHEN** formal data is readable but completed audit rows are absent, stale,
  unknown, or contain an old checksum representation
- **THEN** normal opening SHALL admit the formal data and preserve those audit
  values without reconstructing a supposed migration history
- **AND** wrong formal ownership, unsupported versions and unreadable business
  formats SHALL still be refused without rewriting the source

#### Scenario: An unlisted completed executable does not block valid data

- **WHEN** an otherwise valid complete history records a well-formed executor
  checksum that is absent from the current build and its historical fixtures
- **THEN** normal opening SHALL accept the valid data and preserve that checksum
- **AND** no checksum replacement, new migration or producer allowlist SHALL be
  required merely to open already completed data

#### Scenario: Historical identity cannot resume a different executor

- **WHEN** an unfinished upgrade that still requires conversion references an
  step identity, owner or source/target chain that differs from the current registered contract
- **THEN** execution SHALL refuse under the existing request and preserve its
  identity, source, backup and receipt
- **AND** accepting that executor in a completed domain ledger SHALL NOT permit
  rewriting a pending plan, substituting a different step contract or bypassing publication recovery; a source-only change SHALL NOT refuse continuation
- **AND** explicit restore of a completed Project backup SHALL retain original plan/receipt
  and snapshot identity checks, without resuming its historical converter

#### Scenario: Supported predecessor histories remain verifiable

- **WHEN** Authority or Session predecessors are admitted for opening or a later
  conversion
- **THEN** each source SHALL satisfy its registered historical format; completed ledger
  rows SHALL remain audit records rather than admission prerequisites
- **AND** old-produced artifacts SHALL cover supported branch layouts and
  baselines; tests generated solely by the current executor SHALL NOT establish
  cross-build compatibility

### Requirement: Runtime 诊断字段按已登记版本转换

持久化 Runtime 增加结构化诊断时，Runtime Store SHALL 将版本 9 提升到 10，统一 Project 数据库 SHALL 将布局版本 2 提升到 3。两个版本边界 SHALL 分别登记唯一的相邻转换，并由各自 owner 在已停止写入且可恢复的发布流程中提交；旧 raw Runtime 8→9、Project layout 1→2 和 Session 17 的格式映射 SHALL 保持明确；已存历史身份 SHALL 保留，执行器源码改动 SHALL NOT 生成新的源码冻结条件或回写旧回执。转换 SHALL 保留旧错误摘要、业务标识、顺序及其他 payload，只为已有 run、node、准备、绑定和 Preview 状态补明确的空诊断。普通业务读取 SHALL NOT 静默补字段或改写旧版本。

#### Scenario: 旧 Runtime 文件逐步升级

- **WHEN** 来源是精确识别的 raw Runtime 8 或 managed Runtime 9
- **THEN** raw 8 SHALL 先执行原有 8→9，再执行新 9→10；managed 9 SHALL 只执行 9→10
- **AND** 每步正式数据与版本 SHALL 一起提交并回读验证，原有错误摘要与其他 payload SHALL 保持；失败或响应丢失后的重试 SHALL 从正式已提交版本继续，不重复已提交转换

#### Scenario: 统一 Project 数据库承接 Runtime 诊断

- **WHEN** 精确验证的 Project layout 2 在 configuration_values 中保存 Runtime 9
- **THEN** 2→3 SHALL 在 Project 所有者的事务或完整集合发布边界升级 Runtime identity 与 payload，并验证目标 3、Runtime 10 和未修改业务表
- **AND** 1→2 的历史执行器 SHALL 仍实际产生版本 2；只有随后独立执行 2→3 才能开放当前业务读取

#### Scenario: 不完整或未知来源不得因新字段被默认化

- **WHEN** 旧 Runtime 或统一库的来源身份、嵌套旧形状、待执行步骤登记或目标验证不成立
- **THEN** 升级 SHALL 在正式数据写入前拒绝该来源或保留最近完整版本
- **AND** 新 DTO 的 serde 默认值 SHALL NOT 充当来源识别或隐式转换
