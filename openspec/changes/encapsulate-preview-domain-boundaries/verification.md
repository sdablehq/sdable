# Verification

Status: merged into init at 0ea2286947fa8b43bbd4177caeb89c43413bf7b5 after independent implementation and integration CR. Selected integration checks passed; previously reported verification failures and the additional baseline notification failure remain recorded.

## Baseline and authority

独立分支 codex/preview-domain-boundaries，基于 init@b2d207e14fe1360784ed496a59922e4a383b8469。Spec 先以 813ccc64a 提交，再实现。创建时主工作区干净，其他 worktree 保留。

开发经外部 Codex 和 Git 完成。测试、真实 Agent、原生 App、生产迁移、Current、Human Accept 和发布分别记录；本 Change 尚未推广 Current。

## Focused execution

- 三个相关 Change 的 OpenSpec strict 校验通过：本 Change、clarify-preview-runtime-configuration、complete-attempt-runtime-lifecycle。新增历史目标说明后本 Change 再次通过 strict。
- 初轮 Core：runtime_v12、project_layout_v9、runtime::catalog 各 2 passed，共 6 passed。后续补充的数据库冲突与旧快照覆盖测试另记实际结果。
- 初轮 Host：startup_execution 3、preview_bundle::projection_tests 7、service_configuration 2、service_material 1、assistant_settings_tool_tests 5，共 18 passed。使用 tooling/build/src/application-build-context.ts 的受支持 run/sequence 入口调用 cargo test 定向 filter。
- 初轮前端：quality/typecheck.ts 通过 13 projects / 782 maintained sources；chat-capability-views 与 service-runtime 合同测试 10/10；native command parity 187 commands / 191 typed calls；两个 browser 文件中六个选定场景 6/6。CR 修复删除了无消费者的新列表命令；合并后的最终数量见集成记录。
- source size 与 git diff --check 通过。格式化仅限本次实际修改文件。

## Retained failures and preparation

- 原始 Host cargo 命令被 build.rs 拒绝，缺少 SDABLE_APPLICATION_CONFIGURATION_FILE；改用既有受支持 build-context 入口。没有绕过构建配置检查。
- 首轮 Host 编译发现本次 Capture 测试 helper 被局部变量遮蔽，已修复。
- 本次 browser fixtures 的 esbuild resolveDir 仍指向迁移前根目录，断言前不能解析 ./src 和 React；仅调整本次触及 fixtures 的解析目录后通过所选场景。
- 材料错误同源测试实际发现 read_list 丢失缓存诊断，修复后初轮通过；独立 CR 又指出共同故障分支，见下节。
- 新 Registry 测试曾断言转换后已擦除的私有 MaterialsFailure wrapper，改为实际跨边界 ScopedError、code 与 errorId；未放宽行为断言。
- Catalog run 2026-10-09T08-48-00-521Z-784503a6 在冻结阶段失败：Required runner tool unavailable: cargo-nextest；0/8 执行。已有工具核验为锁定的 cargo-nextest 0.9.146；后续通过 SDABLE_NEXTEST_PATH 选择并冻结它。

## Independent CR

三名未参与编码的 gpt-6.1-sol Agent 分别审查 API/UI、存储/Capture、准入/Registry。首轮共 3 项 P2，无 P1：

1. API/UI：当前 Attempt 列表被用于所有历史聊天 Turn，导致前一次 Attempt 的 Capture 消失。统一复用 ProjectProjection 的独立 Capture 登记，Preview 派生当前 Attempt，聊天按真实来源筛选。
2. 存储：PreviewController.replace 的旧整库快照可能抹掉新登记或复活已删除登记。运行投影写入必须保留原子边界内最新 Capture registry，并验证 SQLite 重开。
3. Registry：材料和 Catalog 同时失败时，按显示错误字符串判断缓存会遮挡主要材料诊断。统一观察缓存依据并验证共同故障与已有 owner 失效路径。

三项均已修复并经原独立 reviewer 复审关闭，无残余 P1/P2。API/UI 复验：10 个合同用例、13 projects / 782 sources 类型检查、5 个 Capture 浏览器场景通过，包含旧 Attempt Turn 重开、按原 Attempt 读取、当前 Preview 隔离及删除当前原件后保留历史。存储旧快照登记/删除两条实际 SQLite 重开用例 2/2 通过。

Registry 第二轮发现 Preparing 恢复清除操作状态后未失效旧观察。六处安装记录提交统一经过 Registry::write_record，普通成功和丢失响应后回读确认成功均失效观察，未确认结果保留主要和 handling_failed 次生错误。投影 9/9、安装恢复 6/6、启动准入 3/3 通过；第三轮独立复审关闭。

