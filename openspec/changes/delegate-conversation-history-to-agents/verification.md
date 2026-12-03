# 验证记录

2026-10-13 补充：历史读取入口已解除对执行工作区存续的依赖，Spec 明确读取独立于 Change 当前阶段和工作区存续，定向回归与真实 Codex 恢复结果见 [修复记录](done-workspace-history-fix.md)。安装 App 的原生页面路径尚未验收；既有 Catalog 快照失败单独保留。

2026-09-30 补充：ACP 恢复期间的 MCP 工具目录修复已完成真实 bridge/stdio 回归及隔离原生 Codex 重启续接。原会话成功加载历史并创建第二个 Draft；根因、独立测试和产物指纹见 [MCP 恢复修复记录](mcp-recovery-fix.md)。以下按日期保留原验证事实。

状态：工程实现验证；本 Change 仍为 Proposed，未推广 Current、未发布、未作 Human Accept。
日期：2026-09-26。实现基线为 `23c61e32cd7587ce7365f23bc46b962d7b6576f7`，独立分支 `codex/agent-history`。

## 已实现边界

普通用户/助手正文、思考、工具、计划及压缩活动只保存在 Host 会话缓存中，历史由协商后的 ACP `session/load` 重放。仅 resume 明确没有旧消息；不支持、失败、工作区缺失或身份不匹配不会自动新建 Provider Session。尚无原生纠正实现的 Provider 不声明编辑中断消息能力，旧 fork/correction 请求在连接前拒绝。历史读取不接纳 Turn，不执行重放的业务工具或许可请求。

Core 保留 Provider 路由、轻量锚点、Turn 身份和指纹、未决输入/队列、幂等回执、Definition Review 与确认、Human/交互决定和委派治理。已结清的普通输入/委派消息/结果正文被清理，Unknown 保留原消费绑定，禁止自动重复派发。原始子任务定义和 Intent 生效策略快照是明确保留的执行治理材料；本 Change 不声称移除一切文本。

## 自动化结果

| 检查 | 已观察结果 | 证据边界 |
| --- | --- | --- |
| Core 全量（本工作区编译的 lib test binary） | 585 通过，0 失败，2 忽略；29.75 秒 | Core 领域、存储、转换、结清与拒绝路径 |
| Core 后续聚焦检查 | converter 6/6；Session schema 9/9；correction 3/3；storage compatibility 41/41 | 转换回执证明、纠正原子性和 checksum 依赖；全量已包含逻辑改动，最后 SQL 空白修正后再跑 41/41 |
| Host 最终全量 `cargo test -p sdable-desktop --lib --quiet` | 509 通过，0 失败，35 忽略；另有锁释放 6/6、Provider 路由 9/9 聚焦检查 | ACP peer、缓存、治理恢复、纠正拒绝和命令边界；ignored 不算通过 |
| 相关浏览器 fixture | 45/45 通过 | 6 个会话/治理 suite 33 项，加 chat-turn-presentation 12 项；浏览器组件，不是原生 Tauri UI |
| 会话契约 | 广范围会话/Turn/Definition 契约最终 96/96（含中性重放断言）；前序补充契约组 35/35，能力准入契约 7/7 | 组件/源码/纯逻辑契约，不推断 Provider 兼容认证 |
| TypeScript | `tsc -p tsconfig.app.json --noEmit --incremental false --pretty false` 通过 | 应用 TS 编译检查 |
| OpenSpec | 本 delta strict 通过；136/136 Proposed Scenario 精确地址覆盖，引用的 Test Definition 全部存在，既有 Scenario 名称完整保留 | 不替代 Current 成立与 Human 确认 |
| Current 测试目录 | 1474 Scenario / 46 Test Definition 校验通过 | Current 未改；Proposed 在本 Change 独立映射 |
| 存储契约 | compatibility/distribution 9/9；writer/commit boundaries 7/7 | 仅隔离 fixture |
| 静态边界 | 79 存储 writer boundary 通过；source size、样式与文案门禁通过；旧正文读写/恢复入口零残留；diff whitespace 通过 | 未关闭或放宽门禁 |
| 编译产物清单 | `upgrade-storage manifest` 导出的 8 个 Core format 与发布 lock 校验通过 | 最终 Core getter 与 SQL 空白修正后重新构建和验证；不是已签名应用包/发布验收 |

浏览器命令范围：`tests/preview/agent-history.spec.ts`、`definition-confirmation.spec.ts`、`session-execution-feedback.spec.ts`、`session-feedback.spec.ts`、`subagent-detail.spec.ts`、`internal-activity-history.spec.ts`，以及单独的 `chat-turn-presentation.spec.ts`。fixture 覆盖切换 Session、显式失败重试、resume-only、分页旧游标、新快照替换旧 replay、并发 live 更新，以及未终结活动的中性呈现。

