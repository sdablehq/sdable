# Scenario coverage plan

## 复核结算并交接到下一轮

- `ProjectSessionRail.workRound.browser.vitest.test.tsx` 同时挂载侧栏和竖向进度，从第 14 轮 Reviewer 结算推进到第 15 轮 Worker。两处自动更新，点击摘要选中新 Worker，侧栏不重读整页。进度只补读变化的轮次 ID，关闭后不再读取历史。旧轮次、同轮旧角色及已结算轮次的活动差量均不改变摘要。
- `definition-command-probe --round-progress` 在生产 Host 路径观测旧轮次结算的历史通知、新 Worker 的绑定通知与包含新轮次及点击目标的摘要。四种结算路径各验证材料有变化和无变化两种情况，均通过。Review 结论为夹具，Worker Turn 使用受控本地 ACP 对端。
- `stage-tool-admission-probe --ready-handoff` 从生产 Ready 路径观测 Reviewer 的绑定通知与摘要，重启后保持原请求、Reviewer 和 Turn。使用受控本地 ACP 对端。
- Core `committed_activity_observation_reads_no_board_card` 验证活动来源同时返回已提交的轮次与角色会话身份，保持一次 Coordinator 查询，零次 Board 卡片查询。

浏览器和 Host 分开验证，没有运行原生窗口或外部模型。

| Scenario | Planned evidence | Result |
| --- | --- | --- |
| 聊天左侧竖向进度、当前轮次与 worker/reviewer 可读、窄窗与 reduced-motion | `WorkRoundProgress.browser.vitest.test.tsx` 验证两排布局、四格、动效和历史详情；`workRoundPresentation.vitest.test.ts` 验证当前角色、结算及预期仅在详情提供。 | 两份定向 Vitest 文件共 36 项通过，含 Chromium 布局、动效、暂停、减少动态效果与历史详情草稿保留。OpenSpec strict 通过，Scenario coverage 矩阵已核对；本次未运行原生 App 或真实 Agent。 |
| 旧 worker 普通对话与命令拦截 | `sessionNavigation.browser.vitest.test.tsx` 通过受控 Host 投影打开历史 worker，在独立与嵌入聊天中检查 Header、警告横幅与正文的顺序，验证正文仍可编辑以及切到当前 worker 后横幅消失。 | 两种布局均通过；仅验证桌面浏览器呈现，未重跑 Host 命令拦截、真实 Agent 续聊或托管执行。 |
| 摘要两段与状态、Stop 或 blocker 展示 | `ProjectSessionRail.workRound.browser.vitest.test.tsx` 使用 Host 投影夹具验证已停止的实心方块与失败的圆圈叉号，保留工作、通过和待决 blocker 指示；长待决标题用例验证摘要只显示状态短文案并可读取完整标题。 | WorkRound Rail、状态投影、Header 与轮次进度定向验证共 35 项通过。OpenSpec strict 与 Current Scenario coverage 矩阵生成通过。 |
| 普通 Session 变化不触发其他领域读取 | 实际队列提交不产生活动通知；浏览器 Session 通知不增加 Board IPC | 原生 Session 提交与浏览器 IPC 均通过 |
| 已提交的 Turn 活动通知 | Host 定向用例验证绑定与无归属 Session 的开始和结束各发布一次，队列、检查点和重复事实无通知；浏览器夹具验证 Board 读取数 | Host 活动发布模块 6 项通过；浏览器复测普通 Session 通知、单卡通知及重复通知均新增 0 次 Board IPC；漏通知恢复新增 1 次版本读取、4 个可见首窗、2 次计数，0 次单卡补读 |
| 执行进度和证据只更新消费范围 | 精确投影路由与无关分区读取计数 | 未运行 |
| 界面漏通知与旧结果 | Board 可见窗口、重复通知与在途旧同步响应 | Board 与订阅 Vitest 53 个用例通过；浏览器恢复重读可见窗口，不翻历史 |
| 执行漏通知后按原身份恢复 | WorkRound 持久重启、相同身份重复观察 | 未运行 |
| 首屏只组装当前页 | 真 SQLite 冷读取对比、IPC 与组装身份 | 仓库层和浏览器 IPC 已运行；原生端到端未运行 |
| 首屏分区迟到或失败 | 实际前端 IPC 开启、失败与重试 | 相关 5 个场景已通过；完整项目打开浏览器套件 16/16 |
| 单个轮次变化更新对应卡片 | Host 事件和 Board 精确消费；记录零整列重读 | 仓库层已实测单个摘要读，前端已证实只替换一个卡片、重复消息不补读、在途页合并该事件；未接入真实 blocker 决议 |
| 聊天在原始轮次展示当前 Ready 结果 | Core Ready 持久化夹具验证实际请求 Turn、缺失完成结果及 Accept 在途；聊天契约验证只有匹配的终态 Turn 显示导航 | 聊天契约 4/4；浏览器共享布局检查已在原基线复现同样的对齐失败 |


批次一使用真实 SQLite `SQLITE_TRACE_PROFILE`，记录语句数、VM steps 与读取类别；历史量是终态 Change 数。Board 使用生产的紧凑摘要数据源，页大小为 20。旧基线为冷启动项目快照实现，测量不包括旧 Host 的额外比较基线和 IPC。