完整 Catalog 随后发现 restore 暂存迁移链漏接 8→9；补接既有事务并添加 layout8 备份恢复到当前格式、重复恢复与二次打开用例。独立存储 reviewer 已复审新增生产路径及历史测试适配，未发现 P1/P2；聚合 16 项为 15 passed / 1 failed，失败是 v4 手动历史链 helper 尚不接受版本 9；保留该结果后，最终 v4 邻近族 5/5 passed。12 项原 Catalog 失败均已有修复后的定向通过证据。最后 helper 差异也通过独立只读复审。

## Real Agent and remaining evidence

新增 ignored live 测试 real_codex_observes_original_material_failure_and_same_registry_status 复用 SessionController、Codex ACP 和测试 MCP adapter，目标是实际调用生产准入与 Registry。

两次实际执行均 exit 101，耗时约 14 秒；实际工具调用为零。第二次仅为经确认无调用后的诊断执行，保留 assistant 声明工具不可用、observedActions=[]、toolFacts=[]、interrupted=false、持久 Turn completed。诊断保存在本工作区 .test-results/preview-domain-boundaries-live-material.diagnostics.json。材料准入 proof 未生成，不能算真实 Agent 通过。

独立静态审查未发现新测试漏传现有 Session/MCP 路由，接线与既有 lifecycle live 测试一致；工具不可见的根本原因尚未确认。不继续盲目重放，不以回合完成或 sentinel 代替实际调用。

新 Settings 生产 Agent handler、Wry/native App、真实生产 v11 来源的多步迁移尚未验证。fixture 转换、SQLite 失败恢复和浏览器结果分别成立，不替代这些证据。

## Full Catalog and integration

Catalog run 2026-10-09T09-01-49-895Z-68d80dfe：8/8 定义执行完毕，outcome=failed，退出码 1。命令通过 quality/runner/execution.ts 的 startRun({ selection: "full", definitionIds: ["source-size", "typecheck", "core", "openspec", "native-parity", "frontend-build", "preview-fixtures", "service-runtime"], workers: 2, report: false }) 执行，并指定已核验的 cargo-nextest 0.9.146。

| Definition | Result | Case counts |
| --- | --- | --- |
| source-size | passed | 6 passed |
| typecheck | passed | 10 passed |
| core | failed | 746 passed / 2 skipped / 12 failed |
| openspec | passed | 1 passed |
| native-parity | passed | 14 passed |
| frontend-build | passed | 3 passed |
| preview-fixtures | failed | 8 passed / 2 failed |
| service-runtime | failed | 39 passed / 5 failed |

Core 停于 Core Rust 步骤，完整 Host 尚未开始。12 项失败按共同边界归集：恢复链漏接新相邻步骤；历史测试停在 layout8 或硬编码 current/future 版本；历史来源错误使用当前默认/decoder。修复复用旧转换，不刷新历史来源字节，不修改断言来掩盖结果。聚合执行与 v4 补充复验结果见上节；完整复验仍待记。

service-runtime 中 1 项属于本次窄输入契约，mcp-tool-schema 的合法样例已改为 name/bundleId/configuration，同时旧完整对象作为明确拒绝样例；定向 1/1 通过。

其余 6 项在干净 init 上单独复现：preview-fixtures 两条旧 src/fixtures 路径；authority-summary-pages 的旧 src 路径；entity-read-projection 的旧 esbuild resolveDir；preview-lifecycle 的旧 source pattern 与 src-tauri 路径。基线复现日志为本工作区 .test-results/init-existing-contract-failures.log。依仓库“发现问题不扩大当前任务范围”规则，已向用户请求决定是否授权修复这些存量测试并有边界地排查 Agent 工具不可见，当时尚未取得答复；用户随后明确要求保留已知结果并合并 init，未扩大修复范围。未静默跳过或计为通过。

init 在施工期间推进到 5d531a5f98a182fd4555422e55b838c12ae9717f，包含独立的 workspace usage 改动。该轮结束时 commit、并发核对与集成尚未执行；后续集成见末节。

## Complete browser-file check

命令：PLAYWRIGHT_BROWSERS_PATH 指向已安装浏览器缓存，使用 node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts workspace-settings.spec.ts preview-capture-deletion.spec.ts --workers 1。结果 exit 1，19 passed / 11 failed，3.8m；日志 .test-results/preview-domain-boundaries-browser-complete.log。新增配置/关系/Capture 场景包含在通过项中。

