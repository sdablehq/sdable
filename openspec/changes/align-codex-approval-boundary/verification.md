# 实施与验证记录

状态：原目标实现及定向/原生验证已完成。用户于 2026-10-04 明确允许暂时搁置既有 JSON 诊断用例，并授权在原目标完成后提交合并；完整 Core/Host Catalog 的失败记录保留。实现分支 codex/approval-boundary 基于方案提交 59be6c4aa；其原生证据对应集成前材料。后续工程合并见文末记录，不代表 Current 推广、日常 App 更新、Definition 确认或 Human Accept。

## 实现边界

- Codex requestApproval、approveForMe、fullAccess 分别映射 read-only、agent、agent-full-access；read-only 是 codex-acp 1.12.0 的历史 ID，其普通 sandbox 为 workspace-write，不能宣称材料只读。
- 旧标题/bool/首个同-kind option 的实时路径已移除；同一 Permission 分支保存实际 toolCall/options/扩展，响应使用严格 selected(optionId) 或 cancelled。
- ACP reader 只分发；Host 现有交互 owner 管理多请求、原 Session/Turn、一次交付、先持久化、失败及取消。全权模式不吞掉残余原生 Human 请求；Reviewer 和精确已准入 MCP 例外保持原责任边界。
- 全局和父行提示来自同一个活请求摘要及投影失效；没有第二批准账本。摘要读取失败清退旧可操作提示并展示原错误，允许重试。
- Sessions 17→18、Project 5→6 原子转换旧权限记录；保留 JSON、身份、序列、锚点和原历史文本。历史投影额外标明原生选项及 grant scope 未知。
- codex-acp 当前入口未暴露原生 denied-action 精确重试或单请求 resolved 通知。保留不可用提示和现有 Turn/连接收束，未制造按钮、developer 批准标记或第二连接。

## 已执行定向检查

| 检查 | 实际结果 | 证据范围 |
| --- | --- | --- |
| Storage owner：cargo test -p sdable-core --lib storage_compatibility --no-default-features | 84/84 通过 | 冻结旧格式、转换、失败回滚、重试、二次打开；不是用户生产数据迁移 |
| Permission 协议与 Host：cargo test -p sdable-desktop --lib permission --no-default-features | 28/28 通过（当时快照） | 实际 JSON-RPC fixture、回包失败、错误身份、响应验证和 owner 生命周期 |
| 受管子会话 controller | 9/9 通过 | 子来源路由、父/子停止、只读子入口及持久取消失败 |
| historical_permission_preserves_source_but_never_claims_native_scope | 1/1 通过 | 旧文本保留、范围未知、显示身份/锚点保持；实际编译后执行 |
| TypeScript | 4 个项目、697 个维护源通过 | 包含新增原生验证脚本；不等于原生执行 |
| 生产子审批组件 | 2/2 通过 | exact optionId、多子请求、保存失败、permissions.read/write 显示 |
| 应用注意力与导航 | 1/1 通过 | Settings 页面后台提示、父入口、子只读、读取失败/重试、拒绝、reload 无幽灵 |
| 自动审核展示 | 1/1 通过 | denied/timedOut/aborted 与 rationale；fixture，不是真实自动审核结果 |
| 既有 Permission 面板适配 | 1/1 通过 | 旧 Elicitation 路径不再处理 Permission |
| 源文件职责门禁与格式 | 通过 | 默认 1000 行、3 项既有声明目录例外未变；最终 64 个任务 Rust 文件 rustfmt 检查通过 |
| 两个相关 active Change 严格校验 | 通过 | align-codex-approval-boundary 与 delegate-conversation-history-to-agents |
| Scenario/coverage/链接检查 | 6 个 Spec、6 个 MODIFIED、43 个 Proposed Scenario、0 问题 | surviving Scenario 保留，共享 ACP Requirement 完全文本一致 |
| Catalog 合约 | 7/7 通过 | Current 基线未被新增 Proposed 测试伪装为已推广 |