## 真实 Agent 证据

在临时 Workspace 启动已安装 Codex ACP connector，发送精确 token，关闭 Host，再 `session/load` 同一个 Provider Session，最后继续同一会话并回忆 token。未提供业务动态工具，permission callback 拒绝，未对正式 SDable 数据执行转换。

复跑测试名：`agent_runtime::acp_history::tests::real_codex_restart_loads_history_and_continues_bound_session`，使用 `--ignored --exact … --nocapture`；环境指定 `SDABLE_CODEX_ACP_CONNECTOR` 和 `SDABLE_CODEX_EXECUTABLE`。实际复跑：1 通过，14.87 秒。

观察到 Provider Session `01a0dd5c-fc26-78f3-b49f-32338f0102ac`；load 重放 2 条消息，后续 prompt 保留同一 ID 并返回先前 token。另有 Controller/peer 测试证明 Provider ID 在 prompt 前持久化，保存失败时不发 prompt。这是一个真实 Codex 路径，不推断所有 Agent、模型或原生 UI 通过。

纠正能力的 fake Codex peer 另证明：冷、热连接收到旧 fork 请求均不产生额外 ACP 请求；普通续聊保留原 Provider Session，成功或中断输出不再合成可纠正的 Provider Turn ID。

## 数据转换证据

Project layout 1 的源字节与 95 个 schema object 来自集成提交的冻结 fixture；旧执行器 checksum 保持 `15cd8cf21dca3c75b1cc0925acd767496efaeea3fd4d206121fc5f0f8a7f44e3`。新格式为 Project layout 2 / Session 17。

测试执行停写副本上的预检、备份、暂存转换和重开，检查 Provider 路由、治理归属、来源身份、未决投递及原始 command receipt JSON 字节（含非规范空白）保持。目标数据库没有 Transcript、正文 checkpoint 或 branch 表；旧正文只在备份。未知/未来格式、无法证明的治理来源、篡改记录拒绝发布。旧目标的未完成计划拒绝由新执行器接管，不改写其请求或备份。

兼容清单的 `historicalSteps` 只保留旧身份供历史回执验证；当前 `steps` 保持唯一执行链。新 Session step checksum 覆盖入口及实际准入、转换、证明、写入依赖。首次发布前必须冻结整个转换闭包及格式依赖；发布后改变转换行为须新步骤。发布 lock 未改写。

最终已验证的新 Session 17 step checksum 为 `sha256:0862a9c2effebe324e78def0e6510edfca4dbd3e8847ed9986b2cb7f576e01e5`，Project layout 2 为 `87a0bae86b66e217bdbba607ae58bc23daae3e4c55982fe0a2c7a69eedb9d2ef`。

本轮只构建/读取升级 CLI 清单并运行临时 fixture；没有对正式用户库运行升级、删除或清理。

最终 Node 契约首轮曾因只读 sandbox 无法写 esbuild 临时 fixture 而失败；按授权权限重跑同一 96 项，全部通过。该限制不是产品断言失败。

## 最终复跑中的时序不稳定

纠正能力修复后的首轮全 Host 为 508 通过、1 失败、35 忽略，失败项是 `mcp_bridge_tests::dropping_session_bridge_closes_its_listener` 的 drop 后即时 TCP 断连断言。该项单独复跑通过，最后完整复跑为 509 通过、0 失败、35 忽略。根本原因尚未确认；本轮没有修改该测试、放宽断言或把它宣称为已修复。

## 扩大验证中发现的既存失败

没有声称完整仓库测试全绿，亦未改门禁或跳过失败断言。

- 初始扩大的 98 项 Node 契约结果为 96 通过、2 失败：本次 Turn admission 提取引起的源码路径断言已修；另一项 `native-command-signatures` 因全局 parity 检查发现 `get_startup_preparation`、`get_project_preparation`、`install_app_update` 重复 frontend invoke 而失败。相关 3 个产品文件和检查脚本均与集成基线逐字相同；本次未引入这些调用。修复本次断言后，相关会话范围先 95/95、新增中性重放断言后最终 96/96 通过，原 parity 门禁保持原样且问题仍在。
- 尝试运行全部 441 个 Playwright 用例时，得到 1 通过、7 失败、1 手工中止、432 未运行。trace 的实际 React 异常为 `props.intentReady is not a function`。`agent-absent-entry` fixture 仍传 `routeReady` 并缺 `projectId`，而基线 `ProjectSessionRail` 已要求 `intentReady`；fixture 和组件均与集成基线逐字相同。停止全套后只运行本次相关组件 suite，结果如上；未扩大修复无关 fixture。

