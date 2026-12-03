# 实现与修复验证

日期：2026-10-05。实现位于 `codex/change-history-projection`，以 `0713841744f510c4187c54af9076b18c12e1831d` 的完整方案为施工依据。原查询时窗口聚合已由原事件同事务维护的节点、成员和步骤关系替换；Project layout 6→7 与 event schema 1→2 已接线。以下记录实际执行结果，末尾原方案和前版试作记录保留其当时语义，不用于证明当前实现。

## 当前证据

| 检查 | 实际结果 | 证明范围 |
| --- | --- | --- |
| 相邻存储与恢复聚焦检查 | 89 passed | 真实历史格式、6→7、业务保留、失败回滚、丢响应、重启和原回执；后续完整 Core 复验仍独立记录 |
| 完整 Core / Host Catalog（修复前） | 1493 passed / 54 skipped / 5 failed；exit 1 | run `2026-10-05T10-39-41-333Z-ebbeea33`；Core 718 passed / 2 skipped，Host 775 passed / 52 skipped / 5 failed |
| Host 真生产者合约 | 2 passed；exit 0 | `.test-results/history-host-contract.log` 与 JSON；真实 Work 写入、Host 序列化、结构化冲突、重新打开回读 |
| Host DTO 到完整 Detail | 最终源码复验通过；exit 0 | `.test-results/history-host-consumer-final.log` 与 `.test-results/history-host-consumer/result.json`；数据来自上述生产者，浏览器传输为 fixture，不是原生 IPC 或 Provider 证据 |
| 真实类型编译政策反例 | 正常构建通过，3 个漏配变异均被编译器拒绝 | `.test-results/history-policy/compile-563ZzD/report.json`；真实 HistoryData、ActionKey 和必填 time_kind；当前三个源文件摘要仍与该报告一致 |
| 历史浏览器 Catalog（刷新修复前） | 97 passed / 8 failed；exit 1 | run `2026-10-05T11-01-06-906Z-7cf241f1`；8 项均为下方既有 evidence review 基线，历史及工作空间本轮用例通过 |
| 刷新修复后历史浏览器 | 30 passed；exit 0 | `.test-results/history-refresh-fix-browser.log`；含 4 个有界回归用例，覆盖两类在途通知、首步骤、三种子页尾增长、未读游标和已读步骤窗口更新 |
| TypeScript | 4 projects、709 sources 通过 | `.test-results/history-refresh-fix-types.log`；不是产品运行证据 |
| 前端 Catalog 构建（刷新修复前） | 1 definition / 3 steps passed；exit 0 | run `2026-10-05T10-24-52-582Z-06b88ebc`；修复后复验待记录 |
| 原生本地验收 | failed；exit 1 | `.test-results/history-native-local-final.log`；App 启动后 create_change 返回 40106，Project data unavailable，根本原因尚未确认；未到达显示和重启验收 |
| 真实 Provider | 未执行成功 | 先前自动审批审查拒绝具体目的地和数据范围尚未授权的 Codex 调用；没有绕过或在本轮重试 |

## 最终修复收口记录