| 路径 | 80 条历史：SQL / VM steps | 800 条历史：SQL / VM steps |
| --- | ---: | ---: |
| 旧 Board 冷快照 | 42 / 16,191 | 42 / 98,271 |
| 新 Board 第一页 | 43 / 9,406 | 43 / 9,406 |
| 新 Board 第二页 | 45 / 9,459 | 45 / 9,459 |
| 单独的精确计数 | 4 / 508 | 4 / 4,828 |
| 激活时的 Running 候选枚举（没有 Running Change） | 1 / 14 | 1 / 14 |
| Rail 有界仓库读取（一个活动 Change） | 72 / 14,074 | 72 / 14,074 |

新读取没有读取 Session 回执表。Rail 仓库测量包含导航读取，不包含真实 WebView IPC 或可变服务。浏览器夹具另证实 Rail 首屏只发一个请求、Board 每个可见 Stage 单独读取、首屏不读规范、两个分区互相不阻塞。该测量未证明 Board 已脱离 Session 摘要；当前卡片解释仍访问范围内 Session 事实，Running 的 Stop 能力判断也仍可能扫描筛选范围。带 Change 身份的 Host 通知直接进入对应候选，不枚举其他 Change；项目级通知通过 Running 索引恢复，仍会读取运行中记录。批次二的决议持久化、Coordinator 真实读集、重启和完整 Agent 路径均未验收。

批次二已验证的末段：单 Change 发布所用的仓库摘要读取，在 80 和 800 条终态历史下均为 42 条 SQL、7,082 个 VM steps。浏览器侧在两个已订阅列中接收摘要后补读 0 次（包括重复通知和请求在途）。这个测量不包含 blocker 回复或 Coordinator 的执行查询。

阶段一（普通活动，未迁移 blocker）：

| 场景 | 实际读取 |
| --- | --- |
| 浏览器打开 Board | 4 个可见 Stage 首窗、1 批计数、0 次单卡补读 |
| 普通 Session 通知 | +0 窗口、+0 计数、+0 单卡补读 |
| 携带摘要的单卡通知和重复通知 | +0 窗口、+0 计数、+0 单卡补读；只有目标卡片更新；项目 Surface 与未打开详情不补读 |
| 丢弃一个已经发布的事件，再恢复可见 | 1 次项目版本查询、4 个可见首窗、2 次计数、0 次单卡补读；没有加载历史或其他项目 |
| SQLite 读取有实际活动的 Running Change | 80 / 800 条终态历史下均为 43 条 SQL、7,526 VM steps；0 次列计数，0 次 Session 回执读取 |

原生 Host 已执行两项活动契约：队列与 Turn 检查点不发布活动，持久提交的开始和结束各通知一次；无比较基线不误报列成员，Stop 变化独立标记。当前活动发布不再额外查一次角色，不查 Hosted 或 Accept 执行。已有 Stop All 可用性发生变化时仍需按 Running 筛选对账；该元数据与卡片窗口是独立读取。历史会话的实际 Turn 仍影响 Change 的 Stop 能力，但不会让当前 WorkRound 显示工作中。浏览器测的是 Host 发布之后的传输漏通知，不包括提交后 Host 本身未发布，也没有以夹具代替真实 Agent。

独立 CR 检查了当前/历史活动、详情误订阅、缺少比较基线、Stop All 和旧同步回执；相应修正保留各自原有 owner。恢复时的两批计数仍属于观察到的查询成本；本段未加入新的去重状态或补偿任务。后续阶段收拢 Board、Change 和 Coordinator 间的读接口以及剩余全路径验证。


本轮验证：OpenSpec strict 和 Scenario coverage 已执行；项目打开浏览器套件 19/19，新增精确事件路由后单独复跑通过；原生发布器 10 项、Session 活动与事件范围相关用例和 SQLite 实测通过。全量 Catalog Core 门禁 Run `2026-11-09T15-12-17-662Z-02b18eaa` 缺少 `SDABLE_TEST_RESOURCE_HOST`，未执行全量套件。全仓 TypeScript 检查因 `nativeTurnTime.vitest.test.ts:29` 的可选字段失败，干净目标分支复现相同诊断。改动保留于独立工作树，未以局部验证绕过提交门禁。

阶段二复测使用真实 SQLite。相同项目夹具从 80 增至 800 条终态 Change 时，Board 首窗为 19 条 SQL、2,595 VM steps，续页为 21 条 SQL、2,648 VM steps。另在同一 Running Change 下增长到 80 / 800 条历史锚点与终态 Turn，活动单卡均为 18 条 SQL、561 VM steps，当前筛选 Stop All 均为 11 条 SQL、433 VM steps。详情的 Session 子集均为 2 条 SQL、270 VM steps。三条路径都没有读取回执、执行列计数或计算 Session 导航计数。这里的 2 条语句只覆盖 Session 子集，完整详情仍有自己的 Work 和材料读取。关联 Session 数、未决交互及需要展示的轮次记录仍影响实际读量。计数和 VM steps 均为夹具的读集证据。

阶段二 CR 识别出 Stop All 不消费待处理交互，以及详情不消费 Session 导航计数。Stop All 的查询已去掉待处理交互。详情在同一 Project 快照中只取活动、会话身份及待处理交互事实。Rail 继续按自身导航范围读取计数。

阶段二 Host 的 Project Surface 窗口定向用例通过。详情与治理目录的 Host 接线通过合并的 cargo check。详情定向测试的完整 Host 链接耗时超预期，改用已完成的 SQLite 定向用例和轻量 Host 检查。