完整 Core/Host 与 frontend-build 使用现有 Catalog startRun 入口；未新增调度框架、跳过用例或放宽门禁。

- 首次完整运行 .test-results/runs/2026-10-03T12-30-53-315Z-bb8894b7：Core 694 项通过、2 项按既有配置忽略；Host 765 项执行，760 通过、5 失败、另有 51 项 ignored。Host 失败后，Core Definition 后续步骤没有执行，不能计为整套通过。
- 4 项 Host 失败属于本轮测试接线遗漏：Project 目标由 5 提升至 6 后的链表、终态及缺链构造，以及只广告 agent 的 Codex 模拟 Provider。已统一适配，保留原有失败、恢复、版本和文件不变检查。模式协商 1/1 已复验通过；最后重新编译当前测试源码后，Project 升级三项 3/3 通过（cargo test --manifest-path src-tauri/Cargo.toml -p sdable-desktop --lib storage_upgrade::tests::project_ -- --nocapture）：覆盖逐边界升级、丢回执恢复和缺链在写入前拒绝，保留原版本/字节不变断言。该编译产物为 sdable_desktop_lib-1e38e58a40f38019；没有用旧二进制宣称新断言通过。
- 另一项 Application Preferences JSON 诊断测试见下节；用户于 2026-10-04 允许本轮暂时搁置，不修改或跳过该用例。
- 首次前端构建完成，但 source 分块 501.71 kB 超过既有 500 kB 门禁。精确基线 59be6c4aa 在相同依赖下为 498.89 kB。ProjectSessionRail 现已按既有 Session 职责登记到 session 分块，未调整上限或新增调度框架。
- 最终前端 Catalog .test-results/runs/2026-10-03T13-16-25-523Z-8dba0c9e：frontend-build 通过，包含类型检查、生产构建、产物边界及分块检查；38 个分块，最大 491.29 kB。该材料包含最终中英文审批提示及分块登记。

## 真实 Codex 证据

命令：cargo test -p sdable-desktop --lib real_codex_permission_new_and_restore_preserve_native_options -- --ignored --nocapture，1/1 通过，34.95 秒。

- 实际 CLI 0.155.0，codex-acp 1.12.0，gpt-6-luna / low；临时工作区与独立临时目标。
- 原生请求保留 command、cwd、_meta.permission 的理由、三个真实选项。Selected allow_once 后只写入指定 nonce。
- 关闭 Host 并恢复同一 Provider Session 后，Selected 原生 cancel / reject_once，Turn interrupted，拒绝目标不存在。选项 ID 与协议 cancelled 是不同的决定，不能按名字归并。
- 首轮另观察到协议 Cancelled，原生同样中断且未写文件；当时测试错误地要求正常完成，已保留原记录并改为断言实际协议语义。
- 回答来源明确为 syntheticTestResponder；这些结果不是 Human 批准或原生 App 验收。

原始记录：.test-results/permission-live/metadata.json 与 metadata-protocol-cancelled.json。其记录包含可执行文件及 connector SHA-256、原生请求/决定和文件结果，不包含认证凭据。真实模式有限试验 real_codex_approve_for_me_and_full_access_modes已执行，每档仅一个 Turn，未重试。记录在 .test-results/permission-live/modes-metadata.json：

- prompt 派发前，Host 通过原生 session/set_config_option 的 currentValue 确认 agent 与 agent-full-access。
- approveForMe 实际出现 ApprovalReview inProgress→approved、decisionSource=agent、原生 rationale/risk/authorization，且没有残余 Human 请求。模型把临时路径中一个字符抄错，shell exit 1、目标文件未生成；因此仅证明原生自动审核及错误呈现，不能计为自动模式写入成功。
- fullAccess 没有 ApprovalReview 或残余 Human 请求，实际命令 exit 0，指定目标内容等于 nonce。
- 未诱发真实自动审核 denied/timedOut/aborted；这些分支仍只有协议/组件 fixture 证据。

## 原生 App 状态