编码 owner 只读对照 base b2d207e14 后集中归组：Capture 两项 fixture 仍传旧 setPreviewRuntimeError 且未挂 ErrorNotifications；Settings 八项 fixture 未模拟 list_tilt，产生额外通知与定位/点击干扰；Settings 一项错误文案同时投影到页面和通知，全页面定位器不唯一。相关基线生产读取、错误边界与旧 fixture 接线均已存在，本次未修。Newer Bundle 的单 dialog 失败归入 Tilt 通知是源码和同 fixture 因果推断，日志没有命名剩余 dialog；没有执行 base 浏览器，不把只读分类写成基线实跑。

第二轮 Catalog run 2026-10-09T09-18-43-483Z-23b0e178 已完成，8/8 definitions，outcome=failed，exit 1。Core Rust 实际 758 passed / 2 skipped；Host 实际 999 passed / 4 failed / 65 skipped。core 定义因此停在 Host 步骤，后续 Python、Node、Host build 与其他协议步骤尚未执行，不能计为完整 core 定义通过。

| Definition | Result | Case counts |
| --- | --- | --- |
| source-size | passed | 6 passed |
| typecheck | passed | 10 passed |
| core | failed | 1758 passed / 67 skipped / 4 failed |
| openspec | passed | 1 passed |
| native-parity | passed | 14 passed |
| frontend-build | passed | 3 passed |
| preview-fixtures | failed | 8 passed / 2 failed |
| service-runtime | failed | 40 passed / 4 failed |

上一轮 Core 的 12 项失败全部消除，MCP 窄输入测试也通过。新暴露的三项 Host storage_upgrade 失败为已触及版本边界的测试期望漏接 layout8→9：完整注册序列缺最后一步，lost-response 最终版本仍期望 8，缺步测试剩余步骤数量仍期望 3。生产注册序列已实际执行正确；修复继续保留精确逐边界验证、失败恢复和缺步拒绝断言，storage_upgrade::tests 完整定向族 13 passed / 0 failed，7.23s，命令为 node tooling/build/src/application-build-context.ts run cargo test --manifest-path apps/desktop/host/Cargo.toml storage_upgrade::tests --lib -- --test-threads=1，完整日志 .test-results/focused/c-host-storage-upgrade.log。独立存储 reviewer 已审查最后差异并核对日志，无 P1/P2；本轮未重新运行完整 Catalog，不把定向通过覆盖原完整运行的失败。

第四项为 commands::change_execution::tests::compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence，报 ManagedPathOutsideRoot。最小调用链检查：verify_workspace 返回 canonical_path，cleanup_current_unbound_workspace 将原 source 与 canonical workspace 传入 remove_managed_worktree，后者按原 source/.sdable/worktree 做字面路径前缀判断；macOS /var 与 /private/var 路径别名触发拒绝。相关测试、Host 调用与 Core Git 文件在本 worktree 和 init 相对基线均无差异。尚未在基线单独重跑，结论基于完整测试错误与未改动调用链的源码对照；未扩大为 Git 路径修复。

上述结果保留为本次实现的已知限制。存量 Node/browser 夹具、Git 路径与 Agent 工具不可见未在本次扩大修复范围。

## Delivery boundary

最终再次执行三个相关 Change 的 strict 校验、git diff --check 与中央 source-size 检查，均 exit 0。最后一批只适配实际新增相邻步骤的测试契约，未放宽失败或恢复语义。完整验证的所有原失败记录保留。

上一轮因完整验证未收口而保留未提交实现。用户在获知这些失败和缺口、确认三项独立 CR 均已修复后，明确要求进行 init 合并；本轮按该直接指令收束代码并集成，不把已报告失败改写为通过，不扩大附带修复范围。Current、真实 Agent/原生 App 证明、Human Accept 和发布仍分别保留其实际状态。

合并前只读检查：主 init 工作区干净，HEAD 为 624b6ee359fa565cc13cb2cbb11e93d4f89ef2b6；5d531a5f9 之后仅追加主窗口原生拖动权限改动，未改动本次已记录的阻塞路径。独立 worktree HEAD 仍为 813ccc64a，index 为空，未提交实现现场保留。

## Authorized init integration

用户在获知既有失败、确认三项独立 CR 均已修复后，明确要求进行 init 合并。实现以 0c7defbf48060e01c59aeb62fb3cd79c5c28677b 收束；提交前与第二轮 Catalog 冻结材料逐文件比对，仅最后 13/13 通过且独立复审完成的 Host storage_upgrade 测试及三份收束文档不同，其他实现与实跑材料一致。