阶段三的治理目录拆分使用真实浏览器 IPC 夹具计数。打开 Board 时两个目录均为 0 次。Specs 发 1 次 OpenSpec 和 0 次 Principles。OpenSpec 响应挂起时打开 Principles，只发 1 次 Principles 和 0 次 OpenSpec。创建和 Draft 选择区只读取自己显示的 Principles。独立 CR 后，目录读取错误和重试归到对应目录、Draft 原则区或创建表单。治理定向 Vitest 46 项通过，另有 Draft 局部失败与重试用例通过。

普通 Change 详情从调用链移除 Git 材料观察与为其准备的 Workspace 复读。显式 Review 详情复用同一次材料观察，执行准入保留原路径。独立 CR 补齐 Ready 的多材料关联和缺少精确来源场景，只有持久 Review 的匹配依据可以提供记录结论。该读优化尚未测桌面页面耗时。

Ready 的双材料及原始来源缺失场景已运行通过。Header 与轮次历史定向验证 27 项通过，独立 CR 修复后复核无新增阻断。浏览器打开 Header 发 1 次控制读取，四次 Play/Pause 后仍为 1 次，历史读取为 0。只在实际显示的 Chat 请求历史。单条摘要事件丢失且窗口始终可见、没有新事件时，历史会在下次可见恢复或后续序号缺口对账。Header 仅在可见 Running 保留现有间隔的窄控制查询。

已接纳执行的普通步骤进展与重复通知各引起 0 次 Project Surface 补读。真实完成和首次出现的新执行各保留 1 次 Surface 刷新。浏览器实测覆盖正常进展、重复/旧 revision、完成和未知身份。Preview 与 Session 仍使用各自范围。

联合验证在单独工作树执行。两条 Playwright 场景复测了 Board 的普通通知、单卡、重复与可见范围恢复，以及已接纳执行的普通进度 0 次 Surface 补读、完成与新身份各 1 次。Header 和治理目录的定向用例共 43 项通过，Host cargo check、两份 OpenSpec strict 和 Scenario coverage 索引均完成。SQLite 按同一退休谓词验证，目标正常待处理交互可见，已迁移、其他 Change 和已回答的记录不可见。

联合独立 CR 修复了 blocker 决议与 ImplementChange 原回执结算的时序。精确目标仍由原 goal 的释放唤醒。Action Observation 现在从同一有序 SQLite 快照读取 Action 和当前控制，跳过前置重复 Work 查询及目标 Change 的完整 Session 历史。无 Change 的 AgentTurn 仍使用 SessionController 的目标 Session 读取。

独立 blocker Change 的 SQLite 决议首次 7 条 SQL、同命令重放 4 条，两条路径均为 0 次 Session、Turn 或交互表读取。异步推进仍需要读取目标 worker 的释放事实。v41→v42 定向迁移在隔离 SQLite 运行；未运行真实项目迁移或第三方 Agent。联合树的全仓 TypeScript 检查仍复现基线 nativeTurnTime 类型问题和既有未迁移的 wire.mjs。

SessionController / Coordinator 收口的读取审计：

| 路径 | 实际读取范围和对象 | 粒度判断 |
| --- | --- | --- |
| Board 分页与单卡发布 | Stage 和时间游标对应的一页，或指定 ChangeId。批量读取 Change 摘要、Definition 元数据、Requirement/关联 Change 的键、当前 Attempt、执行/恢复状态、WorkRound 摘要和 Session 活动/待处理交互 ID。卡片发布使用同一投影 | 分页和单卡范围合适。Board 与 Rail 共用的投影仍传输部分详情字段，也为 Rail 的历史绑定 Session ID 解码所选 Change 的全部轮次。可拆开这两类消费，分别验证当前轮次和历史归属 |
| Board 计数和 Stop All | 精确计数按筛选范围计算。Stop All 只遍历匹配的 Running Change，每批 100 个身份，发现可停止项即结束。读取活动、执行和恢复状态，跳过待处理交互 | 可独立于卡片加载。Stop All 批次仍需确认现有能力解释的全部输入是否都被消费 |
| Rail 首窗与续页 | 活动 Change 分组、对应 Session 导航行、全局 Session 首窗或续页、目标 Session 的 Review 摘要、Gate 配置。未读和事件数按已选择 Session 聚合 | Review 与导航按消费身份读取合理。消息很多的可见 Session 仍可能让精确导航计数变贵 |
| Change 详情与 Header / Action | 详情的 Session 子集只取身份、活动和待处理交互 ID。Header / Action 读取目标 Change 控制、当前 Attempt、当前执行和可恢复工作。Accept 只检查关联的 EffectReceipt | 普通详情和控制读取应分开。控制计算目前还复用卡片聚合；有 Accept 时会再次加载进度和逐步骤查回执，可在同一快照内复用或批量读取 |
| Play、托管观察与原 Turn 恢复 | Play 取 Change 记录、当前轮次和人工门槛。独立 Session 门槛按 Change 检查未解决的 formal/deferred 请求；轮次门槛由 WorkRound blocker 表提供。托管暂停只核对当前轮次及 worker/reviewer，启动重试按原 TurnId 读取 | 独立 Session 门槛和当前轮次各由一条业务 SQL 完成。Play 有 Ready 提交时仍读取该 Change 的 Work 集，释放结算仍读取目标 Session 以辨别最后一轮 |
| blocker 决议 | 当前 WorkRound 与目标 blocker 行，按原命令身份处理重试。Session 读取只可能发生在随后独立的 Coordinator 结算 | 决议和推进使用独立范围，存量已答复请求仍按现有恢复契约由 Coordinator 对账 |