新增质量入口 quality/checks/verify-permissions-native.ts 和现有 Rust native runtime 中的 ignored permissions_native。使用已有 Host-owned Cua、资源登记、隔离打包、WebDriver 和生产 IPC；临时 App identifier 与临时 Git Project，不修改日常 App 数据。

最初的编译后预检被既有测试框架阻塞：Rust process_started 保存单日日期的双空格，Node processIdentity 按空白分段后重组，严格 receipt equality 因文本差异失败。用户随后明确授权将测试 Rust 的 .trim().to_string() 改为 .split_whitespace().collect::<Vec<_>>().join(" ")；PID、日期内容、进程身份校验和资源所有权保持。修复后的真实预检已通过，最初失败证据保留在 .test-results/permission-native/preflight.json。

第一轮继续运行在隔离 Tauri App 编译阶段因 ENOSPC 失败，未启动 App/Connector，未出现权限请求。原始日志保存在 .test-results/permission-native/run-1.log，临时目录 sdable-permissions-native-dUyPfb 的 failure.json 记录了失败阶段和具体编译写入错误。确认进程结束后，仅清理本任务无进程使用的派生编译缓存和失败副本依赖；源码、锁文件、.runtime、日志和收据保留，清理清单在 .test-results/permission-native/cache-cleanup-1.json 与 cache-cleanup-2.json。

第二轮使用已编译且含时间规范化的 Host-owned native test launcher，显式设置 CARGO_PROFILE_DEV_DEBUG=0、CARGO_PROFILE_TEST_DEBUG=0、CARGO_INCREMENTAL=0、CARGO_BUILD_JOBS=2，减少调试符号及缓存占用，未关闭 debug assertions。实际命令和启动器材料差异见 .test-results/permission-native/run-2-command.json。此轮实际完成父级允许、受管子级拒绝与协议取消，但最终 Git 比较失败：新脚本在 Host register_project 之前采集空基线，把 Host 自身初始化的 .sdable/ 误算为 Agent 改动。已把基线采集移至 Host/Connector 准备之后、首个 Agent Turn 之前，最终同值断言保留。该轮 Stop 未产生原生请求、重启阶段未执行，不能计为通过。启动器早于最后一项缺链测试文案断言的编辑；实际打包 App 使用本轮当前生产源码，该差异只涉及测试断言。

第三轮 permissions_native：1/1 通过，464.28 秒，退出码 0。沿用相同低调试符号配置和 Host-owned launcher，实际 App 及安装 connector 重新从生产路径准备。稳定原始证据保存在 .test-results/permission-native/run-3.log、run-3-result.json、run-3-requests.json 与 run-3-material.json；完整结果 SHA-256 为 291c760b53f969787a8aec1b150157533b9819d20dc102123287d6120f242197。

- 实际运行 App 可执行文件 SHA-256：973f61e1a5280242e3788b87e8be813e1ad514bf4d8a38d07fdc5d87351a563f；独立 App identifier 及原始资源收据见 material。App 报告所安装 Codex Connector ready / 1.12.0，实际发现 gpt-6-luna / low，runtime fingerprint 为 codex-app-server-acp。
- 后台注意力入口导航至所属父会话，生产 WebView 的 PermissionPanel 点击原生 allow_once；目标文件实际存在且精确等于 43 字节 nonce。
- 真实受管子 Session 发出自身 Session/Turn 请求，父入口 Selected 原生 optionId=cancel / kind=reject_once；子目标不存在。
- 后续父 Turn 分别执行协议 cancelled 与等待审批时 cancel_agent_turn；两项目标均不存在，原请求从活列表清退。第三轮实际观察到 Stop 请求，补足第二轮未触发的分支。
- Git 状态与 Host 初始化后的基线一致；Host 完整重启后 get_agent_permission_attention 返回空列表。没有恢复旧批准或重发旧操作。
- 两次原生 CUA 截图均因 bundle_identity unavailable 失败；生产 WebView 导航和点击经 native WebDriver 实际执行，但本轮不宣称取得原生截图。测试决定由自动化作出，不是 Human 批准或 Human Accept。
- 该路径没有主动制造 Provider 异常断连，也未覆盖所有模式的新建/恢复/父子组合或原生多子请求并发；这些边界分别保留协议/Host fixture 与专门 live 记录，不能从本次通过推断。