- 新独立上下文 reviewer 完成有界只读审查，并直接重跑最新 hook 的隐藏中断、by-id 重试与通知交错、步骤窗口失败恢复反例。原三项及新归组问题已关闭，未发现当前仍阻止代码合并的可确认缺陷。该结论为 Agent 代码审查声明，不是 Human Accept、原生观察或发布证明。
- 最新历史聚焦浏览器 34 / 34 通过：`.test-results/history-refresh-recovery-browser.log`。此前三个受影响文件整轮 67 / 67 通过：`.test-results/history-refresh-final-browser.log`；后者在最后 by-id / 窗口恢复修订之前，最终 Catalog 独立补验。
- 最新 TypeScript 4 projects / 709 sources 通过：`.test-results/history-refresh-recovery-types.log`。
- 错误生产、边界、消费者契约 54 / 54 通过：`.test-results/history-refresh-error-contracts.log`。独立运行不冒称后续未执行的完整 Catalog 步骤通过。
- 完整 Core / Host Catalog：run `2026-10-05T11-18-24-392Z-54576fd8`，1497 passed / 54 skipped / 1 failed，exit 1。Core 718 passed / 2 skipped，Host 779 passed / 52 skipped / 1 failed。唯一失败为既有 `malformed_application_json_keeps_parse_cause_through_maintenance_refusal`；本轮 layout 7 链和未知表拒绝的 4 项失败均已通过。之后六个 Catalog 步骤未执行，相关错误消费者另有上述 54 项证据。该 run 的受影响 Rust 源码在后续前端修订期间未再改变。
- 三项相关 Change strict 通过；coverage 84 / 84，无重复 Scenario；源文件大小检查与 diff --check 通过。
- 最终历史浏览器 Catalog：run `2026-10-05T11-31-53-146Z-2227b0c1`，105 passed / 8 failed，exit 1；本轮历史 34、workspace 33、content 2 及 detail contracts 15 项通过。8 项仍为原先记录的 evidence review 基线；未跳过或更改断言。日志 `.test-results/history-refresh-final-browser-catalog.log`。
- 最终 frontend-build Catalog：run `2026-10-05T11-36-18-632Z-f6ee4172`，1 definition / 3 steps passed，exit 0；日志 `.test-results/history-refresh-final-build-catalog.log`。
- 最终 Host DTO 到完整 Detail 复验通过：`.test-results/history-host-consumer-final.log`；仍为真实 Work / Host 来源加浏览器 fixture 传输。
- 精确提交范围 78 个文件；修改文件均低于 900 物理行，既有 Current / Catalog 无本轮变更。Git 提交与合并以实际 Git 历史确认，不由本记录推断 Accept。


## 第一轮独立审查与统一修复

用户要求独立上下文只读代码审查后再决定合并。第一 reviewer 确认 3 个 P2：读取中通知被消费但无后续读取；已展开零步骤节点新增首步不读；尾部成员增长超过一页却保留旧 null 续页游标。反例运行当前 hook 并模拟 hooks / DOM / 传输；不是原生复现，也没有单独落盘的正式运行报告。用户随后明确授权统一修复并要求新独立 review。

根因归属 `useHistoryReading` 的刷新与阅读 slot 生命周期。修复保留 busy 时的 dirty，并在已授权视图完成读取后合并处理积压；不把初始挂载误作通知。已展开节点按需读取首次步骤；已读步骤只刷新当前可见的有界窗口。步骤、节点成员和已展开执行关联到尾后各读取一次新尾页，保存新的 nextCursor / endCursor；仍有未读页时保持原游标。成员原件不可变，因此不重复重读已读成员。局部错误继续由对应页显式重试，通知不吞错或自动重试。

新独立 reviewer 随后确认同根因的第四个边界：by-id 刷新中途隐藏 / 切换视图时，已消费 dirty 而子页阶段未完成。当前修复只在整个所需刷新完成后确认消费；退出时恢复原视图 dirty，保持隐藏零读取，返回后续读。该边界另有两种导航中断的浏览器回归，并交由同一新独立 reviewer 核对最终源码。

同一新 reviewer 继续在刷新边界归集 by-id 重试与窗口恢复：by-id 读取曾绕过分页 slot 的代次 / pending 管理，成功重试也未清自身失败；现由独立 nodeRefresh owner 管理，通知在读取中排队，错误与分页各自保留。步骤已读窗口显式重试成功后恢复原本未完成的一次尾部发现，失败不自动重试。新增两项浏览器用例与 reviewer 的最终内存反例均通过，未引入第二事件 / 状态权威。

修复前 Host 的 3 个升级测试仍按 layout 6 断言五步链、最终版本与待执行数量。现按真实已登记 6→7 更新到 layout 7，并保留原失响应、失败处理、缺相邻步骤、正式数据无写入及已完成回执不变断言。未知表测试仍拒绝，原泛化 schema 错误丢失了对象名；在 schema owner 恢复差异对象诊断，保留原测试而不削弱准入条件。另一个 malformed_application_json 错误来源数量失败是既有基线，未修改。

## 交付限制

- 本次是 Proposed 实现和工程验证；Current、Catalog 的行为权威未提前推广，也未推断 Human Definition 确认或 Accept。
- 原生和真实 Agent 尚未闭环；本次浏览器回归、模拟传输、静态 review 和 Git commit 不能替代它们。
- 既有 Catalog 9 项旁路失败继续保留，不跳过、不改为成功；新增同范围失败逐项归组后处理，不能混为基线。
- 所有旧历史基线清理只在隔离测试来源和备份转换步骤中验证，未对用户生产资料执行升级或清理。