这里的 EffectReceipt 是 Change 执行产生的副作用回执，例如 Accept 步骤和 Workspace 恢复。Session 命令回执是另一张表，用于命令幂等。SQL 语句数包括事务和元数据语句，不能换算为磁盘 I/O 次数。

本轮 SQLite 复测：80 / 800 条终态 Change 下，Board 首窗均为 19 条 SQL / 2,597 VM steps，续页 21 / 2,650，含活动的单卡 18 / 576，筛选 Stop All 11 / 433，详情 Session 子集 2 / 270，单活动 Change 的 Rail 首窗 48 / 7,325。精确计数均为 4 条，但从 508 增至 4,828 VM steps。此夹具不验证单个 Change 自身的 WorkRound 历史增长。blocker 决议首次 7 条、重放 4 条，均为 0 次 Session/Turn/交互表读取。浏览器夹具的普通 Session 和单卡通知均新增 0 次 Board IPC。原生人工门槛、WorkRound 控制及软暂停、Session 通知、SQLite 读量和当前轮次选择定向验证通过。独立 CR 复核了首次派发、原 Turn 恢复与释放/回执结算。

Rail 标题页与工作区导航收窄。项目会话每页 10 条标题和导航身份，SQL 同一语句最多查看第 11 个候选的键以生成游标。显示更多逐页追加，Session 变动后从最新页重新对账。Change 分组的 SQL 在分页前排除 Done、Cancelled，每页最多 10 个。工作区保留其他空间的有界导航，Changes 项目会话由独立标题页提供。

同一 SQLite 夹具的 Change 分组加工作区导航从 48 条、7,325 VM steps 降到 22 条、457 VM steps。独立标题页是 1 条业务 SQL。此计数未包含 Host 的连接租约检查、Gate 或 Runtime 装配。Rail 分组不再读取 Definition 联接、Requirement、关联 Change 或完整 schema 校验。共享工作区投影仍需当前执行、Accept、恢复与 WorkRound 相关事实。

Rail Change 分组现使用独立读投影：每页十个非终态 Change 的分组字段，加 Coordinator 的 WorkRound 摘要；SessionController 按当页 Change 身份读会话家族。Rail 不使用待交互处理 ID，轮次等待人工状态来自 Coordinator，项目会话仍走 1 条业务 SQL 的独立标题页。Board 刷新不会重读 Rail，Rail 分页不会发布工作区全量投影。

同一 SQLite 夹具中，80 / 800 个终态 Change 加 1 个无轮次和会话的 Draft，原分组加工作区导航均为 22 条 SQL / 457 VM steps，独立 Rail 分组加当页会话家族均为 10 条 / 149 VM steps，未查待交互、Definition 或回执。工作区开启时仍有自己的投影；这个比较不代表整个应用首屏、真实项目的活动轮次或用户可见耗时。

验证：桌面 Host 编译、桌面前端类型检查、OpenSpec strict 和 Scenario coverage 均通过。SQLite 验证两页各 10 个分组的会话家族不串页，以及活动、未读与待交互排除。39 个相关浏览器场景通过；子会话导航接线后另复验 3 项，未做桌面实机计时。

Coordinator blocker 摘要由 Host 发布。讨论面板按轮次消费记录，Rail 按 Change 应用轮次摘要，Change 卡片在同一 SQLite 读快照复用该摘要。Rail 浏览器用例确认决议更新目标分组，其他分组保持原节点，增加 0 次 Rail 查询。正式决议写入与重放分别为 7 / 4 条 SQL，均不读 Session、Turn 或待交互表。

Rail 会话家族查询使用现有 subject 和 parent 索引，跳过上下文 Change 引用。80 / 800 个终态 Change 的原 Draft 夹具均从 10 条 / 149 VM steps 减为 7 条 / 103 VM steps。Board 同类无轮次首窗为 17 条 / 2,507 VM steps。活跃单卡夹具仍为 18 条，VM steps 为 638（上一轮相同夹具为 576）。在同一 Change 有 80 / 800 条历史轮次时，轮次摘要均用 3 条 SQL，各只反序列化 1 个轮次对象，保留 81 / 801 个会话绑定。相应 VM steps 为 913 / 8,113，历史绑定读量仍随实际绑定增长。上述为夹具 SQL 证据，未测应用打开时间。

Project 布局 42→43 的生成列与索引沿用单一轮次 payload。定向迁移测试验证版本、旧 payload 保留、失败回滚和重启重试。Host 编译、桌面前端类型、OpenSpec strict、Scenario coverage 及 58 个定向 Vitest 用例通过。未对用户现有项目执行迁移或做桌面实机验证。

Coordinator 推进读面复测。已提交的 blocker 决议按 Change、Attempt 和 WorkRound 定向唤醒，后续领域通知从持久决定恢复到同一个结算入口。空闲启动与决议结算共享既有启动计划和项目文件提交门槛，定向决议和原 Turn 释放均经 SessionController 读取目标 worker 的最新 Turn。

Core 定向验证 3/3 通过。终态 Change 历史从 80 增至 800 时，空闲启动候选仓库查询均为 9 条 SQL / 176 VM steps，已有活动轮次时空闲检查为 3 条 / 53 VM steps。决议提交与重放为 7 / 4 条，Session、Turn 和交互读取为 0。SQLite 范围用例验证多个历史 Turn 只装载目标 worker 的最新一条，并检查持久决定可定位当前轮次、暂停后退出推进候选。以上数值未包含 Host 唤醒、回执结算、实际派发或页面耗时。

