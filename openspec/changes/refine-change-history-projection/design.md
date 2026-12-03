# 记录物化投影与稳定分页设计

状态：2026-10-05 的完整实施方案；本文件不声明新读模型、基线步骤或真实 Agent 验证已完成。

## 1. 原因与范围

运用第一性原理：

| 现象与触发 | 最早可控原因与证据 | 修复边界 |
| --- | --- | --- |
| 长 Action 跨页后可能出现未结算旧卡和新片段 | `change_history/query.rs` 每次只读取本页及前 100 个事件，`read_projection/aggregation.rs` 从该窗口重建起点；真实 `action_facts` 随动态步骤变更生产事件，没有每 Action 100 条上限 | Core 历史写入时维护稳定摘要，读取不再重建过程身份 |
| 未切记录 Tab 也开始加载 | `ChangeWorkspaceSurface` 与 `ChangeDetailWorkspace` 保留隐藏面板，`ExecutionDecisions` 挂载和通知路径没有可见状态准入 | 父层传入实际 active，历史消费者统一约束所有新查询 |
| 续页失败清空、更新后阅读位置漂移 | 当前错误重试进入 reload；按 ID upsert 只保证身份，不保证滚动容器中节点偏移 | 各分页槽独立错误 / 游标，应用更新前后保持可见锚点 |
| 默认步骤卡片过密、类型易漏配、卡片缺边距 | 初始记录以原事件嵌套，字符串字典可漏配；局部样式覆盖共享 border / padding | 保留前期穷尽政策和卡片方向，改用可直接查询的节点摘要 |

以上前三项有生产代码静态证据；长过程反例尚需新实现的可执行回归证明。原有 30 项 Core 和 56 项浏览器通过不覆盖新的长过程 / 持久摘要边界，见 [verification.md](verification.md)。

目标：任意数量内部事件的 Action 都可快速显示有身份的主线节点；每个真实关键边界可见；节点与内部过程独立分页；首次打开不扫描全部历史。范围限于记录能力及其必要存储升级、Host 接线和阅读交互，不改业务生命周期、Provider 调度、Ready 或 Accept。

## 2. 采用的成熟模型