---

以下为先前方案阶段与试作历史记录，其中“本版 / 当前 / 本轮”均指当时阶段。

# 本版方案验证

日期：2026-10-05。范围仅为 `refine-change-history-projection` 三份 delta 与设计 / coverage / tasks，以及 `consolidate-storage-and-unify-upgrades` 两个重叠 Requirement 的明确例外协调。Current、产品源码、真实数据库与 Provider 均不由本轮方案修订改变。

用户已选择同事务物化摘要，并允许舍弃旧未对外展示历史。因此下方前版记录中的“正文窗口边界待确认”已由本版方案替代；当前查询时窗口聚合是待删除的试作，不再作为候选完成路径。新方案的存储、长过程、实时节点分页和可见页签激活尚未实施。

## 本版检查结果

| 检查 | 实际结果 | 证明范围 |
| --- | --- | --- |
| refine-change-history-projection strict | 通过，exit 0，issues=[] | 本版三份 Proposed delta 的结构 |
| consolidate-storage-and-unify-upgrades strict | 通过，exit 0，issues=[] | 限定例外协调后的格式；其余 Scenario 不变 |
| unify-change-workspace strict | 通过，exit 0，issues=[] | 原已协调的历史推进 Scenario 仍有效 |
| delta 与 coverage | 84 / 84，一一对应，无重复 | 历史 50、呈现 17、存储 17；45 个 Scenario 不在 Current 中 |
| 完整 MODIFIED 保留 | 36 个 Current Scenario 原文一致；3 个有意修改 | 历史推进、旧 Delete 重放例外、决策展示历史清理例外明确修改；无遗漏 |
| 真实源政策清单 | HistoryData 32 / 32、ActionKey 13 / 13 | 45 项均有时间政策；仍须编码后重新证明穷尽编译约束 |
| 历史推进 active 协调 | 同名 Scenario 正文相同 | 与 unify-change-workspace 无目标冲突 |
| 本 Change 内部链接 | 21 处可达 | 本版正文与保留验证记录的本地 Markdown 链接 |
| diff / Current 范围 | diff --check 通过；Current 和 Catalog 无 diff | 本轮不推广、不调整 Catalog 绑定 |
| sol6.1 只读设计复核 | 发现 1 项重要遗漏，修订后确认关闭；无剩余具体阻塞反例 | 检查稳定顺序 / 封存、同事务、基线边界与旧格式；不是代码或产品验证 |

复核发现已读到末尾时仅刷新已有 nodeId 会漏掉新主线节点。现已明确保留 endCursor、active 且到尾时一次有界 after-tail 查询，新增对应 Scenario；步骤与成员沿独立游标读取，不循环预取。额外明确了 Human 只发布关联封存片段已有事实、无可信片段时不补造过程的边界。

本轮实际执行三个 Change 的 `openspec validate <change> --strict --no-interactive --json`，并以只读文档解析脚本对照 Current、84 条 coverage、真实枚举、重叠 Scenario 和本地链接。脚本未写成产品测试。精确 staged 审查与本轮方案 commit 只包含下方范围列明的文档；产品源码与数据库未在本轮改变。

## 本版交付边界

- 只修改本 Change 的 8 份文档及存储 active Change 的 proposal / spec 两份协调文件，共 10 份；工作树中的前版产品试作保留，不能混入本轮方案 commit。
- 新存储版本、旧展示清理及新的查询协议尚未执行，未删除任何实际历史或业务数据。
- 前版通过仅保留其实际证明范围；完整 Catalog 的 9 项旁路失败与原生 / Provider 未验证继续如实记录。
- 原生真实 Codex 调用先前遭自动审批审查拒绝；本版不重试、不绕过该目的地及数据授权限制。
- 计划审查与 Git commit 不构成 Definition 确认、Human Accept、Current 推广、合并或发布。

---

以下为前版原始记录，各段“当前 / 本轮 / 待确认”均指其当时阶段；不得以这些字样覆盖上方本版状态。

# 前版方案与试作证据（历史记录）