首次目标 init 为 624b6ee359fa565cc13cb2cbb11e93d4f89ef2b6，随后 init 合入 Agent 初始化并推进到 c6fd1873d0a0a738095c22994701749effde41af。实际在独立 worktree merge --no-ff --no-commit 后者，共同祖先 b2d207e14fe1360784ed496a59922e4a383b8469。现存所有 worktree 已核对；其他工作树的未提交改动保留。

四处冲突位于 ProjectEntry、useProjectEntryModel、execution-workspace 和 structured-error-consumers。整合保留 init 的聊天职责提取、三个 draftAvailable 入口、初始化/重试与 activeServiceTier，同时保留 Capture 项目投影；新 ProjectEntryChatContent 使用 registeredPreviewCaptures，Preview 使用 selectedAttemptCaptures。两个 fixtures 同时保留 WorkspaceUsage、根目录模块解析和独立 Capture 输入。Host 注册、API 与类型自动合并。Current Spec 与 c6fd1873 完全一致，本 Change 未推广 Current。

独立 gpt-6.1-sol reviewer 在五个解决文件冻结后审查双方边界、全部自动合并接口与旧入口残留，结论为未发现合并引入的 P1/P2；没有将静态 CR 写成测试证明。

| 集成验证 | 实际结果 |
| --- | --- |
| Catalog run 2026-10-09T10-05-35-814Z-9f921aa4 | 5/5 definitions passed，exit 0，limitations=[]：source-size 6、typecheck 10、openspec 1、native-parity 14、frontend-build 3 个 passed case；总 34 个 |
| 类型与 native 契约明细 | 13 projects / 785 maintained sources；185 commands / 189 typed calls |
| Host 编译和 commands::startup_execution::tests | 3/3 passed，完整 lib test 编译通过；不是完整 Host 套件重跑 |
| chat-capability-views、service-runtime、mcp-tool-schema | 11/11 passed |
| workspace-settings / preview-capture-deletion 的七个选定场景 | 7/7 passed，含历史 Attempt 切换、来源版本、删除与迟到读、窄配置和单关系命令 |
| agent-initialization / workspace-usage | 两个完整文件 16/16 passed |
| 两个冲突 fixtures 的四个选定场景 | 3 passed / 1 failed；Preview 扩展、原生能力和工作区占用通过，通知总数断言预期 2、实际 3 |

Catalog 仍通过既有 quality/runner/execution.ts startRun 入口，只选择 source-size、typecheck、openspec、native-parity、frontend-build，workers=2、report=false，并使用已核验的 SDABLE_NEXTEST_PATH。没有重跑完整 Core/Host 或将之前 failed Run 改写为通过。Host 仍用 application-build-context 的受支持 cargo test 入口；Node 用 node --test 上述三个契约文件。浏览器在仓库根使用既有 Playwright 配置、已安装浏览器、workers=1、独立 ignored 输出目录，无重试。

新增失败为 structured-error-consumers.spec.ts 的 project, runtime, and chat catches preserve one source envelope for display and copy，停在第 82 行通知总数断言。对干净 init@c6fd1873 执行同一单测试，在同一行复现 Expected 2 / Received 3、exit 1；该 baseline 不含本次 Capture 改动。多出通知的根本原因尚未确认，调查止于判断合并相关性，未改断言或扩大修复。全部 browser 本轮合计 26 passed / 1 failed，对照失败另记，不累加为产品通过。

日志保存在本工作树 ignored .test-results/preview-domain-boundaries-init-{catalog,host,contracts,browser-own,browser-shared,browser-conflicts,baseline-notifications}.log；正式 Catalog summary 位于其 Run 目录。初始合并冲突、浏览器失败与基线对照原样保留。git diff --cached --check、冲突标记及未合并 index 检查通过。

实际合并提交为 0ea2286947fa8b43bbd4177caeb89c43413bf7b5，两个父提交为实现 0c7defbf48060e01c59aeb62fb3cd79c5c28677b 和 init c6fd1873d0a0a738095c22994701749effde41af。推进前再次核对 20 个 worktree、主 init 精确 HEAD、干净 index/worktree 与祖先关系；随后主 init 通过 --ff-only 前进到合并提交，完成后工作区干净。其他工作树改动未触碰。

本次最后仅补记该真实 Git 结果，不更改已验证源码。真实 Agent 工具调用、原生 App、生产来源迁移、完整 Catalog、Human Accept、Current 推广与发布的缺口不因本次合并而消失。