项目变更列表浏览器验证使用生产抽屉和共享查询缓存，模拟 Host 响应。收起状态 0 次列表 IPC，首次展开 1 次，加载反馈可见。首读在途收到 Board 列成员通知后，列表仍正常完成。相同查询收起再展开保持 1 次，主动搜索后累计 2 次。越界页校正后刷新失败保留原结果，隐藏编号页不参与 Board 成员判定。抽屉与共享摘要、计数的 22 项定向测试通过，OpenSpec strict 与 Current 场景映射通过。卡片阻碍弹窗和 Project SQLite 迁移仍在后续任务。

本批 Board 夹具为每页 20 张卡片，80 / 800 条终态历史。首窗均为 15 条 SQL / 2,211 VM steps，续页均为 17 条 / 2,280，无 Definition 表、需求关联或上下文关联读取。单卡摘要无活动轮次为 14 条 / 251，有活动轮次为 16 条 / 657。列计数仍为 4 条，VM steps 为 512 / 4,832。Board 卡片序列化省略 workspacePath，精确控制查询回读真实 Definition 指纹。上述统计为 Core 夹具，未含原生 IPC 和页面耗时。

v44 的隔离数据库验证从已登记的 v43 布局升级，覆盖错误 owner 拒绝、失败后回滚至 v43、重试提交、重新打开及不重复执行已提交步骤。Change、Attempt 与 blocker 引用可回读。v41–44、范围查询、工作区恢复及其他相关 Core 测试 74 通过，1 项既有生产体量用例保持忽略。本批持久列迁移范围为 Change 主表，其他领域表按依赖组推进。

桌面类型检查通过，卡片与共享列表的 35 项定向验证通过。卡片点击测试覆盖点击后读取真实准入、无当前选中 Change 时的启动恢复阻碍、验收成功与阻碍及迟到响应。独立审查复核 Board/Control 分界和新旧 owner 验证。Board 列状态的五项浏览器断言在本批与干净的 81524ae79 基线均出现同样失败，均在初始可见列数量检查处，期望 4、实际 2。没有修改对应测试或列可见行为。


本批 Change 详情首开直接发一次详情 IPC，Control 为 0。定向前端场景覆盖 Session/WorkRound 通知触发 0 次材料重读、正式 Change 更新、延迟通知合并、操作失败隔离及旧版本结果防回退。详情 Host 只观察 Coordinator 当前轮次的角色活动和未决 blocker ID，跳过独立会话目录及四个无消费者的 Work 表查询。当前完整详情仍读取证明材料；显式操作弹窗仍有通用 Control 消费者，后续需迁到各操作 owner。分支候选只枚举 refs，普通详情不触发此请求。

受管启动恢复按原 Change、原计划和原执行身份读取。UI 对已有失败版本要求观察到更新版本才能结算新一次恢复；未知结果回到原请求。Accept 未知响应测试观察到一次业务命令和按原身份回读。完整原生端到端与页面耗时未采集。

详情的 blocker 提示直接应用目标 Coordinator 摘要，定向浏览器场景验证设置和清除均为 0 次详情补读。最终定向测试 168 项通过，补充的轮次通知与详情状态测试 23 项通过，原有显式验收和返工弹窗 4 项通过。桌面源码类型检查和 Host 探针编译通过。全量测试类型检查仍有三个未修改夹具的基线错误。

聊天的当前 Ready 结果使用 1 条目标 Change 的业务 SELECT。查询按 Change 索引读取成功的 Ready 回执、对应 Action 和封存 Candidate 的键，只返回当前标题和原结果 Turn 身份；不读取 Session、详情或独立证明和评审数据。若目标已有失败的验收计划，继续复用既有 owner 的计划与必要步骤回执判定，其中计划包含原呈现依据。内存 SQLite 使用生产查询文本验证了原结果 Turn、项目隔离、未封存、同版本歧义、执行替换和旧 Rework 范围。未测桌面 IPC 延迟。

### 旧 Control 与项目总览读面退役

| Scenario | 定向验证 |
| --- | --- |
| 操作入口按所属事实读取 | `useApproveAndRunConfirmation`、`useCardPreparation`、`ReworkReviewBasis`、`AcceptRecoveryAction`、`HistoricalAcceptDialog` 及 Core 的原执行读取。未提交验收在离开后释放原命令，不保留详情租约。 |
| 证明材料只在相应内容可见时读取 | `useChangeVerification` 验证隐藏时零 IPC、首次打开一次、已读计数跨页签保留、旧依据响应不发布。SQLite 用例 `material_detail_and_verification_use_separate_sql_read_sets` 验证两套 SQL 读集隔离，过期请求不访问证明表。 |
| 活动通知与材料更新各自对账 | `useChangeProjection`、`WorkRoundHeaderControls` 和 `projection-notification-recovery` 验证轮次与 Session 通知不重读材料，正式材料更新和丢通知恢复走独立读取。 |