日期：2026-10-05。下方先保留方案阶段记录；实现阶段证据在末尾单独记录。方案阶段范围仅为 refine-change-history-projection 及 unify-change-workspace 的历史推进协调。

## 本轮检查

下表为按预设长程 / 瞬时类型修订后的方案检查；产品验证仍全部待执行。

| 检查 | 实际结果 | 证明范围 |
| --- | --- | --- |
| 新 Change 的 OpenSpec strict | 通过，0 issues | Proposed 结构与 delta 格式 |
| 协调后的 unify-change-workspace strict | 通过，0 issues | 同名历史推进条款同步后的格式 |
| delta Scenario 与 coverage 对照 | 35 / 35；全部产品验证标为待执行 | 验收计划没有遗漏，不表示用例已实现或通过 |
| MODIFIED 的 Current Scenario 保留 | 11 个未修改 Scenario 正文保持一致，历史推进 Scenario 为显式修改 | 没有因完整块替换遗漏相邻行为 |
| 初始政策与真实源枚举对照 | HistoryData 32 / 32，ActionKey 13 / 13，无额外项或重复项，45 项均有明确时间类型政策 | 本次方案覆盖当前类型，不等于已实现编译期保证 |
| active 历史推进 Scenario 对齐 | 两份 delta 的同名 Scenario 内容一致 | 中央主轴、预设类型与统一结束时间使用同一目标 |
| 旧时间分类规则残留 | 当前方案无按单次耗时分类的旧阈值或区间摘要要求 | 只检查文档，不声明实现已替换 |
| 本次文档内部链接与空白 | 25 处本地链接可达，无尾随空白 | 只检查新增文档和本次协调内容 |
| Git diff --check / git diff --cached --check | 通过 | 本轮文件差异与暂存格式 |
| Current / Catalog 范围隔离 | openspec/specs 与 quality/catalog/definitions.json 无 diff | 没有推广 Current 或篡改现有 coverage 权威 |

实际命令：

~~~sh
node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate refine-change-history-projection --strict --no-interactive --json
node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate unify-change-workspace --strict --no-interactive --json
git diff --check
git diff --cached --check
git diff --exit-code -- openspec/specs quality/catalog/definitions.json
~~~

补充运行只读的文档结构核对：解析两份 delta，逐项对照 coverage、Current 未修改 Scenario、真实 HistoryData / ActionKey、协调 Scenario 和本次本地链接。首次方案的辅助核对曾因检查脚本的标题正则跨行贪婪而失败，修正后通过；本次另对预设时间类型、更新后的 35 个 Scenario 和旧规则残留重新核对，没有为通过检查改写产品或放宽断言。检查未作为新增产品测试文件写入仓库。

## 已有维护提示

此前方案提交时通过现有 loadCatalog / validateCatalog 只读入口检查 Current Catalog，命令退出 0，返回 scenarioCount=1548、definitionCount=39、testSetCount=2、needsMaintenance=36。

36 项维护提示保留，本次未重跑 Current Catalog；不能把结构校验通过写成无维护事项。相关 Current 与 Catalog 文件未被本轮修改；该提示不阻塞 Proposed 文档交付，本轮不扩展调查或修复，也不把它作为本方案产品验证结果。

## 证据边界

- 只编写 Proposed、设计、实施任务与覆盖计划；没有修改产品实现或持久数据。
- 本轮没有执行产品 Core / Host / 浏览器 / 原生 / Provider 验证，不能声明行为已成立。
- typed 映射尚未实现；编译漏配反例、预设时间类型、结束时间 / 耗时、跨页、角色、视觉等场景均待后续实施验证。
- Current 不变；未触发 Definition 确认、Human Accept、生命周期推进或发布。
- 本次修订范围仅为现有 Change 的 7 个文档及既有 active Change 的 2 个协调文件；已审查 staged diff，未纳入其他工作。


## 实现阶段（进行中）

实现位于独立分支 `codex/change-history-projection`，基于方案提交 `34d21d23ba3a1d3d4c013ef92fcbc5e0b392e060`。Core 负责唯一展示政策及有界投影；Host 沿用历史命令直接返回 DTO；前端读取同一版本化页面中的 `timeline` 和 `items`，原始正文仍从既有明细命令读取。Current 尚未推广，未发生 Human Definition 确认、Accept、合并或发布。