| 模型与来源 | 借用的约束 | 本项目选择 |
| --- | --- | --- |
| [CQRS](https://learn.microsoft.com/en-us/azure/architecture/patterns/cqrs) 与 [Materialized View](https://learn.microsoft.com/en-us/azure/architecture/patterns/materialized-view) | 为查询维护派生读模型，原事实继续拥有权威；可同库实施 | 用现有 SQLite 和实际业务事务同步维护摘要，不引入消息系统或异步一致性窗口 |
| [Flink Dynamic Tables](https://nightlies.apache.org/flink/flink-docs-release-2.3/docs/concepts/sql-table-concepts/dynamic_tables/) | 输入增量更新按稳定键识别的聚合结果 | 复用稳定 ID 更新语义，不引入 Flink、时钟窗口或新的运行平台 |
| [Suppressed Event Aggregator](https://developer.confluent.io/patterns/stream-processing/suppressed-event-aggregator/) | 尾组等待完成属于有状态延迟输出，需承担等待和缓存 | 不作为默认读取方式；不为读满一页长期隐藏已知节点 |
| [GitHub Discussion connections](https://docs.github.com/en/graphql/reference/discussions) 与 [Relay connections](https://relay.dev/graphql/connections.htm) | 父列表和子列表分别分页，稳定顺序与游标语义明确 | 主线、步骤及事件分开读取；不因此引入 GraphQL 或服务器分页会话 |

这些来源提供执行与查询模式，不提供 SDable 的 Human 准入或历史真实性。派生摘要理论上能由同版本完整原事件重新计算，但本次不建设自动重建控制面；当前格式不可读时保留原件并报错。

## 3. 权威、复用与事务

复用检查：沿 Action 定义、历史生产者、`storage::insert` / `insert_record`、原事件读接口、Project 数据升级与现有历史正文检索。复用 `ActionDefinition::registered` 的名称 / domain，保留真实 `HistoryData` 与 `ActionKey` 的穷尽政策；即时 Action presentation 不决定历史 main / detail / hidden。复用 `HistoryEventContent`、领域正文、DisclosureChevron、共享 card token。`useChangeQueryPage` 的现有请求身份思想可参考，但它不拥有历史版本、节点与多层游标，不强行替换成全局加载框架。

唯一数据流：

~~~text
真实业务变更 / Action / Human 事实
  → 原 owner 的一个实际 SQL 事务
      → 对象与命令回执
      → 原始历史事件 + 单调 sequence
      → Core 历史 owner 增量维护摘要 / 成员 / 步骤
  → 一起提交，再发布内存和通知
  → Host 只读接口 → 记录 UI
~~~

投影维护失败使整个事务回滚，这是明确的同步一致性取舍。正常写入、显式导入去重、Delete、Remove 都必须接入同一边界；重复原事件先按既有身份校验，不重复维护摘要。投影不重新执行命令，不向 Agent 暴露展示参数，不修改旧 actor、时间或已接纳正文。

事实冲突、无效游标、投影不可读与 SQL 写入失败在历史 owner 的既有错误工厂分类一次，Host 状态 / command response 与实际 UI 消费原稳定身份和诊断。被触及的字符串失败逐步收敛；不批量改写其他错误路径。处理失败继续保留主错误及既有 handling_failed 次生错误。

## 4. 最小持久结构

在既有 `change_history_streams` / `events` / `imports` 旁增加以下三个派生关系；最终 SQL 名称与这里一致。它们都由 Core 历史 owner 写入，无独立业务生命周期。

| 关系 | 最小内容与用途 | 必需查询边界 |
| --- | --- | --- |
| `change_history_nodes` | Project / Change / historyVersion、nodeId、真实 group 引用和片段首事件、可信起点引用、固定 orderSequence / orderSlot、可更新 anchorEventId、类型化政策 / actor / 结果 / 时间、有限摘要、开放或封存标记 | 按 Change + main + 固定顺序取页；按 nodeId 有界刷新；按真实 group 找当前片段 |
| `change_history_node_events` | 原 eventId 到唯一所属片段的成员关系、原 sequence，以及存在时的真实 execution 关联 | 按 node / execution + sequence 分页；不存正文副本，不按 JSON 内容全表查关联 |
| `change_history_node_steps` | nodeId、真实步骤 key、可证明周期的首事件身份、固定首 sequence、已接纳状态 / 起止、原件引用 | 按 node + 首 sequence 分页；同周期状态更新保持同 ID |

所有主键、外键及索引必须带足以验证归属的字段或经所属父行校验；不接受其他 Change 的 nodeId / executionId。一个原始事件只有一个直接成员归属；Human 关联导航不把同一决定复制成多个成员。来源关联与主线连接不宣称因果。

节点摘要不内嵌 `eventIds[]`、`steps[]`、完整描述、错误树或材料内容。动态可读原因采用显式截断的有限预览并保留真实正文引用；静态 Action 名称 / domain 在读取时复用注册定义。SQL 页上限和有限摘要共同限制主线读取量，原始大正文仅在用户展开对应原件时读取。不把事件数上限冒充整个 Action 或正文大小上限。

节点的开放 / 封存是派生投影维护信息，不是新的执行状态。`observedLastSequence` 从该次 SQL 读取快照获得，不另存一份投影进度权威。格式与持久语义由 Project layout 7 管理，事件格式由历史 `SCHEMA_VERSION=2` 管理；以后改变持久语义仍须所属版本步骤。

### 新步骤事实

`HistoryData::ActionStepRecorded` 增加必填 `action_key: ActionKey`，由 `action_facts` 在生成事件时从真实 `after.kind` 提取。这是生产者当时记录的事实，Agent 不填写。新格式缺字段、未知类型或同 execution 的类型冲突必须拒绝，不能 `serde(default)` 或从当前 Action 回填。

基线清理前已存在的 Action 可以继续产生新步骤。此时类型已知，但 actor、开始及旧过程仍可能未知；摘要必须显示片段，不能由当前 Action 的完整状态补成一段完整历史。已有真实历史开始时，可用固定的原事件引用保留 actor 与起点，不重新扫描历史。

## 5. 增量分段、时间与稳定顺序

全部 32 种事件和 13 种 Action 的政策以 [history delta](specs/change-event-history/spec.md) 中唯一规范表为准。真实枚举穷尽匹配、必填时间政策和无兜底保证继续保留。

1. 按真实 source / execution 等身份找到当前片段，按事件事实应用默认政策和统一提升规则。
2. 普通进展更新同一开放片段。节点 ID 由真实组身份和该片段首事件确定，不由当前查询窗口或标题确定。
3. 节点第一次进入主线时固定 `orderSequence` 为此次发布的原事件 sequence；通常 `orderSlot=1`。同一个 Human 事件需先提升关联片段时，该片段使用 `orderSlot=0`，Human 自身使用 1。游标保留完整排序键，不依赖 ID 字典序产生语义。
4. 发布任意新主线节点前，封存此前开放的其他片段；自身已发布节点的正常状态更新不制造新边界。已封存节点不再接纳后续成员、结算或时间。后来该执行又有进展时，创建新片段。
5. hidden / detail 片段首次提升为 main 时使用提升事件的当前位置，不回插旧页。Human 精确关联一个已经封存但尚未主线发布的片段时，可只发布其已有事实，不把 Human 加入它的成员或改变封存事实；缺少可证明关联片段时只显示 Human 事实，不补造过程。失败、取消等必须保留的不利结果封存该片段，后续成功进入后段。
6. `anchorEventId` 可更新为真实最后进展或结算事件，它用于正文和事实引用；不决定排序。节点一旦发布，不降级、不合并改 ID、不移位，正常 Delete / Remove / 本次基线清理除外。

固定位置表示“过程何时首次在主线可见”，不表示完成时间；卡片内部仍显示真实结束时间。无关键介入的 300 事件 Action 始终是一个节点，最后更新成结算结果；有 Human 或其他主线时按真实边界分段。两个执行高度交错可能产生多个必要片段，本方案不为减少卡片吞掉这些边界。

所有结算使用真实结束时间。longRunning 仅在该段有可靠、可比较的真实起止时显示耗时；不能借其他片段起点算整段或 Human 等待。缺结算显示“未记录结束”，已有结算但时间缺失显示“结束时间未知”，长程起止不足显示“耗时未知”。不使用现在、recordedAtMs、最后进展或默认零补齐。

步骤按同执行 / 同片段内可证明的步骤周期收敛 active→completed，ID 和顺序取真实首事件。不同 startedAtMs 表示不同已证明周期；无起点时保留片段，不按同名 key 把无法证明的两次执行合在一起。

## 6. 查询协议与刷新

使用现有 Core → Authority → Host → desktop wrapper → UI 调用方向，禁止前端重新分类。明确替换旧的 `HistoryPage {items, timeline, nextCursor}` 混合语义，不保留双协议或旧 DTO 回退。

| 接口 | 返回 / 游标 | 消费时机 |
| --- | --- | --- |
| `get_change_history_nodes`（新增） | 节点摘要页；nextCursor 表示还有已观察后页，endCursor 即使已读到尾仍保留最后位置；游标含 historyVersion、orderSequence、orderSlot、nodeId，归属由请求与服务端验证 | 记录主线首屏、用户续页，以及已读到尾时一次有界的新节点发现 |
| `get_change_history_nodes_by_id`（新增） | 有界 nodeId 集合的最新摘要；预期 historyVersion，返回 observedLastSequence | 重新可见或通知后的可见 / 已展开节点刷新 |
| `get_change_history_steps`（新增） | 指定节点步骤页；游标为真实周期首 sequence 与稳定 step ID，绑定版本及 node | 用户展开或续读该节点步骤 |
| `get_change_history_related`（替换返回契约） | 指定 node 或 execution 的事件摘要页；按原 sequence 独立游标 | 用户查看成员或精确执行关联；移除超过 100 条即失败的 Vec 契约 |
| `get_change_history`（保留原始事件职责） | 只返回原事件摘要页，移除 timeline；原 sequence 游标 | 用户切到原始事件视图 |
| `get_change_history_detail`（复用） | 同版本的单个真实事件正文，保留原材料验证 | 用户读取对应原件 |

上述页默认 30、最大 100；by-id 刷新同样最大 100，超过窗口时只刷新当前可见或已展开的需要项，不自动遍历全部已加载历史。Project / Change / historyVersion / node 等请求身份不能互换。Host 命令注册、生成类型、错误目录、fixtures 和所有真实消费者一次性切换，不留旧组合页或旧 related 数组适配层。

主线 SQL 只读取投影与必要的有界直接引用；不再读取当前 raw page 加 prior 100 JSON，不按 Action 扫描历史，也不先拉全量再分页。每次 page 与版本 / observedLastSequence 在同一读取快照内获得。普通追加不失效旧游标；Delete 与基线提升 historyVersion 才拒绝旧页。若目标已 Remove，按原对象不存在语义拒绝。

即使 `nextCursor=null`，页面也保留服务端返回的 `endCursor`；空续页保留请求的原尾位置，初始空主线允许无尾游标并从起点读取。active 且已读到尾时，通知或重激活执行一次 after-tail 节点查询发现新节点，并独立刷新已知的可见 / 展开 ID。一次返回超过页容量时保留手动“加载更多”，不循环填满；尚未读到尾时保持原续页，不跳过未读范围。已展开步骤页保留自己的页起点，对当前可见子页有界重读以更新状态；成员 / 步骤读到尾后的新增条目沿各自游标一次续读，不遍历所有缓存子页。

跨页是实时稳定列表，不承诺整次翻页冻结在同一 raw sequence。固定排序保证新节点不会插入已读位置；稳定 ID 刷新保证已读开放节点可更新。展开节点获取步骤 / 成员页面时独立检查版本，不能把“内部还有更多”解释为 Action 未结束。

## 7. 按需加载与 line-node 交互

父层以 `workspaceView === detail` 且 `detailViewState.activeTab === history` 传入 active；只在组件内部挂载并不授予读取。所有历史调用统一经过该消费者的激活与身份约束，不能只 gate 首次主线而留下正文或通知预取。

首次激活只加载当前视图首个摘要页。隐藏时保留同 Change DOM / 缓存，通知只标记 dirty，不发新查询；已在途结果可在身份和请求代次仍匹配时归入缓存，但不能触发后继预取。返回时先保留现有内容，再有界刷新当前可见和已展开项；已经读到尾时额外执行一次 after-tail 查询，未读到尾则保留原续页。切换 Change、historyVersion 改变或组件真正卸载依原缓存生命周期处理，不承诺跨卸载恢复未持久化的 scrollTop。

主线、原始页、每个展开节点的步骤和成员各有 cursor / loading / error。下一页失败保留已有节点与原游标，只重试该读取；主线尾控制放在轴的末端但没有业务 node ID、圆点、事件或独立卡片。节点内容按 Core ID upsert，UI 不按 execution/title 再合并。

内容更新前保存当前聚焦节点或第一可见节点相对实际 `.stage-book__page-scroll` 的偏移，DOM 更新后恢复同节点偏移，不主动移动键盘焦点或收起内容。只在该局部 owner 内实现阅读锚点，不建全局滚动状态。若节点因明确版本清理消失，执行既有重读，而非复用旧正文。

中央轴、左右责任、中性来源、窄容器单轴、卡片四边 1px 轮廓与 16px / 12px 内边距沿既有 delta。blocker、Human 决定和不利事实默认有意义可读，长正文保留原件入口；内部步骤平面排列，复用共享正文和展开控件。

## 8. 一次开发期展示基线

用户已明确现有未对外历史不要求保留。本方案据此排除旧展示事件转换、回填、首次打开重放和兼容读；不推导为删除业务数据或通用有损迁移权限。

当前核对目标：Project layout 6→7、历史事件格式 1→2。正式编码合入前复查最新主干是否占用目标；若被占用，先更新 Spec 和唯一相邻链，不给同一版本塞入另一种结构。本次不收束全产品版本号，也不定义正式 v1 兼容范围。

按现有 `StorageUpgradePackage`、Project manifest / execute / committed validator 与 Host `storage_upgrade` 串行流程交付：

1. 用冻结的 layout 6 / 事件 v1 来源定义精确验证；停写、lease、一致备份及原计划身份继续由原 owner 负责。
2. 在同一目标事务建立三张派生表与索引，清除 `change_history_events` / `imports` 及旧派生展示记录，包含旧 ChangeDeleted；保留每条 stream 的归属与 lastSequence。
3. 每条既有 stream 的 historyVersion 增加一次，completeFromSequence = lastSequence + 1，hasEarlierGap = true；这是覆盖边界，不伪造任何基线事件。
4. 同步提交 layout 7 和数据，执行目标回读，再走既有完整集合发布。新数据库直接创建当前结构。
5. 前置失败不改变正式来源；提交后响应丢失按正式版本和维护回执续做，不再次清理。二次启动及已有新历史时必须证明不重置。

全部 Change / Action / Session / 原 resolution、Review、确认材料 / 命令回执 / cleanup 和外部请求 / 材料与配置保留。基线前已成功 Delete 的 Cancelled 对象重放原请求，所属消费者返回原持久结果，不重建已清理的 ChangeDeleted；不能依赖展示事件完成业务幂等。Remove 与迟到写入继续使用原合约。

版本升级必须同时修正两个当前与目标耦合点：`project_storage/database.rs` 用当前 canonical schema / table 集合验证旧布局，以及通过 `< CURRENT_VERSION` 选择 Session 17 的分支。历史布局应使用自己的 schema，Session 版本按实际边界（layout 6 已为 Session 18）选择。旧转换输出、历史 checksum 与回执不因本次代码调整而刷新；只为新步骤登记实际转换和相邻测试。

备份恢复继续保留旧计划 / receipt / snapshot 身份。恢复旧已完成备份时，按原恢复协议转换为当前目标，并准确声明本次开发期展示清理范围；不得在业务读取时扫描备份找回展示历史。未知来源或不可读当前投影均保留原件并报错。

## 9. 文件职责与编码顺序

sol6.1 作为主编码 Agent，协调者先固定 delta / 共享协议，再按以下批次审查和验收；同一共享接口或存储步骤只由一个编码 owner 修改，不让多个 Agent 同时维护同一规则。

| 批次 | sol6.1 的文件责任 | 协调者检查与进入下一批条件 |
| --- | --- | --- |
| A：存储与事实契约 | `change_history/model.rs` / `producers.rs` / `schema.sql`、Project database 与升级 manifest / execute / validator、邻近转换测试 | 真实生产者 ActionKey、6→7 原子基线、业务保留、旧版本读取与重启测试成立 |
| B：唯一投影与查询 | `change_history/storage.rs`、`read_projection/` 的政策与维护、`query` 家族、Authority 历史入口、邻近测试 | 长 Action、Human、交错、失败封存、稳定游标与 rollback 通过；删除旧 raw-window aggregation |
| C：Host 与 UI | 历史 commands / 注册 / 错误目录、`desktop.ts`、`types/history.ts`、`ExecutionDecisions` / history 子组件、父层 active 和局部样式 | 新协议无旧适配回退，隐藏调用为零、局部重试与真实滚动锚点通过 |
| D：集成验收 | 受影响 preview fixtures / cases、既有 native 验证脚本；协调者维护 coverage / verification | 相称 Catalog、编译构建、原生和真实 Agent 分层记录，旧入口零残留；失败不伪装通过 |

删除优先：在各批替换相应入口前明确移除当前查询时聚合、组合页、旧 related Vec 和前端分类路径，再接入新实现；保留原事件单项正文能力。WIP 中可复用的穷尽政策、真实时间与视觉规则可以保留，不能保留旧聚合作为兜底。

文件拆分按责任进行：历史政策、增量维护、节点查询、成员 / 步骤查询及测试族各有 owner，不用 include 或连续行号切片藏代码。`ProjectEntry.tsx` 当前约 871 物理行，仅传 active；若修改达到 900 行必须按职责拆分。其余文件同样遵守 1000 绝对上限、900 触发、拆后各 800 非空行以内的门禁。只格式化本次修改文件。

## 10. 验收与交付边界

逐 Scenario 的唯一完整验收计划见 [coverage.md](coverage.md)。重点是生产者 → 同事务事实 / 摘要 → Host → UI 的实际路径，不能只测手工 DTO：

- 300+ 事件且无边界的单 Action；多页步骤 / 成员；页大小 1 / 30 / 100 得到相同身份、最终结果与顺序。
- 新 main 到达、读到末尾后第 41 个新节点、hidden 后提升、同序号的关联片段 / Human、两个执行交错、失败后成功，证明游标无漏项且前段不可覆盖。
- 开始 / actor 缺失、真实时间不可比较、基线前已有执行的新步骤，证明类型来自新事件而历史事实不回填。
- 三张投影任一点故障、提交响应丢失、幂等重放、Delete / Remove、升级中断、二次启动和旧版本源读取。
- 隐藏页签零历史调用、首开仅节点页、独立子页、局部失败、迟到响应、真实滚动容器焦点 / 展开 / 偏移，以及完整 Detail 的宽窄和主题。

已有 9 项 Catalog 旁路失败只保留位置和证据，除非已成为本次必要实现的一部分，不自动修复。原生打包、原生 UI、真实 Provider 和真实 Human 介入分别记证据；真实 Agent 调用仍须符合先前自动审批所要求的明确目的地与数据范围，不能通过换入口绕过。

计划修订提交仅含方案文件。后续产品改动须相称验证、审查 staged diff 并用范围明确的实现 commit 收束；Current 推广与归档另按成立事实合并，commit 不构成 Human Accept、合并或发布。