SQLite 夹具中，材料基础读取 13 条语句、200 VM steps，证明读取 13 条、211 VM steps，均含事务语句。材料基础读取没有证明表。证明读取没有 Definition 文档、项目效果状态、Accept 或清理回执。此计数不含 Host 排序、Coordinator 活动、IPC 或页面渲染。历史 80 / 800 条时，20 张卡片首窗均为 15 条、2,502 VM steps，续页均为 17 条、2,571 VM steps，活跃单卡均为 16 条、619 VM steps。单卡轮次和 Board 更新复用已读摘要。未测原生桌面耗时。

本轮定向前端测试 120 项通过，Core 聚焦测试 14 项通过。构建后浏览器的详情重复导航和漏通知恢复两项通过。Desktop Host 库与测试目标编译、桌面类型检查、OpenSpec strict、Current Scenario coverage 与源码行数检查通过。全量测试类型检查仍报未触及的 `nativeTurnTime.vitest.test.ts` 基线类型错误。浏览器验证使用模拟 IPC，原生 App 与真实 Agent 体验留待实机。

## Board 与整组读取退役复测

| 场景 | 旧 SQL | 新 SQL | 新 SQLite VM steps |
| --- | ---: | ---: | ---: |
| Done 首窗，20 张卡片 | 15 | 5 | 563 |
| Done 续页，20 张卡片 | 17 | 7 | 611 |
| 当前 WorkRound 活动更新对应卡片 | 16 | 4 | 107 |
| 历史轮次活动 | 原实现会重读单卡 | 3，仅 Coordinator 过滤 | 84 |
| Done 托管角标，指定身份批读 | 旧队列快照 | 1 SELECT | 未记录 |
| Action owner SQL 读取 | 14 SELECT（旧整组） | 4 SELECT | 未记录 |
| WorkRound owner SQL 读取 | 14 SELECT（旧整组） | 3 SELECT | 未记录 |
| Change 独立证明区 | 13 | 12 | 203 |

80 与 800 条终态历史的 Board 读量一致。语句总数包含事务控制，窗口夹具额外包含一次 data_version；Managed Host 使用现有进程内版本。卡片读集零 Session、Turn、Action、回执与项目 owner。该轮测量时 Host 的项目数据 owner 每次租用另有 2 条归属和版本复核语句。后续热租用复测见下节。历史角色未通过 Coordinator 筛选时为 0 次 Board 查询。原生页面耗时和真实 Agent 未测。

- 卡片首窗、续页与单卡裁剪由 `first_board_page_measures_sqlite_work_without_project_snapshot` 和 `turn_activity_reads_one_running_change_summary` 验证。
- 生产入口通过全局搜索分类；旧工作聚合名只出现在冻结原始格式和历史证据中，测试构造器仅经测试配置进入。
- 独立 CR 发现并复核工作区隐藏读、验收返工入口和历史 Preview 的验收状态边界。该轮保留了项目数据 owner 的租用复核。

本轮定向验证保留的失败证据：

- 前端类型检查、OpenSpec strict、Current Scenario coverage 映射、Host 库及测试目标编译通过。Board、Rail、Header、验收与 Session 恢复的定向前端用例通过 39 项。追加的工作区 IPC 断言独立复测通过。托管前端和 Core 定向验证分别通过 27 项和 11 项。
- Board 列布局用例 5 项在当前和改动前组件均报告只进入视口的 2 列，测试预期 4 列。Core 定向验证有 1 项在原二进制复现缺少当前 WorkRound 的拒绝。
- Host 的 28 项定向运行中 26 项通过。OpenSpec 诊断测试因测试机尚未确认 Node runtime 失败。证据回滚测试在读取断言前被布局检查拒绝其临时触发器；对照 HEAD 的读入口确认布局验证先于新旧读闭包，未用改动前 Host 二进制重跑此项。另有 3 项 Turn 回执测试通过。


## Project 热读连接复用

在实际 `read_owned` 路径给已经归还连接池的 SQLite 连接安装追踪。对比改动前后同一夹具，Board 每页最多 20 张 Done 卡片。

| 热路径 | 改动前 SQL | 改动后 SQL |
| --- | ---: | ---: |
| 只租用连接 | 2 | 0 |
| Done 首窗 | 6 | 4 |
| Done 续页 | 8 | 6 |

窗口语句包含事务控制，范围版本取自项目 owner。改动前租用执行 `PRAGMA user_version` 和 `project_storage_owner` 查询，改动后两者只在连接打开校验中执行。冷开、原生 IPC 和页面耗时未计入。

`authority_storage::owner::tests` 通过 12 项，覆盖冷开和热租用中替换、关闭栅栏与排空、重新激活后拒绝外项目文件。配置旧句柄、Authority 打开、写入提交前替换、数据库归属与错误项目发布的 5 项邻近用例通过。OpenSpec strict、Current Scenario coverage 映射与独立 CR 通过。受支持的替换按关闭、排空、重新激活执行。外部在同一文件身份上原地修改版本或归属超出此范围。

## 托管边界、定时读取与工作区退役