## 初始失败与未修改问题

- 初始 Rust 编译发现共享接口尚未接线和旧 bool 回调，已在同一授权替换批次完成适配。严格 cancelled schema 单测发现 serde 单元变体未拒绝额外字段，已改为精确反序列化；28 项定向测试随后通过。
- 新增历史投影测试初稿误用了 text/ID 字段类型；编译发现后修正，实际测试 1/1 通过。两次包含过期初稿的 Catalog Run 主动取消，没有算作通过。
- Catalog 首次因未配置现有 pinned cargo-nextest 而未进入测试；复用主工作区已安装工具后重新运行。并发发起的独立 frontend Run 在准入时遇到 Service operation 超时，也没有测试通过结果；最终改用同一既有 Catalog Run 选择两项 Definition。
- 只读 sandbox 的一次 typecheck 无法创建临时目录，未进入类型验证；正常获准运行后 697 个源通过。
- user-input.spec.ts 两个未修改用例在主工作区也失败：multiple questions and custom answers require completion and survive save failure；structured form preserves typed false and numeric answers and retries failed saves。两者在 scoped alert 查找处失败，fixture 未挂现有全局错误呈现 owner。本轮仅保留记录，不修改无关表单生产逻辑、不删断言或跳过失败来制造通过。
- 完整 Host 的 malformed_application_json_keeps_parse_cause_through_maintenance_refusal 在 src-tauri/src/storage_maintenance/tests.rs:59 失败于 sources.len() >= 2。相关 Application Preferences 生产路径未被本轮修改；主工作区现有测试二进制执行同一项也失败（该基线复现使用已有二进制，未重新编译绑定材料）。相同用例已在 [存储收口记录](../consolidate-storage-and-unify-upgrades/closeout-verification.md) 记录，本轮未重复展开根因调查。用户于 2026-10-04 明确允许暂时搁置并合并原目标，原断言及失败记录保持。
- 本轮构建的既有编译 warning 和非严格第三方 notice 缺失提示不作为权限通过证据，也未扩展修复。

## 验收边界

模式映射、协议/Host fixture、浏览器组件、真实 Codex、安装原生 App 和 Human Accept 分别记录。Native retry 不支持、其他 Provider 的原生回归、Reviewer 原生只读材料隔离以及未观察到的真实自动审核拒绝/超时均不宣称已验证。这些验证不代表 Current 推广或发布；工程合并结果见下文。

## 收口决定

原目标的模式映射、原生请求/决定、Host 生命周期、父子审批呈现和历史转换已实现；相应协议/Host/存储检查、前端 Catalog 及隔离原生主子路径已有执行证据。完整真实模式组合、原生 Provider 异常断连等未覆盖范围仍按上文保留，不算作已经验证的能力。

用户于 2026-10-04 明确要求：原目标完成后合并，既有 JSON 诊断用例暂时忽略。依据该指示，本轮不修复、跳过或弱化该用例，也不将完整 Catalog 改记为通过；已完成限定于本任务的实现 commit 和隔离合并核验。主分支期间增加的子任务摘要及 Preview 改动已原样保留，集成后的检查见下文。工程合并不推广 Current，不构成 Definition 确认、Human Accept 或发布。

## 2026-10-04 隔离集成核验

实现提交为 3c3e09a9c6b8fcd7d2d382c00a09e50a7aac76f7。复用原工作树，在 codex/integrate-approval-boundary 从 init 的 5e8c935afb33cdfef71a1b0d8836d03372a940bc 合成；Git 自动合并无冲突。两个共有文件分别保留子任务摘要与审批导航，以及同属 Session 的分块登记。其余主分支和本任务文件已按两个父提交逐项核对，审查记录在 .test-results/permission-integration/merge-preservation.json。既有 JSON 诊断测试与两侧父提交内容相同。

