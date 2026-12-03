# 实施验证

## 精确修订

- Core 定向测试通过 1 项。读取预算证明确认和回执可按 interaction ID 读取单条记录，Session 和 Turn 的读取量为零。
- Host 定向测试通过 30 项，包含真实 Git 仓库的目标冲突、受管理分支身份、无关 rebase、无关文件和 index 保留、排他写入，以及修订接续。部分写入恢复从原批准材料重试，清理该操作留下的临时文件，跳过已经匹配的文件，只写未完成的目标。
- Chromium 回归覆盖运行中的原入口和完成后的历史入口，两者都用同一 interaction ID 调用 `get_definition_revision_application`。关闭期间不会自动重开，回读不会再次提交采纳命令。
- 已批准历史仍读取原格式。旧请求若没有可信材料或文件基线，保留原请求并返回结构化错误。此次未改变持久格式或数据版本。
- 定向测试验证了读取预算和实际文件效果。隔离原生单次恢复的端到端 IPC 用时约 524 ms，包含 WebDriver 开销。尚无正常采纳、各阶段细分和改动前的可比较基线。

## 入口与状态来源

| 入口 | 布局与状态来源 | 验证 |
| --- | --- | --- |
| Approve & Run、Resume、Rework | 横向，原 Action 与执行记录 | Action 浏览器测试覆盖原命令关联、回读和接续。 |
| 保存完整方案、采纳修订 | 横向，原 Definition Action、interaction 及发布状态 | Action 浏览器测试覆盖原请求回读，Host 和 Core 覆盖确认与写入。 |
| Accept 进行中、恢复、历史 | 纵向，原 Accept 请求、Action 和 receipt | Action 浏览器测试覆盖操作顺序和原记录读取。 |
| App 启动、存储准备、退出及安装更新 | 纵向，原启动、退出和更新快照 | 已验证原生启动和重启，退出与更新安装需逐入口验证。 |
| Project 准备、登记、移除及存储恢复 | 纵向，Project 准备和维护 owner | 已验证隔离 Project 的登记、准备和重启后打开。移除、存储恢复与工作台交接需逐入口验证。 |
| 停止或删除 Change | 纵向，原停止与删除请求 | 停止命令复用原 ID，工作轮次浏览器回归通过。原生成功与失败回执待覆盖。Accept 和退出内的清理仍是父操作步骤。 |
| Preview 启停与显式集成 | 横向，原 Preview/Action 与 Service 状态 | 通过类型检查和生产构建。Preview 集成浏览器用例由仓库既有规则延后。 |
| 启动项测试和 Preview、Tilt、Agent 组件维护 | 纵向，有单一步骤时显示一个真实等待节点 | 通过类型检查、生产构建和单阶段回看用例。实际安装及取消的原生验证待覆盖。 |

现有 UI 未找到独立的「停止全部」「清理工作区」或「Project OpenSpec 维护」长操作入口。其现有调用归属父操作、Action 或项目准备；本次没有新增业务入口。现有后台检查和普通 Agent Turn 继续由所属页面呈现。

## 执行记录

