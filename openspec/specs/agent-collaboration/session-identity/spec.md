# agent-collaboration/session-identity Specification

## Purpose

规定 Session 固定归属、参与者范围、关系与命令提交边界。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Session 由不可变的 SessionSpace 和可选 Subject 归属

Host SHALL 按首次接纳的根输入建立固定 Project、SessionSpace 和可选 Subject。Changes、Specs、Principles 仅分别接受 Change、Spec、Principle；Guide 和 Settings 均无 Subject，Settings section 不能作 Subject。子 Session 随委派从父继承范围。导航或后续消息不能转换或重绑已建立身份。

#### Scenario: 从 Space 总体 Chat 创建 Session

- **WHEN** Human 在 Changes 总体 Chat Space 发送首个被接纳的 Turn
- **THEN** 系统 SHALL 建立 Changes 总体 Session，无 Subject。

#### Scenario: 从 Subject Chat Space 创建 Session

- **WHEN** Human 在 Change A 的 Chat Space 发送首个被接纳的 Turn
- **THEN** 系统 SHALL 只绑定该 Change 与所属 Project/Space。

#### Scenario: Human 切换到其他 Chat Space

- **WHEN** 一个既有 Session 建立后，Human 打开其他 SessionSpace 或 Subject 的 Chat Space
- **THEN** 系统 SHALL 导航不移动或转换已建立的范围、Agent 或归档身份。

#### Scenario: 每个 SessionSpace 打开总体 Chat

- **WHEN** Human 在任一主导航 SessionSpace 打开总体 Chat Space
- **THEN** 系统 SHALL 各总体 Session 不因 Guide、Settings 等子选择建立 Subject。

#### Scenario: 旧 Session 无法证明固定归属

- **WHEN** 一个旧模型 Session 无法从持久事实唯一证明 SessionSpace 与 Subject
- **THEN** 系统 SHALL 保留未知归属及历史和归档；未能以唯一持久事实或明确确认恢复时拒绝新 Turn。

#### Scenario: Human 明确确认旧 Session 属于总体 Chat

- **WHEN** Human 对一个仍未归类的旧 Session 明确确认其属于当前 Project 的 Changes 总体 Chat
- **THEN** 系统 SHALL Human 明确确认后按当前 Project、Changes、无 Subject 恢复并与原幂等命令结果一致；格式转换归存储 owner。

### Requirement: Turn 继承 Session 的固定范围

Turn SHALL 从所属 Session 取得固定 Project、Space、Subject、创建 Stage、配置与可选 Attempt，准入时读取当前权威上下文。Turn 只持久自身执行身份、事件、状态、Provider Turn、可选 Action 关联及结算。Done/Cancelled 不阻止普通对话；归档、移除、错属、工作区失效及收束中的门禁照常适用。导航或消息不能扩大范围；普通对话不授权 Change 自动执行、Definition 确认、Ready 或 Accept。

已绑定 Provider 的 Session 续发普通 Turn 时，Host SHALL 从该 Session 持久绑定取得 Provider 身份与实际工作目录，并将同一目录用于新输入的上下文、运行资源和派发。

#### Scenario: Session 连续执行多个 Turn

- **WHEN** 同一个 Session 在所属 Change Stage 保持或变化后先后接纳多个普通 Human Turn
- **THEN** 每个 Turn SHALL 继承完全相同的 SessionSpace、Subject 与创建 Stage
- **AND** Turn SHALL NOT 重复持久化 Session 已拥有的 Project、Change 或 Attempt 属性

#### Scenario: Human 在消息中提及其他对象

- **WHEN** Human 在一个 Subject-bound Session 中提及另一个 Change、Spec 或 Principle
- **THEN** Agent MAY 将其作为对话内容或显式工具参数读取
- **AND** 该引用 SHALL NOT 转换 Session 归属、授予另一个 Subject 的写入能力或建立跨 SessionSpace 执行范围

#### Scenario: Change 已进入另一个 Stage

- **WHEN** Human 尝试在创建 Stage 与当前 Change Stage 不同的历史 Session 中发送新 Turn
- **THEN** Host SHALL 在独立准入条件仍有效时允许旧 Session 接纳新的普通 Turn，保留其身份、创建 Stage 与历史
- **AND** 当前阶段及操作资格 SHALL 从最新 Change 权威状态读取，消息 SHALL NOT 自动恢复 Change 执行或代替 Human 决策

#### Scenario: 阶段变化后的独立拒绝与恢复

- **WHEN** 旧 Session 已归档、所属 Change 已移除或归属不匹配、原 Provider 工作区已失效，或 Change 仍在进行收束
- **THEN** Host/Core SHALL 依据对应独立条件拒绝新的 Provider 执行，保留已有 Session 与消息事实供查询，SHALL NOT 静默改绑工作区
- **AND** 收束结束且 Session 与材料仍有效后，显式发送 SHALL 可沿原 Session 准入；重启 SHALL 保留身份与创建 Stage，不自动重放未知投递

#### Scenario: Draft 会话在 Running 后继续讨论

- **WHEN** 同一 Change 的 Draft 会话已在登记的 Project 根目录建立 Provider 绑定，Change 启用 Running worktree，Human 在旧会话显式发送普通消息且原绑定仍有效
- **THEN** Host SHALL 在原根目录沿原 Provider 身份派发一次，输入中的工作目录与实际运行目录一致，新 Turn 可见当前 Running 阶段及其操作资格。
- **AND** 受管执行 SHALL 继续使用获准 Attempt 的工作区；旧会话的普通消息不启动受管执行。

### Requirement: Session 获得有界的显式关联 Change 上下文