集成唯一额外源码适配在 quality/cases/preview/subagent-delegation.spec.ts：提供新只读 get_agent_permission_attention 的空列表响应，并在原有只读查询断言中登记。第一次 8 项浏览器运行保留为 7 通过、1 fixture 失败；没有删除摘要、顺序、导航、失败更新或无写入断言。适配后原组 8/8、后台 attention 1/1 通过；TypeScript 为 4 项目、703 源通过。

- 合成源码重新编译的权限测试：29 通过，3 项按原有配置 ignored。协议 13/13、controller 5/5、delegation 9/9、子创建 receipt 2/2、Project 升级 3/3、修正操作模式 1/1 均通过；这些分组有重叠，不相加声称唯一用例总数。实际命令、测试二进制 SHA-256 和分组结果见 .test-results/permission-integration/rust-targeted-results.json；权限编译/执行日志为 rust-permission.log。
- 现有 Catalog 命令 node quality/run-test-plan.ts frontend-build --no-report 通过。Run 为 .test-results/runs/2026-10-04T06-29-44-454Z-2d838640；frontend-build 1/1、全部 3 步通过，无 limitations；38 个分块，最大 487.54 kB。
- 源文件职责门禁、相关 OpenSpec 严格校验、43 个 Proposed Scenario 的 coverage/链接检查通过；未提升或关闭门禁。
- 未重跑完整 Core/Host Catalog，也未用这些定向结果覆盖之前的完整套件失败。用户明确允许搁置的 JSON 诊断用例保留原断言与记录。
- 集成引入了 init 已有的子任务摘要和 Preview 改动；此前原生 App/真实 Provider 成功记录不宣称已验证这一最终合成 App。工程合并不等于 Ready、Human Accept 或发布。

合成结果以合并提交 33a408e96b55e38680ed33e738f923378a3d884a 收束，两个父提交分别为 5e8c935afb33cdfef71a1b0d8836d03372a940bc 和 3c3e09a9c6b8fcd7d2d382c00a09e50a7aac76f7。主工作区 init 经 HEAD、分支、工作区洁净和祖先关系守卫后，以 ff-only 更新至该提交；更新后工作区洁净，既有 JSON 诊断测试内容未变。


## 2026-10-07 OpenCode 原生 Agent 适配

基于 `4cedbd9c3` 的独立 `codex/opencode-mode-negotiation` 工作树实施。修改前已完成 Current/active delta、上游 ACP/OpenCode 和安装插件边界检查；本次修改本 Change 已拥有的权限 mapping Requirement，新增五个场景。Current 未推广，原工作区并发改动未纳入。

### 实现边界

- OpenCode 不再把 permission intent 映射为固定 `build`，新建、续接和恢复均保留 Provider 的 Agent。
- OpenCode 只声明 `requestApproval`；已提交的 `approveForMe` / `fullAccess` 在启动前拒绝。历史不改写；Composer 草稿仍使用既有能力投影，未增加模式选择器或存储字段。
- 模型与推理强度继续使用共享 ACP 显式配置校验。实际权限请求继续由共享 owner 回传原始 `optionId` / `cancelled`，未新增自动允许或插件识别分支。
- 真实测试的 `OPENCODE_PURE=1` 只用于原生控制组；普通插件组保留现有配置，生产启动没有纯模式覆盖。

### 已执行检查

