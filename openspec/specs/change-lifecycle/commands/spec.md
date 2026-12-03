# change-lifecycle/commands Specification

## Purpose

规定 Project 内 Change 的创建身份、命令重放、revision 竞争，以及阶段与时间的原子更新依据。

## Requirements

### Requirement: 创建的 Change 和其命令可唯一回读

Authority SHALL 在指定 Project 的事务内为新普通 Draft 分配十二位小写十六进制后缀，分别组成 change: 和 workspace- 身份。已有长身份和工作区目录继续使用原值。

#### Scenario: 两个连接创建同一内容

- **WHEN** 两个连接并发创建同一普通 Draft 或客户端重试丢失响应的原命令
- **THEN** 相同创建依据只建立一个 Change；相同命令和输入重放原响应，同键不同输入拒绝。创建依据、对象、事件与回执一起可读。

#### Scenario: 分配冲突或提交失败

- **WHEN** 候选身份已使用或已受清理回执保护
- **THEN** 有界重试；耗尽或事务提交失败时保留先前对象，新的身份、子记录和成功回执均不生效，允许重试。

#### Scenario: 从 Cancelled 显式创建独立 Draft

- **WHEN** Human 从已完成业务清理的 Cancelled 方案显式创建新草稿
- **THEN** 以原 Project、来源 Change、呈现 revision 和命令受理，分配独立身份及创建时间，保持来源原样；同命令同输入重放原草稿，不同命令可从同一版本分别创建。Done 保持只读，拒绝从它创建后继。

#### Scenario: 从三种来源建立草稿

- **WHEN** Human 接纳 Plan 的所见版本、提交手工表单或选择从 Cancelled 的所见 revision 创建
- **THEN** 各入口核对本次来源，按所属 Project、原命令、合法字段和解析的 Git 依据进入共同的草稿创建流程；以创建回执标识目标。仅表单创建按本次用户选择保存配置，只有描述的草稿也可创建。内容指纹不得用作新对象身份。

### Requirement: 阶段命令按所见材料与执行依据提交

Core SHALL 按 Project、Change、原命令输入、实际阶段、该命令依赖的材料及执行依据校验完整领域命令，同时提交对象、关联、历史和原回执。阶段写入仅由持有对应生命周期责任的命令执行。Draft 首次启动 SHALL 具备当前适用的完整 Definition，并通过本次精确提交的启动检查；有效方案可以没有 Spec 差量。

有 Spec 差量时，Draft 首次启动 SHALL 使用适用于本次 Definition 和目标提交的试归档结果。

#### Scenario: 已确认的方案开始运行

- **WHEN** 当前 Definition 已明确确认且已取得运行所需的冻结材料和 Workspace 结果
- **THEN** 引用 Human 所见的生效材料版本与批准的精确执行提交，保持材料版本，同次提交建立冻结依据、当前 Attempt、Running 和原命令结果；缺少准入事实时保持原阶段。提交前失败时原材料、阶段、关联与历史保持完整。

#### Scenario: 两个命令竞争同一 revision

- **WHEN** 两个不同命令在同一材料 revision 上竞争启动或修改，或另一个 Project 请求写入
- **THEN** 在事务内核对各命令依赖的事实；争抢同一启动或阶段转换时仅一项生效，写入材料时同一已过期的材料依据不能覆盖新值；相同命令输入重放原结果，参数冲突、目标不符或过期修改拒绝且不产生成功事件。

#### Scenario: 已确认的后置操作尚未结束

- **WHEN** Human resolution 或 Rework 的 Authority 事实与相关 Action、Evidence 后置尚未全部提交
- **THEN** 按原命令保留授权、输入、目标执行及进度，拒绝冲突修改和新的 Agent 写入；重试或 Run 先幂等完成原后置再开放执行。Evidence admission 重置与 Authority 提交齐备前不得沿旧 admission 继续；重复提交 resolution 不重复生成解决记录。重启时按既有 await-run 要求等待 Human 明确继续。

#### Scenario: 冻结与其后的阶段转换

- **WHEN** 原样冻结 A、形成 Ready、Rework、Accept 或取消，且生效材料相同
- **THEN** 生命周期 owner 提交本次实际改变的阶段和执行事实及其回执并发布相关事实，材料版本保持原值。冻结后可以追溯当时的材料与 Git 提交。仅 Plan 或运行状态改变时重新核对本命令的真实准入条件。

#### Scenario: 首次启动缺少适用方案

- **WHEN** Draft 只有 Description，或现存文档已对当前意图失效
- **THEN** Approve & Run 置灰并说明缺少或需更新方案；直接启动请求由同一资格拒绝，保留 Draft，在分配执行工作区或 Attempt 之前返回。

#### Scenario: 登记后目标分支前进

- **WHEN** 人工或托管启动已登记的 Draft，目标分支已前进
- **THEN** 系统 SHALL Host 在新目标提交上试归档。通过时沿原启动流程继续；内容冲突时保留 Draft，返回路径和修订原因。

### Requirement: 生命周期时间来自同一次成功转换

Core SHALL 持久保存 Host/Core 取得的 Unix Epoch 毫秒时间。普通 Draft 的创建时间、当前阶段进入时间和 Draft 最近进入时间均取自创建命令的同一次取时；创建时间永久保留。

#### Scenario: 重入阶段后重新打开

- **WHEN** Change 合法改变阶段，含 Rework 再入 Running，随后重启
- **THEN** 阶段、当前进入时间、该阶段最近进入时间与本次阶段事件同时提交。保留其他阶段的最近时间；旧记录未知的时间仍未知，只为新转换建立时间。

#### Scenario: 命令未转换阶段

- **WHEN** 发生编辑、Stop/Resume、执行进度、失败或幂等重放
- **THEN** 阶段时间保持原值；历史不新增阶段转换。Agent 不传时钟值。

### Requirement: Change 版本只随生效材料推进

Change.revision SHALL 表示当前已生效材料的版本。材料包括标题、Description、已保存 OpenSpec 及其 Requirements、选定的 Spec 和原则、目标分支和上下文 Change 关联。Core SHALL 比较实际业务值，在原子提交中为一批实质变化递增一次；保存同值、拒绝、回滚及幂等重放保持原版本。引用分支的 HEAD、运行观察、工作区恢复及派生读取各按自身事实处理。

#### Scenario: 一批材料修改与重复保存

- **WHEN** 一次保存同时改变描述及文档，随后重复保存相同业务值或重放原请求
- **THEN** 仅首次写入产生一个新材料版本，Requirements 随对应材料提交，原决定按原命令回读。

#### Scenario: 关联关系与相关对象活动

- **WHEN** 加入或移除上下文 Change，或目标被移除而清理引用，或被引用对象仅暂停执行
- **THEN** 实际改变引用集合的每个所属 Change 只推进一次并精确通知；仅被引用对象的运行状态变化不推进引用方材料。