| 检查 | 当前实际结果 | 证明范围 |
| --- | --- | --- |
| Core 历史聚焦测试 | 最终 30 passed，exit 0 | 投影、真实 SQL 分页/版本/未知类型、原件读取、时间矩阵、步骤周期及执行身份；含统一可见性修正 |
| 四个隔离编译反例 | 全部预期 exit 101；真实 HistoryData / ActionKey 新变体触发 E0004，删除事件 / Action 必填时间类型触发 E0061 | 对真实源枚举及政策参数的编译约束；临时副本已删除，随后政策按职责机械拆分，反例未重复运行 |
| TypeScript | 4 projects、705 source files 通过，exit 0 | DTO、消费者与原生验证脚本接线；新增 Node 验证改为直接读取 Core 错误目录后重新通过 |
| 受影响浏览器三文件 | 56 passed，exit 0 | change-history 21、execution-workspace 33、execution-content 2；真实 Detail 外壳加 fixture DTO，不是原生或 Provider 证据 |
| frontend-build Catalog | 1/1 checks passed，3 steps passed，exit 0 | 生产构建、产物边界与分包检查；run `2026-10-05T06-09-23-001Z-8e95bdbb` |
| 完整 Core/Host Catalog | exit 1；Core 706 passed / 2 skipped；Host 778 passed / 1 failed / 52 skipped | run `2026-10-05T06-12-57-382Z-90709be3`；该冻结快照在后续可见性修正之前，修正后另有 30 项聚焦证明；失败后六个后续步骤未执行 |
| Current Catalog 只读覆盖快照 | 1548 Scenarios、1515 有绑定、1512 可执行、36 maintenance；change-event-history 36/36 有绑定且可执行 | Current 的覆盖状态；35 个 Proposed Scenario 不计为已推广的 Current |
| 完整历史浏览器 Catalog | exit 1；92 passed / 8 failed | run `2026-10-05T06-30-53-666Z-130a3073`；包含本次 change-history 21/21、execution-workspace 33/33 及 Detail 合约 15/15 通过 |
| 纯本地原生打包 | 重试 exit 0，bundle 资源检查通过 | 2026-10-05T06:42:50.793Z；仅构建隔离身份 App，未启动 App 或 Agent；证据路径见下文 |
| 原生 / 真实 Agent | 尚未执行成功；真实 Codex 调用被自动审批审查拒绝 | 首次 Host 编译曾因磁盘不足停止；后续命令遭拒未执行；本地打包成功不能代替原生或 Provider 观察 |
| 最终文档与范围核对 | 两个 active Change strict 均通过；coverage 35/35，11 个 Current Scenario 保持一致，24 个 Change 内本地链接可达，协调 Scenario 一致；diff --check 通过，Current / Catalog 无 diff | 仅证明 Proposed 格式与本次范围，未消除待决定的正文边界 |

### 已观察到的失败与环境处理

- frontend-build 首次 run `2026-10-05T06-00-28-242Z-e8ed66c1` 在冻结依赖时拒绝逃出材料根的符号链接，构建未执行。独立工作树的 `node_modules` 已改为现有安装的独立 CoW 副本；相同 Catalog 重试通过。未修改 runner，也未重装或修改主工作区依赖。
- Core/Host 首次 run `2026-10-05T06-11-12-322Z-92669e5d` 因独立工作树没有 `cargo-nextest` 而在执行前停止。重试通过 `SDABLE_NEXTEST_PATH` 读取既有工具，由 Catalog 冻结工具；没有跳过测试或改变断言。
- 首次原生入口的 Host 编译返回 exit 101，原因是构建 `libsdable_core` 时 `No space left on device`。只清理本任务工作树的可重建 debug 缓存，后续使用 debug=0 / incremental=0 串行构建；未删除其他工作树、运行数据或证据。
- 早期扩展浏览器检查包含 readable-evidence-review 的两项失败，现象为 ResizeObserver / 错误提示遮挡。它们未被本次改动修复、跳过或改断言；完整历史浏览器 Catalog 的后续结果需独立记录。

### 尚未收口的边界