| Scenario 范围 | 定向证据 |
| --- | --- |
| Board 与 Header 空闲无周期对账 | 定向 Vitest 模拟 15 秒可见空闲。Board 只有首个版本请求，Header 在监听安装后只发首次控制请求，共享投影不发周期版本请求。另验证 Board 恢复可见时的一次检查、序号缺口、重复通知和首读并发。 |
| 托管候选、首屏与工作事实 | SQLite trace 验证自动 Draft 与人工托付各 1 条 SELECT。页脚 2 条 SELECT 加读事务，不访问 Change、WorkRound 或 Session 表。浏览器验证首开 1 次摘要 IPC，展开后 1 次详情 IPC，以及监听失败后重试。独立 CR 核对生产托管不持有 SessionController 查询入口，原 Advance 和 Continue 恢复由 Coordinator 返回原执行结果。 |
| 工作区按各自范围加载和更新 | 在含 80 或 800 条终态历史的 fixture 中，空 Settings 会话空间各 4 条语句、134 SQLite VM steps，独立 Rail 为 7 条、110 steps。先前聚合 Rail 基线为 20 条、497 steps。Preview 按当前 Attempt 返回运行绑定和截图，底层 Runtime owner 仍读取并解码项目的 RuntimeStore 配置行。 |
| 原行为与独立审查 | 已处理 Header 首读和控制提交通知、托管容量重算及串行验收、队列提交后通知、权限跳转、Preview 目标、强制 Accept、Session revision 与切换 Change 后的迟到讨论读取。Host owner 静态检查与改动前对比均为 32 个既有命中，本轮无新增。 |

SQLite 数字来自定向 fixture，浏览器请求计数使用模拟 IPC。未采集生产页面耗时，也未执行实机或真实 Agent 全链路。

最终验证包含 Host 定向测试 38 项、Core 托管 32 项、事件与托管等定向 Vitest 131 项、工作区定向 Vitest 128 项及相关 Playwright 验证。不同前端批次的测试范围部分重叠。应用 TypeScript、OpenSpec strict、Current Scenario coverage 和源码行数检查通过。全仓测试 TypeScript 仍报旧夹具类型错误。用户实机体验和生产耗时待确认。

## 退役旧托管操作

「项目打开时解除退役操作的活动关联」由 Core 的 `project_open_retires_legacy_links_without_rewriting_original_operations` 覆盖。SQLite 夹具分别以旧 Advance、Continue 和现行 Start 的未知结果重开项目，核对旧活动关联解除、原操作记录和结果保留、现行 Start 活动关联保留，以及重复打开无需新增 revision。托管定向 Core 测试 33 项通过。生产代码已移除旧操作的 Session 观察、结算和 Turn 唤醒入口。

## Done 计数与讨论进度订阅

- 「Done 分页和变动不读取计数」由真实 Board 组件的浏览器用例验证。Done 首次显示、加载更多、精确成员变动和项目范围失效共请求四次卡片页、零次 Done 计数。Running 仍请求计数。80 / 800 条 Done 的 SQLite 夹具中，20 张卡片首批与下一页分别为 5 条 / 563 VM steps 和 7 条 / 611 VM steps，均不含计数。单独调用旧计数读面时为 4 条，成本分别为 506 和 4,826 VM steps。
- 「可见轮次进度直接观察 Coordinator」由讨论组件和历史读取的浏览器用例验证。普通会话、无 Change 会话、隐藏进度、其他 Change 通知和纯活动通知触发零次历史 IPC。首次绑定和打开已绑定角色各一次，当前 Change 的轮次变化触发一次。通知缺口按已打开的 Change 回读，在途旧响应和失败重试也有覆盖。
- 会话导航沿用原读取入口，所选 Session 的轮次归属改为一条 SQL，跳过整个 RoundStore 解码。80 / 800 轮压力夹具中，未绑定的同 Change 会话判定分别为 1,315 / 12,835 VM steps。可见讨论的一次历史读取在同一 80 / 800 轮夹具均为 12 条 SQL，分别为 2,056 / 18,616 VM steps。Rail 历史关联原有读集复测保持 3 条 SQL。浏览器 IPC 与 SQLite 夹具均未测量原生应用端到端耗时。

## 按 Session 定位轮次归属

在相同的 80 / 800 历史轮次夹具中，普通会话未命中的 SQLite 语句数均为 1，VM steps 从 1,315 / 12,835 降为 33 / 33。填满 reviewer 绑定后，未命中仍为 33 / 33。已绑定 worker 或 reviewer 的当前和历史结果分别为 56 和 57 步，在两个规模下均为 1 条 SQL。执行计划分别用 `work_rounds_session` 和 `work_rounds_reviewer_session` 查找 Session。Rail 历史关联复测保持 3 条 SQL、924 / 8,124 步。

「相邻版本增加 reviewer 绑定索引」由 v45 单测覆盖。它验证 v44 暂存副本转换、失败回滚、重新打开后继续、提交后不重做，以及原轮次 JSON 和两种角色归属保留。完整 Project 注册链和发布清单测试通过。

## 托管写入与 Header 控制收口

| Scenario | 定向证据 |
| --- | --- |
| 单任务命令只读写所属记录 | 两个活动托管任务的同一仓储事务 SQLite trace，不计事务控制语句。接管 2 读 / 2 写，验收接纳 2 读 / 3 写，重复结算 1 读 / 0 写，暂停 1 读 / 1 写。原实现接管、验收接纳与暂停读取配置、活动任务和关联操作后全量写回；重复结算原先也先读取三者。现有调度测试覆盖跨任务名额、失败回滚和重启。 |
| Header 集中控制与投影读取失败仍可停止 | Header 控件浏览器测试复用现有工作区分区及真实失败检查。Board 卡片按列可见加载、Done 无计数和已加载分页串行回读经列状态浏览器测试验证。 |

Core 托管定向 34 项通过。Board、Header、Rail 和 Session 操作定向 60 项通过。Idle 浏览器套件的两个失败在还原原始 mock 后复现，分别涉及草稿 transport 准备和轮次刷新按钮。OpenSpec strict 与 Current Scenario coverage 索引通过。SQL 追踪使用实际仓储命令及测试连接中的 SQLite 数据库副本，未测原生 App 耗时。