## 尚未成立的发布与产品验收

本 Change 接续的 `consolidate-storage-and-unify-upgrades` 仍为 Proposed。旧发布物共存拒写、原生老项目 UI 恢复、系统中断/断电、签名安装更新等发布级验收尚未完成；本次单元测试、浏览器 fixture 和真实 Codex smoke 不代替这些边界。

本轮工程交付不执行正式用户数据转换，不隐式推进 SDable 生命周期、Human Accept、合并 init 或发布。Current 推广必须与存储前置 Change 一起完成上述治理收口，不能把当前代码分支当作第二行为权威。

## 2026-09-27 历史治理载荷转换修复

本次输入为 `Session 16 governance conversion: interaction ... has no origin Turn`。这里 16 是转换所处的 Session schema，不是会话编号。实际来源为已登记的 split / Session 10，经旧步骤进入 Session 16 后暴露 payload 语义遗漏。本次正式库只读；没有停止、替换或启动已安装应用，没有发布正式数据。

### 根因与修复边界

原实现将当前展示字段和当前 Review DTO 当成所有历史记录的必备结构：强制要求可选 assistantEventId、强制要求回答位于 Parts、只解码 description Review。真实旧 Host 依次写过直接正文、标题加 Part、可选展示锚点、可选问答配对；历史 Review 的 contract/description 两种结构还共用 version 1。具体生产者与修订见 design.md 的来源表。

首次回归测试复现无展示锚点的 `has no origin Turn`，并证明旧实现会采信与请求身份冲突的展示锚点；实际副本随后复现无 Parts 的 `has no answer` 和旧 contract Review 的确认归属失败。按这三种历史语义补齐封闭解码，不修改旧记录，不跳过确认校验，不把当前模型字段添加成运行时别名。

实现仍由 Session 离线转换器拥有：请求身份核验 Turn/Session，已有依据必须一致；两种回答形态保存为只读 LegacyRendered；两种严格 Review 来源结构映射到同一目标模型。围栏与文档解析复用当前实现；重复/未知字段、冲突字段、未来版本、丢失来源和跨 Session 均拒绝。正常运行时继续拒绝 contract。没有新增 Provider 执行、重放许可或 Human 确认。

### 实际 Session 副本核验

以只读连接制作一致 SQLite 快照，使用本次编译的 Core `migrate_sqlite` 完成 10→17 转换，`validate_sqlite` 通过，`SessionStore::read_offline_snapshot` 两次重开通过。逐项核对结果如下：

| 核对项 | 结果 |
| --- | --- |
| Session 身份、Project 归属、Provider 路由 | 41 条与来源一致 |
| Turn 身份、事件、指纹、阶段/结果、确认引用及材料依据 | 88 条与来源一致 |
| 轻量事件锚点 | 183 条，与旧事件数量一致 |
| 原始 command receipt 身份、摘要和 JSON bytes | 307 条逐条相同 |
| 交互 | 12 条原文、身份、来源 Turn 和顺序一致；其中 2 条为直接正文，全部保持无展示锚点 |
| Review | 13 份文档逐字段一致；其中 10 份仅映射顶层 contract→description |
| 已有 Human 确认 | 3 条原引用和 material basis 保持；未完成、未确认的另一份片段只保留锚点 |
| 完整性 | integrity_check=ok；foreign_key_check 无违规；目标无 Transcript 表 |
| 正式来源 | 读取前后数据库/已有 WAL 文件 SHA-256 一致 |

这证明实际 Session 数据可转换，不等同于完整正式 Project 发布、原生 UI/Agent 回读或签名安装验收。

### 工程验证

- Core 全量：601 通过、0 失败、2 忽略；最终相关 legacy 子集 37/37。
- Host Definition 调用方：21 通过、0 失败、1 忽略。
- 本 Change OpenSpec strict 通过；140/140 Proposed Scenario 与已有 Test Definition 精确映射。Current 保持 1474 Scenario / 46 Test Definition，未推广。
- compatibility/distribution/writer 契约 12/12；79 writer boundary 通过；最终编译的 8 个 Core format 对照发布 lock 验证通过，发布 lock 未修改。
- 修改文件 rustfmt、source-size、diff whitespace 检查通过。新增跨布局测试组合旧交互与旧 Review，覆盖 split/unified、备份后续做、两次重开；无法证明归属时覆盖不发布、源/备份保持及同请求重试。
- 扩展执行 `tests/contracts/description-storage.test.py` 的 2 项均失败，未计为通过。测试从当前 Authority schema 构造旧来源，只替换 `user_version = 4`，当前 schema 已为 6，因此不再生成 schema 3。测试、转换脚本和 schema 三个文件与未修改 HEAD 字节一致，在临时提取的 HEAD 副本中复现相同两个 `Expected Authority schema 3`；本次未改这条独立的 Authority 转换路径，未声称全仓库门禁全绿。