- 现有历史表没有独立轻量展示字段；Core 当前在同一快照中一次批量解码本页最多 100 条及之前最多 100 条已存事件 JSON，不读取引用资源原件。是否将这一有界读取方式纳入方案的正文按需边界，已交用户选择；尚未收到决定，未更改该条 Spec。
- 覆盖核对补齐了快慢与成功/失败/取消矩阵、逆序时间、同一步骤第二周期、无起点已结算步骤和不同执行身份的交错/重试；最终 30 项聚焦测试通过。
- 正常 hidden/detail 片段误提升与显式重试漏提升已由同一 Core 边界修正：先按真实事实决定可见性，再按完整性决定聚合；本次有界上下文只为精确执行身份保留已观察到的失败、Human 或 supersedes 原因。首次新增投影回归 17 passed / 5 failed，统一修正后同组 22/22、整个历史模块 30/30 通过。普通未知步骤及孤立 detail 事件仍在 raw 中可读，不因缺起点抬升到 main。
- 原生和真实 Agent 验证采用隔离应用身份与临时项目，计划通过真实 Codex 准备 Definition instructions 产生 Action/步骤/结算，再核对主线、原件、主题/窗口与重启回读。测试 Draft 是明确标记的非授权输入，不能当作 Human 确认或 Accept。


### 本轮旁路失败与审批限制

- Host 唯一失败：storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal，位于 src-tauri/src/storage_maintenance/tests.rs:59；错误诊断的 sources 数组长度未满足“至少 2”的断言。该测试及所属存储维护、存储兼容、错误模块均未被本任务改动。只检查了失败证据与责任边界，没有扩大修复，也未另做基线重现。
- 历史浏览器 Catalog 的 8 项失败：evidence-review-entry 一项预期无额外调用但观察到 get_agent_permission_attention；readable-evidence-review 七项在项目打开、证据/运行页面和目标编辑交互中出现多 dialog、ResizeObserver 错误提示遮挡或导航元素脱离。后者本任务仅为其空历史 fixture 增加 timeline 字段，没有改相关断言。首次局部扩展检查曾观察到其中两项失败，此次补充完整结果；不将未重现的部分断言为已确认的历史基线。
- 没有把这 9 项失败改成通过、跳过或移出 Catalog；相关治理收口仍不完整。
- 自动审批审查拒绝了包含真实 Codex 调用的原生命令，理由是尚无对具体外部目的地及数据范围的明确授权。被拒命令没有启动 App 或 Agent；已将当前 Codex 连接与临时项目、测试提示词、内置指令和工具模板的限定范围提交用户确认。不得通过其他入口绕过拒绝。
- 纯本地原生打包首次在 TypeScript 阶段失败：Node 项目引入浏览器 errorCatalog 模块后，其无扩展名 type import 不满足 NodeNext。已在本次原生验证脚本直接复用 Core 的 canonical JSON 错误目录，未修改无关浏览器模块；正常 typecheck 重新通过，本地打包重试 exit 0。隔离 App 的 executable 和资源核对结果分别保留在本机临时构建目录的 build-result.json 与 bundle-resources.json；该结果只证明打包，不证明原生交互或 Provider。

纯本地构建证据目录：`/private/var/folders/kr/glwmlf2d49961sxcvnxv3m_r0000gn/T/sdable-history-build-JgNEEU/`。该临时目录不是正式发布产物；`build-result.json` 明确记录 `local packaged build only; no app or Agent launched`。

### 实际验证入口

~~~sh
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 cargo test -p sdable-core change_history --no-default-features
node quality/typecheck.ts
node quality/run-test-plan.ts frontend-build --no-report
node quality/run-test-plan.ts core --no-report
node quality/run-test-plan.ts change-history-browser --no-report
~~~

Catalog 构建使用上述低磁盘 Cargo 配置；Core/Host 重试通过 SDABLE_NEXTEST_PATH 指向既有只读工具，浏览器通过 PLAYWRIGHT_BROWSERS_PATH 使用本机已安装的 Chromium。每个 run 的冻结材料、逐步输出与 case 结果保留在本工作树 .test-results/runs/ 对应 run ID 下。直接浏览器聚焦入口为三份受影响文件并以 --workers=2 --reporter=line 执行，实际 56/56。未因旁路失败重复根因调查或修改其他模块。