| 检查 | 结果 |
| --- | --- |
| `openspec validate unify-operation-progress-dialog --strict` | 通过。当前能力基线未推广。 |
| `pnpm check -- coverage` | 通过。 |
| `node tooling/build/src/application-build-context.ts run cargo test -p sdable-desktop --lib --locked -- definition_projection fixed_projection continuation_queue` | 30 项通过，最终复跑使用与原生证据相同的隔离源码。主工作区另有未暂存的工作轮次改动触发两个 `E0382`，这些文件未进入本次改动。 |
| `cargo test -p sdable-core --lib representative_interactions_stay_within_declared_read_budgets --locked` | 1 项通过。 |
| `pnpm typecheck` | 通过，12 个项目。 |
| `pnpm test:vitest cases/contracts/progress-reading.browser.vitest.test.tsx cases/contracts/progress-time.browser.vitest.test.tsx cases/contracts/action-order.browser.vitest.test.tsx ActionExecutionDialog.browser` | 4 个 Chromium 套件、27 项通过。扩大筛选时，既有 `definition-revision-action-order.browser` 另有 19 项失败，已记录于 [修订审阅验证](../compact-definition-revision-review/coverage.md)。 |
| `pnpm test:vitest WorkRoundHeaderControls.browser WorkRoundProgress.browser` | 2 个 Chromium 套件、25 项通过。与前四组一起在最新 `init` 的暂存快照复跑，合计 52 项通过。 |
| `pnpm test:vitest AgentConnectionsPanel.candidateAdmission.vitest` | 5 项通过。2 项连接认证相关断言在未修改的 `1fcfa3ede` 上独立复现相同失败。 |
| `pnpm test:vitest ProjectEntryRevision.browser` | 5 项通过，包含按原批准恢复。1 项期待历史夹具中的正文自动显示，在未修改的 `1fcfa3ede` 上独立复现相同失败。 |
| `pnpm check -- frontend-build --no-report` | Catalog 通过，包含生产构建、正式产物隔离和 bundle chunk 检查。原工作区有指向已退休连接器的本地依赖链接，构建在隔离 checkout 移除该链接后完成。运行编号 `2026-11-12T11-03-58-293Z-4b0048b1`。 |

## macOS 和真实 Codex

- 通过打包 App、Wry 与真实 Codex，观察到两次修订提案工具调用。第一次被 OpenSpec 严格校验拒绝，第二次登记通过的同一份材料。此后用合成项目的原 interaction 通过原生 IPC 执行采纳。
- 目标冲突保留外部写入且没有记录批准。恢复路径中，一次写入受阻后保留了原批准，随后在实际写出部分文件后制造另一处文件系统拒绝。原请求重试补完剩余文件，已写文件 inode、无关代码、rebase 状态和 Git index 均保持。
- 正常准备并打开同一 Project 后，重启 App 回读原 interaction，状态仍为 `completed`。不存在的请求返回稳定诊断 `40509`。关闭和重开弹窗的按钮行为另由 Chromium 覆盖。
- 隔离测试补齐了 Node、已验证连接器、Codex App 运行时与现行会话入队设置。默认调试栈在准备 Running 场景时曾发生 Tokio 栈溢出，最终原生验证沿用既有测试设置 `RUST_MIN_STACK=16777216`。生产配置保持原样。
- 本机验证摘要位于 `.runtime/operation-progress-verification/operation-progress-native-adopt.json`。真实 Agent 与原生 IPC 运行在合成项目中，桌面设置、更新、退出和维护入口的逐项原生覆盖仍未完成。

## Worker 材料准入与冻结 coverage

| 检查 | 本轮实际结果 |
| --- | --- |
| OpenSpec strict 和 `node quality/run-test-plan.ts coverage` | 两项退出码均为 0。前者校验此 delta，后者生成 Current Scenario 映射。 |
| `cargo test --locked --offline -p sdable-core --lib authority::repository::work_round::tests` | 11 项通过。确认发生在旧版材料准备之后时，Core 拒绝旧版 Turn 且不持久化该 Turn；以新版本提交成功。 |
| `definition-command-probe --work-round-definition-revisions` | 通过。常规推进消费连续确认的两版文件；停止后确认的新版在 Resume 前尚未写入。受控 ACP 收到首条恢复 prompt 时读到新版原文，数据库回读没有剩余投影。 |
| 同一 Host 测试产物 `--first-work-round-start` | 通过。Approve & Run 首次启动仍成功派发。 |
| `check-frozen-change-coverage.ts` | 定向严格类型检查通过。工作区的 revision 5 与本轮 scoped catalog version 匹配，覆盖清单核对为 13 Requirement、105 Scenario。保持全部输入文件不变，分别给出 revision 6 与不匹配的 catalog version，均被拒绝。 |