1. `node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-codex-approval-boundary --strict`：通过。
2. Current Catalog coverage：`agent-connection` 与 `agent-intent-configuration` 共 160 个 Current Scenario，均有 Definition 绑定。此 Change 全部 48 个 Proposed Scenario 均有 coverage 条目；该检查证明映射完整，不替代测试执行。
3. `cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features --lib opencode -- --nocapture`：6 通过、4 显式 live ignores。两个新增 Host fixture 覆盖四种对端 Agent 配置、同会话续接/恢复、精确批准/拒绝/取消及无效配置重试。其余四个执行项验证现有 OpenCode 模型/认证投影。
4. `cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features --lib agent_runtime::permission_tests -- --nocapture`：5/5 通过，覆盖能力/启动准入、其他 Provider 映射和角色限制。
5. 从 `apps/desktop` 执行 `PLAYWRIGHT_BROWSERS_PATH=<installed-cache> node ../../quality/node_modules/@playwright/test/cli.js test --config ../../quality/playwright.config.ts composer-selectors.spec.ts --workers=1`：9/9 通过。浏览器 fixture 不是原生 App 验收。
6. 所有本次 Rust 文件的定向 `rustfmt --check` 与 `git diff --check`：通过。Host 测试目标已编译；没有重跑完整 Core/Host Catalog、前端构建或原生 App，不覆盖历史记录中的已知失败。

初始新增 Host fixture 有一项断言误写已有诊断措辞 `did not advertise`，与生产者现有 `does not advertise` 不一致；对照生产者修正后该项通过，未改变拒绝语义。初次浏览器命令没有指定已安装缓存，9 项均在启动浏览器前失败；指定缓存后全部实际执行通过。既有编译 warning 保留，未扩大修复。

### 初次真实运行与失败记录

实际 CLI 为 1.18.16，普通环境安装 oh-my-openagent 4.19.4。通过生产 `AcpHost` 和仅透传字节的测试记录器观察：

- 原生控制组返回 `build`，插件组返回 `Sisyphus - ultraworker`，插件候选没有 `build`。
- 两组均没有发送 mode 设置，已经进入 `session/prompt`。原有 `build` 缺失导致的 prompt 前失败已不再出现。
- 初次尝试未完成真实审批、文件结果和恢复；下列错误均在收到权限请求之前发生。后续免费模型对照及完整通过结果见下文。

| 配置与命令选择 | 实际结果 | 保留证据 |
| --- | --- | --- |
| 默认模型；`agent_runtime::opencode_live_tests -- --ignored --nocapture --test-threads=1` | 原生与插件均返回 `OpenCode's free tier can only be used from within OpenCode`；0/2 通过 | `.test-results/opencode-adaptation/initial-default-native.json`、`initial-default-plugins.json` |
| 实际声明的 `SDABLE_OPENCODE_MODEL=openai/gpt-5.4-mini`，同一组测试 | 原生与插件均返回 `Token refresh failed: 401`；0/2 通过 | 同目录 `openai-401-native.json`、`openai-401-plugins.json` |
| 已登记凭据的 `SDABLE_OPENCODE_MODEL=owen/ark-code`，仅 native 测试 | 服务返回模型不支持当前 Coding Plan；0/1 通过 | 同目录 `coding-plan-native.json` |

所有调用使用临时合成工作区，失败尝试没有写出目标文件。没有修改全局 OpenCode/插件配置或修复认证。当时因这些失败暂停真实验证；后续通过免费模型完成验证，无需改变现有凭据。失败记录保留，不能以之后通过覆盖先前失败。

### 免费模型对照与测试配置归因