### 仍待处理的恢复与发布边界

实际项目旧请求仍处于 `backedUp`；修复后的 Session step checksum 为 `sha256:f55a284bcb748a6ac0ce7ec4aa33d91668e74f918b1af4ee38efc1050df8617e`，其依赖也改变 Project layout 执行器 checksum。实际旧请求中这两个步骤均与新执行器不符，现有校验会拒绝直接续做。原维护回执、备份、暂存目录和正式数据均未改写。

因此本次完成的是已证实历史来源的转换语义修复；旧失败计划的受控恢复、首次发布前冻结完整转换闭包、正式项目及安装应用验收仍未完成。不能固定旧 checksum、删除请求或伪造 Completed 来绕过这些边界。本工程提交不代表 Human Accept、正式数据恢复或 Current 成立。

## 2026-09-29 历史恢复加载提示

- 共享 `AgentHistoryStatus` 的加载态改为无边框、无卡片底色的“正在从Agent恢复上下文”，末尾复用既有聊天三点脉冲动画；英文同步为 `Restoring context from Agent`。真实历史状态、失败原因、重试、分页及治理记录的所有权与语义不变。
- 真实组件及 Sass 在 Chromium 中渲染：边框 `0px`、透明背景、无阴影；三个点按 `0 / 140 / 280 ms` 错峰，观察到首点透明度从 `0.25` 到 `1`、纵向位移从 `0` 到 `-2px`。系统及应用减少动态效果均使动画变为 `none`；英文、失败重试和加载完成后的提示移除检查通过。截图及检查结果保存在忽略目录 `.test-results/agent-history-loading-visual/`。
- `node node_modules/@playwright/test/cli.js test quality/cases/preview/agent-history.spec.ts --workers=1 --reporter=line --output=.test-results/agent-history-loading-regression`：5/5 通过，覆盖过期 Session 读取、错误诊断、显式重试、分页、新旧快照、并发消息及不可用历史。
- `node node_modules/typescript/bin/tsc -p tsconfig.app.json --noEmit --incremental false --pretty false`、`node quality/checks/check-style-contract.mjs`、`node quality/checks/check-source-size.mjs`、`node quality/checks/check-product-copy.mjs` 均通过。
- OpenSpec strict 校验通过。按 `(capability, requirement, scenario)` 核对全部 Proposed 精确地址及现有 Test Definition：142/142 通过，其中 2 条为本次展示 Scenario。
- coverage 初次检查暴露既有 73 行仍使用能力拆分前的 `agent-conversation` 地址；已从施工前 Git HEAD 确认该不一致原已存在。本次按唯一的 Requirement/Scenario 对应关系机械修正 Capability 列，保留 Scenario 名称、测试映射及证据组，不改产品语义。
- 验证范围为浏览器真实组件、模拟 IPC 的既有回归与静态契约；未执行安装版原生 App 或真实 Agent 恢复验收，不推断 Current 推广、Ready 或 Human Accept。


## 2026-09-30 过程活动与当前阻塞分离

本批实现基于 `5d86ec1dd8be78b4502ba64f59071ef8a15cdea3` 的独立分支 `codex/chat-blocking-feedback`。Part incomplete 同时可能来自真实工具失败及缺少终态的历史回放，原错误是展示层把该局部事实升级为活动/消息的当前异常。现已统一移除普通活动标签、默认异常展开及 SDK 消息失败推导；保留原始状态、输入输出、诊断和复制。空的非当前思考不生成历史占位，有材料时仍能展开。Plan 的 complete/incomplete 调用共同进入中性工具活动折叠，原始失败不因后续成功改写。

当前工作反馈仍由已有 Core/Host 事实负责：Turn 失败或结果未知、明确中断、待决交互、带未决消息的暂停队列及关联执行 blocker。明确中断显示静态提示，并由新 Turn/新提交清除；unknown 的原始错误不被归为明确中断。过程折叠仍保护失败、未知或中断 Turn、未完成正文及独立治理内容。本批没有新增状态机、持久字段、自动重试或历史数据修复。