Host 回归使用隔离项目和受控 ACP peer，覆盖实际 Host、SQLite、Git 工作区及停启链路。停止后 Resume 的文件冲突与重试组合，以及真实模型或桌面窗口，仍未在本轮重验。

## 材料准入精简（2026-11-16）

本轮沿已有边界减少重复取证：无待同步材料时不加载完整 Change；文件消费后不重查队列；Core Turn 提交仅查询冻结 revision 和旧式 approved 标志，不再加载完整 Change 或投影历史。文件原子发布、目标保护及回执提交保持原实现。Coverage 保留版本、原文文件与 Scenario 映射的比较，删除传输分页审计和重复摘要比较。不新增持久状态，也不承诺在无待同步材料时探测外部修改文件。

| 检查 | 实际结果 |
| --- | --- |
| OpenSpec strict、`node quality/run-test-plan.ts coverage` | 退出码均为 0；后者是 Current Scenario 映射检查，不代表执行全部测试。 |
| `cargo test --locked --offline -p sdable-core --lib authority::repository::work_round::tests` | 11 项通过，包括确认竞态拒绝、正常提交与事务失败恢复。 |
| `SDABLE_TEST_RESOURCES="$PWD/target/debug" SDABLE_TEST_NODE="$(node -p 'process.execPath')" node tooling/build/src/application-build-context.ts run --env test cargo test --locked --offline -p sdable-desktop --features definition-command-test-support --test definition-command-probe -- --work-round-definition-revisions` | 退出码 0。真实 Host、SQLite、Git 与受控 ACP 完成无文档首次启动、两次确认后的常规推进，以及 Stop → 确认新版 → Resume。恢复 prompt 读到 `Version after Stop`，冻结 revision 10，待同步队列为空。未创建原生窗口，也未运行真实模型。 |
| 独立 checker TypeScript 检查 | `node node_modules/typescript/bin/tsc --ignoreConfig --noEmit --target es2022 --module nodenext --moduleResolution nodenext --allowImportingTsExtensions --strict --skipLibCheck --types node quality/checks/check-frozen-change-coverage.ts` 退出码 0。 |
| Coverage 隔离 fixture | 从仓库保留的 revision 5 原文在临时目录重建对应文件，13 Requirement / 105 Scenario 通过；改用 revision 6、错误 catalog 或修改一个目标文件均拒绝。临时目录已清理，不修改历史证据。 |

首次 Core 编译发现 SQL 行读取不支持直接解码 `u64`，改为读取 `i64` 后按既有边界转换；随后上述测试通过。初次独立 TypeScript 命令遗漏 `--ignoreConfig` / `--types node`，补齐运行参数后通过，未修改项目配置。历史实时工作区已不在当前检出，直接复用旧路径返回 ENOENT，因此本轮 coverage 采用隔离 fixture，不能记作本轮真实 Agent 材料同步。既有 Core 未使用变量和 Host 测试支持构建告警未纳入修改。

## 真实 Agent 停止后恢复定向核查（2026-11-16）

按用户限定，仅核查 Stop → 确认新版 → Resume 的材料一致性，没有运行完整 Core、Host、浏览器或 Catalog 套件。产品实现基于 `56fe18d2a`，本轮只增加显式 opt-in 的场景探针和证据核对。使用已认证 Codex App CLI `0.169.0-alpha.11.1`、官方 ACP 连接器 `2.6.0` 和实际发现的 `gpt-6.1-sol`。Change、确认和仓库均为隔离测试输入；worker、MCP、Host Stop/Resume、SQLite 和文件操作真实执行，无原生窗口或业务 Human Accept。