## 队列、讨论和轮次增量实测

以下均为真实 SQLite 夹具，VM 步数衡量 SQLite 执行工作量。

| 路径 | SQL 前 → 后 | VM steps 前 → 后 |
| --- | --- | --- |
| 队列投影，80 个历史 Turn | 28 → 6 | 8,685 → 217 |
| 队列投影，800 个历史 Turn | 28 → 6 | 81,405 → 217 |
| 普通 Agent 讨论 | 19 → 15 | 240 → 224 |
| 轮次首开／恢复，80 条历史 | 12 → 4 | 2,056 → 541 |
| 轮次首开／恢复，800 条历史 | 12 → 4 | 18,616 → 4,861 |
| 单个轮次变化，无附属记录，80 或 800 条历史 | 12 → 4 | 2,056／18,616 → 125 |
| 单个轮次变化，带提交、评审及交接，80 或 800 条历史 | 7 条精确查询 | 255 |

每次队列通知复用同一份读取。单轮次增量以请求的 ID 做主键定位，有关联的提交、评审和交接分别按关联 ID 查询。独立复核发现 SQLite 可能选择整段 Change 轮次索引，改用请求 ID 驱动查找并用增长夹具验证。两组浏览器用例 13 项通过，覆盖可见订阅、首次绑定、原轮次合并、重复、恢复和未绑定会话。普通会话打开只定位 Session 绑定，未绑定时不读轮次历史或 Board。Rail 的历史关联范围不在此批次。

v46 和 v47 的相邻升级、历史校验、回读及失败重试见各自的 [Session 归属](../scope-session-project-ownership/tasks.md) 与 [WorkRound 归属](../scope-work-round-project-ownership/tasks.md)。现有业务记录仍保留有实际用途的 ProjectId 归属。

Catalog 的 Board 浏览器脚本继续覆盖时间筛选、游标、搜索、列表恢复和键盘交互，并验证 Stage 首窗共 4 次页读取、Done 计数 0 次、运行卡片进出只影响 Running 页，以及列表首次展开才读取且复用缓存。Session 建立浏览器用例 2 项通过。两者使用模拟 IPC 与实际前端组件。


## 托管和详情的 Session 读取退役

Host SQLite trace 使用有已绑定 worker、已提交活动 Turn 的暂停 Running 夹具。托管的 Coordinator 工作事实读取为 3 条 SELECT，存在显式 Human 门槛时为 2 条，回答后恢复为 3 条，三种状态均为 0 条 Session 表查询。Change 详情的材料读取与 Coordinator 投影均为 15 条 SELECT，其中 Session 表查询为 0。此计数不含有序读取的快照建立、托管任务的生命周期与 Accept 查找、IPC 或页面耗时。原实现同一分支分别有 2 条和 1 条 Session SELECT，系调用链核算。

门槛从 SessionController 的已提交交互事实按 Change 身份更新，项目打开复用现有快照。普通问题不发布门槛变化，显式 deferred 或 Human blocker 仍等待 Human 决议，真实回答清除门槛。Change 的执行状态为 Coordinator 投影，移除详情执行状态的 Session 身份。移除 Session 实时发布器对 Board 的直接回读。真实 Board 组件的模拟 IPC 浏览器复测首次 4 次页请求，收到普通 Session 和其他无关通知时增加 0 次页请求。

前端定向 64 项和桌面 TypeScript 通过。独立 CR 复核了门槛的提交、恢复及退出边界、托管和详情读面，以及普通 Session 通知范围。

## Board 当前轮次状态直达单卡

Coordinator 的当前 worker/reviewer 活动只读取目标 Change 的轮次状态和已有 Change revision，并在原 Board 事件中发送播放、执行和等待人工状态。真实 SQLite 定向 trace 为 1 条 Coordinator SELECT、0 条 Board 卡片 SELECT，含合成 Tauri 事件的真实 Board 浏览器组件测得新增 0 次 IPC。Change 材料、列成员和排序变化继续按原有 Change 通知处理。普通 Session 消息触发 0 次 Board IPC，普通讨论及项目页码列表均不消费轮次卡片增量。

轮次状态更新以已加载的 Running 卡片为目标，可与在途首窗合并。重复、旧 Change revision、错误阶段和无卡片的通知均不触发单卡或整列补读。已订阅期间的传输顺序缺口复用既有有界恢复。

独立 CR 复现了首窗和整卡快照先于活动更新采样、却后于更新送达的顺序问题。Host 复用项目读取顺序，按实际采样顺序入队，首次查询种子不作为已发布状态。Host 发布定向用例 12 项通过。前端先取得既有项目级事件基准，再读取首窗，避免版本 IPC 抢先丢掉在途事件；这次调整复用原 IPC 且不增加 SQL。已有丢通知恢复只在返回可见状态或明确缺口时工作。

最终 Board 前端定向 21 项、Host 相关定向 30 项、桌面 TypeScript 和变更的 OpenSpec strict 均通过。原生端到端时间未测。

「阻塞任务的人工启动事实」「人工启动结束保持真实结果」的队列展示由 `OrchestrationControls.browser.vitest.test.tsx` 的人工启动参数化场景覆盖，验证等待原因、超额或暂停提示、独立计数和终态退出队列。