### 实际执行结果与限制

- 现有 `chat-governance` 登记命令完整执行：51/51 通过，包含直接调用生产 `toThreadMessage` 的契约，证明旧 incomplete 不提升为消息失败、原状态保留、同组当前 running 不被提前结算。
- 现有 `chat-activity` 登记命令完整执行：45 通过、1 失败。唯一失败是未改动的 `enum-mapping.test.ts` 独立 Rust fixture 未向 rustc 链接 `sdable_core`，错误为 E0433；同一用例在未改动的原工作区基线复现。没有跳过断言、放宽门禁或将此套件记为全绿。
- 最终聊天展示浏览器回归：`internal-activity-history.spec.ts` 与 `chat-turn-presentation.spec.ts` 共 27/27 通过，包括启用真实 Codex 材料的 opt-in 用例。覆盖历史重载、当前运行、静态类别、过程折叠、Plan、终态计时/复制及失败/未知/明确中断的独立反馈；复制诊断经生产 ErrorCopyButton/errorPresentation 后仍保留原始 incomplete、result 和 toolData。两套浏览器范围合计 61/61，通过的是 Chromium 组件验证，不是安装版 Tauri UI。
- 既有真正阻塞表面浏览器回归：`user-input.spec.ts`、`session-message-queue.spec.ts`、`execution-content.spec.ts` 共 34/34 通过。覆盖失败后重试、Session 隔离、暂停队列显式恢复、unknown 投递不自动重试、无未决输入时不生成暂停行及执行 blocker 可读性。
- 真实 Codex 测试 `real_codex_failed_native_tool_then_success_replays_history`：1/1 通过，36.99 秒。使用已安装 Codex CLI 0.158.0-alpha.2.1 与 ACP connector 1.12.0，在独立临时 Workspace 先读取缺失路径，再读取正确文件，最后重启 Host 并 session/load 同一个 Provider Session；断言真实失败/incomplete 先于成功/complete，重放保留顺序、身份与诊断。该检查关闭 MCP launcher，未对用户 Project 执行工具或迁移。
- TypeScript 应用检查、修改的 Rust 测试文件 rustfmt、source-size、style contract 与 diff whitespace 均通过；生产聊天/locales 中旧 incomplete 标签、preserveError、旧 failure selector 及由 Part 设置 isError 的入口零残留。
- 本 Change 的 OpenSpec strict 通过；160/160 Proposed Scenario 有精确 coverage 地址，引用的 Test Definition 全部存在。Current 1493 个 Scenario / 50 个 Test Definition 结构校验通过；既存 3 个 workspace-runtime 场景仍有非本批的测试实现维护项。Current 与 Catalog 未被改写或推广。

测试目录执行器的 `chat-activity --no-report` 尝试在准备冻结依赖时失败，尚未执行用例：`Frozen artifact link escapes selected material: .pnpm/@allurereport+charts-api@3.16.0/node_modules/@allurereport/core-api`。执行记录位于忽略目录 `.test-results/runs/2026-09-30T07-05-59-921Z-193f6ac2/`。随后按目录原样登记的 Node 命令直接执行，结果如上；没有修改或绕过执行器的产物约束，也没有把该 Run 标为通过。

Rust 编译使用独立 `CARGO_TARGET_DIR=.test-results/chat-blocking-feedback/cargo-target`。真实 Provider 的测试专用材料写入 `src-tauri/.test-results/chat-blocking-feedback/real-codex-history.json`，包含 live 与 replay Parts，临时 Workspace 路径已脱敏；不提交实际 Provider Session 身份或用户对话。可通过 `SDABLE_ACP_HISTORY_SMOKE_EVIDENCE` 选择导出路径，以 `SDABLE_ACTIVITY_HISTORY_EVIDENCE` 交给 opt-in 浏览器用例。普通 fixture 回归、真实 Provider 路径和实际材料的组件投影分别记录；它们不等同于已安装 Tauri UI、所有 Provider 兼容性或 Human Accept。

本批保持 Proposed，未推广 Current、未安装发布、未执行 Human Definition 确认或 Accept；提交只收束本批工程改动。

## 2026-09-30 展示规则的局部 Current 推广

在上述实现合入 init 后，Human 反馈未再看到令人疑惑的未完成标签，并要求推进 Spec。本次只将第 8 节对应展示规则推广 Current，使用确认不扩大为未执行的原生、发布或业务 Accept。完整范围、保留事项和本轮验证见推广核对。上文“本批保持 Proposed”记录的是实施交付时状态；此处更新仅覆盖已经明确拆出的展示差量。