最终场景 `change:ee071eeb276f` 的完整探针退出码为 0。停止前 worker 读取冻结 revision 3；Stop 后原 Turn 为 `interrupted`。确认 revision 6 后、Resume 前检查到工作区仍为旧内容且有一个待消费投影。Resume 后实际 worker 通过 MCP 取得四份已确认文档和一个 Requirement，执行文件逐字比较及现有 frozen coverage checker。五个捕获的原文对象与实际 ACP/MCP 返回逐项相等，四份文档的 `proposedChange` 与 `recordedDefinition` 来源合并在同一原文上；coverage 为 revision 6、1 Requirement / 1 Scenario，catalog version 为 `d67fc32e549924b9fc2dd73f307761331bb6769f575e61725442ef0c16b44d82`。结束时待消费投影为空，测试 worker 已停止。

可提交摘要及原始文件摘要见 [真实场景结果](../../../quality/reports/worker-materials-stop-resume-live.json)。完整本地原件位于 `.runtime/worker-materials-live-20261116-e/`，包含 `before-messages.json`、`after-messages.json`、`stopped.json`、`expected.json` 和 `result.json`，工作区内保留 worker 自己写出的原文、manifest 和两轮 coverage。

历史执行命令（探针保存在提交 `8efa2dae2`，已从当前入口移除）为 `SDABLE_TEST_RESOURCES=<构建资源目录> SDABLE_TEST_NODE=<Node> SDABLE_MATERIALS_LIVE_ROOT=<全新隔离目录> SDABLE_LIVE_CODEX_INSTALLATION=<已安装官方连接器目录> RUST_MIN_STACK=16777216 node tooling/build/src/application-build-context.ts run --env test cargo test --locked --offline -p sdable-desktop --features definition-command-test-support --test definition-command-probe -- --worker-materials-live`。最终执行直接复用同一构建产物 `target/debug/deps/definition_command_probe-667492ece3a6bcf3 --worker-materials-live`；没有重跑其他测试。该 Change OpenSpec strict 和当时核对脚本的独立 TypeScript 检查通过。

探针接线过程的非通过结果保留：`-a` 在异步 runtime 发现结算前准备 Agent，30106，尚未派发；补上等待后继续。`-b` 已完成真实 Stop/Resume，但最终核对器未解包 `Context batch read`，进程退出 101；只修正测试解码后对原件核对通过。`-c` 追加等待 Host 历史 stdout 标记，在已有 coverage 文件且真实 worker 已进入后续 sleep 时仍未满足；该额外观察条件不属于三方一致性，结束这次运行（SIGTERM），已核对其已知子进程全部回收，未扩展诊断 Host 历史。`-d` 完成真实 Stop/Resume，但核对器错误要求总读取数恰为 5；worker 实际还读取 integrity、runtimeState、executionResult。去掉这个非契约数量断言，继续逐项核对所有真实返回、四份文档和 coverage，对同次原件通过。最终 `-e` 用修正后的探针完整执行并退出 0；未将先前失败的进程结果重标为成功。

## 一次性核查接线精简（2026-11-16）

删除专用 Rust live 探针、TypeScript 采集核对脚本及 CLI 接线，保留上面的真实执行记录和结果摘要。长期维护的入口仍为既有 `--work-round-definition-revisions` 受控 ACP 回归和 `check-frozen-change-coverage.ts`；后者可直接核对保留的 Resume 后原文、工作区文件与 coverage。此次删除不改变产品准入行为或 Scenario，也不新增真实 Agent 自动编排入口；未来真实模型复验仍需显式准备环境和执行核查。

删除后重新编译并仅执行上述 `--work-round-definition-revisions` 命令，退出码 0：常规推进读取 `Version two`，Stop 后恢复首个 prompt 读取 `Version after Stop`，冻结 revision 10、无待消费投影。直接调用既有 checker 核对 `-e` 原件与恢复后的实际工作区，通过 revision 6、1 Requirement / 1 Scenario；这是历史材料复核，没有重新运行真实模型。该 Change OpenSpec strict、`node quality/run-test-plan.ts coverage` 静态映射检查及差异检查通过，源码中无已删除探针入口或配置引用。未跑完整套件；既有编译及链接告警保留。