Session SHALL 消费固定范围内显式关联的 Change 身份与有界摘要。专项成员的施工 Turn 还按其 Subject 和已生效的专项关系取得专项目标及直接前序的有界交付摘要。关联移除由各自记录的提交 owner 写入。

#### Scenario: Human 选择多个关联 Change

- **WHEN** Human 创建 Session 并选择一个或多个关联 Change
- **THEN** 系统 SHALL 首轮提供直接关联的有界身份、Stage、Description、Requirement 及省略数量，不递归遍历或读取其余 Change 全文。

#### Scenario: 关联 Change 被删除

- **WHEN** 被其他 Change 或 Session 引用的关联 Change 被删除
- **THEN** 系统 SHALL Change 删除时移除 Session 自身引用并推进其 revision，后续上下文排除该目标；其他 Change 之间的关联及 revision 由 Change owner 提交。

#### Scenario: 施工轮次消费专项来源

- **WHEN** 专项内 D 开始施工，B、C 是其直接前序，Human 也手工关联了 C
- **THEN** 本轮给出专项标题与目标、D 自身执行范围，以及 B、C 的交付摘要和证据入口。相同身份合并并标明来源；摘要沿用既有范围与省略规则；成员移出后后续轮次按当前关系取材。

### Requirement: Session 命令使用所属会话的有界工作集

普通 Session 和 Turn 命令 SHALL 仅加载、校验、修改和提交目标 Session 及其必要队列、Turn、锚点、交互与命令回执；无关 Session 的完整治理历史 SHALL NOT 成为该命令的工作集。涉及父子委派、正式复核接纳或显式项目批处理时，系统 SHALL 依据已存在的真实关系确定参与者，并在所属事务或原恢复合约内处理。共享数据库写入可以短时串行，Provider、Agent、Git 或进程等待 SHALL 位于存储临界区外；本条款 SHALL NOT 新增跨 Session 业务排斥。

#### Scenario: 独立 Session 的局部命令互不改写

- **WHEN** 同一 Project 中两个无父子关系的 Session 交错更新队列、连接、读取位置或 Turn 状态
- **THEN** 各命令 SHALL 只改变所属会话的必要事实，保留另一会话已提交更新
- **AND** 单会话操作 SHALL 不读取或克隆另一会话的完整历史以完成提交

#### Scenario: 同一 Session 并发接纳仍只有一个活动 Turn

- **WHEN** 多个调用方同时向同一 Session 接纳或派发消息
- **THEN** Core SHALL 原子维护队列顺序、Turn 身份、提交指纹和至多一个非终态 Turn
- **AND** 重复请求 SHALL 不产生第二次 Provider dispatch；未知结果 SHALL 继续按既有规则处理

#### Scenario: 父子关系操作限定实际参与会话

- **WHEN** 父子消息、追加任务、停止或正式复核接纳需要修改关联会话
- **THEN** 系统 SHALL 从权威关系确定必要参与者，并保持既有一次投递、停止和 reviewer 约束
- **AND** 无关根 Session 及其他父会话的子 Session SHALL 不被加载为整批修改对象或被回滚

#### Scenario: 局部提交失败不回滚其他会话

- **WHEN** 一个 Session 的提交失败，而另一个 Session 的合法事实已提交
- **THEN** 失败 SHALL 只保留目标操作提交前的事实和明确诊断，不能用旧项目快照覆盖其他会话
- **AND** 合法重试 SHALL 从目标会话最新事实继续，身份预留与路由 SHALL 不泄漏未提交记录

#### Scenario: 已读合并保留现有并发语义

- **WHEN** 会话历史读取后，Provider 连接、配置或另一次已读操作推进 revision
- **THEN** 合法已读位置 SHALL 在最新 Session 上单调合并，仍受原读取范围、身份和命令指纹约束
- **AND** 系统 SHALL 不将后来新增内容一起标为已读，也不恢复整个 Session revision 相等门禁

#### Scenario: 局部事实提交后通知和重启恢复

- **WHEN** Session 局部事实已提交，随后通知失败或 Host 重启
- **THEN** 通知失败 SHALL 不撤销事实或重复派发，消费者 SHALL 能通过所属快照回读已提交结果
- **AND** 重启 SHALL 按既有 Session、队列与委派恢复规则重建路由，SHALL NOT 自动恢复未知 Provider 执行

### Requirement: SessionController 提供会话级活动快照与变化

SessionController SHALL 按 Project 和 Session 提供已提交的活动值及其变化。根会话的值 SHALL 汇总自身与直接子会话的有效活动，子会话的值 SHALL 表达自身实际活动。初读、恢复和增量 SHALL 遵守同一判定。侧栏消费者 SHALL 仅需会话身份与活动结果即可使用此合约。

#### Scenario: 根会话独立工作

- **WHEN** 根会话由空闲进入已接纳执行，并最终完成、失败或确认停止，且没有活动子会话
- **THEN** 所属会话 SHALL 依次发布活跃和空闲；执行持续期间的正文或阶段变化不重复发布同一值。

#### Scenario: 多个子任务先后结束

- **WHEN** 父执行已结束，两个活动子会话 A、B 中的 A 先结束
- **THEN** A SHALL 变为空闲，B 与根会话 SHALL 保持活跃；B 最终结束且父自身仍空闲时，B 和根会话 SHALL 一起变为空闲。

#### Scenario: 受管子任务启动与收束

- **WHEN** 已接纳的受管子任务正在启动或有按既有规则计为活动的待派发追加，随后启动失败并收束，或运行后收到停止请求
- **THEN** 子行与所属父行的活动 SHALL 跟随 Session 所有者已确认的事实。失败收束后应撤下该子的活动；尚未确认停止的执行仍计为活动。其他家庭 SHALL 保持各自活动值。