用户要求核实 OpenCode 免费模型后，于 2026-10-07 追加有界对照。[官方 Zen 文档](https://opencode.ai/docs/zen/)明确提供免费 Big Pickle；本机官方 CLI 1.18.16 显式使用 opencode/big-pickle 成功返回合成文本，记录 cost 为 0。同一模型的原生 ACP 最小文本请求，临时 permission: ask 成功；只将权限改回本轮测试的默认 deny/少量放行配置，即复现免费服务拒绝。因此已确认本轮测试配置可触发拒绝，不能把先前失败归为没有免费模型或 ACP 一概不支持免费模型。上游具体拒绝规则未确认。

对照证据为 .test-results/opencode-adaptation/free-model-cli-control.json、free-model-direct-acp-ask.json 与 free-model-direct-acp-restricted.json。没有伪造客户端身份、改写请求头或修改用户配置。真实测试改用临时 ask 策略，保留原生工具声明；应答器仅在 kind=edit、单一目标位置及 diff 的新文本精确匹配合成标记时处理允许/拒绝，其余请求一律 cancelled。测试仍要求精确原生 optionId、文件结果和恢复，不放宽产品断言。

### 免费模型完成真实 Agent 验证

使用相同安装的 OpenCode 1.18.16 与 opencode/big-pickle，以生产 AcpHost 执行。插件缓存 package.json 复核为 oh-my-openagent 4.19.4；生产启动没有禁用插件。命令均为 cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features --lib <test-name> -- --ignored --nocapture；环境明确设置 SDABLE_OPENCODE_EXECUTABLE、SDABLE_NODE_EXECUTABLE、SDABLE_OPENCODE_MODEL=opencode/big-pickle、SDABLE_OPENCODE_PLUGIN_VERSION=4.19.4。

| 测试 | 实际结果 | 原生模式与证据 |
| --- | --- | --- |
| real_opencode_native_agent_and_permissions_survive_restore | 1/1 通过，48.05 秒 | 原生控制组，new/load 均为 build；.test-results/opencode-adaptation/native.json |
| real_opencode_plugin_agent_and_permissions_survive_restore | 1/1 通过，39.31 秒 | 普通插件组，new/load 均为 Sisyphus - ultraworker；同目录 plugins.json |

每组均实际执行三轮：新建时 selected(once) 写入唯一合成标记；关闭并重新创建 Host 后，恢复同一 Provider Session，selected(reject) 且目标不存在；继续该 Session，cancelled 且目标不存在。每轮收到一次精确匹配的原生编辑请求。两组都没有发送 session/set_mode 或 mode 配置写入。原生组仅以进程级纯模式作为对照；插件组保留全部既有插件并明确移除该纯模式覆盖。

原生组允许写入时，OpenCode 另输出一次 RequestError：SDable did not advertise this ACP client method，code -32601。实际文件及后续恢复、拒绝、取消均通过，故该输出不阻塞本目标；只记录，不扩大调查或修复。现有编译 warning 同样保持。两组成功不代表所有插件、所有模型或所有原生 ACP 方法都已验证。

这些结果由 syntheticTestResponder 作出，属于真实 Agent 的自动化验证，不是 Human 审批或原生 App 验收。不宣称 Current、Ready、Accept、合并或发布。此前暂停的真实验证已完成，Git 收束仅包含本修订的 Spec、实现和测试。


## 2026-10-08 OpenCode 集成核验

用户明确授权合入 init。目标提交为 af86ea51081fd09a6430ea7c39f441e5ff9d8fec，实现提交为 5376051620ef41fb6bcce1da8ee99b2fc58e55a7，共同基线为 4cedbd9c38456d7d5fc428dee3aba10c659b2320；两边各一个新增提交。目标的 9 个文件与本实现的 14 个文件没有重叠。复用隔离工作树，在 codex/integrate-opencode-mode 自动合成，无冲突；加入本段之前，分别对两侧新增文件核对 Git blob，全部保持原样。审查记录位于 .test-results/opencode-integration/preservation.json。

合成材料重新编译并执行：OpenCode 定向测试 6 通过、4 项既有 live ignores；权限边界测试 5/5 通过；Composer 浏览器回归 9/9 通过。实际命令、退出码和日志保存在同目录 rust-results.json、rust-opencode.log、rust-permission.log、browser-result.json 与 browser-composer.log。OpenSpec strict 通过；相关 Current 160 个 Scenario 均有 Definition 绑定，本 Change 48 个 Proposed Scenario 均有 coverage 条目；staged diff 无格式问题。

本次只增加集成记录，未修改通过验证的行为代码。两组真实 OpenCode 成功证据仍对应上节实现材料，没有在本次合成材料上重复调用 Provider；完整 Core/Host Catalog、前端构建和原生 App 同样没有重跑。此前失败与告警保持原记录。经目标分支、HEAD 和洁净状态复核后，以 ff-only 将合成提交集成至 init；实际合并提交以 Git 历史为准。工程合并不推广 Current，不代表 Ready、Human Accept 或发布。
