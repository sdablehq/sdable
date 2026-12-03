# C 正式结果与来源接线批次验证

记录时间：2026-10-05 04:37:58 UTC。本文件是内部施工与交接记录，不改变 Current 或 Human 决策。它补充 C 阅读体验批次验证（内部记录未随公开源码发布），对应 coverage.md（内部记录未随公开源码发布） 的 C1、U2、U3 及 B2 的 worker 调用接线；Host 生产者闭环尚未完成。

## 已消费与已提交

- A 明确交付 `55bf94d16bcb6e51e0e91de1f959bb3c22697a1f`，C 接入提交为 `950feef83ce77418e85d512062cde635326a93f2`。仅消费明确交付的提交，没有从 A/B 工作树复制未交付源码。
- C worker factory 调用与公共前端类型：`43c3cb9414844d92b68fce3e8b057d801b0a3fac`。
- C Core attention 与聊天来源消费：`96a9b058dac249b8a1db97696bf7c317f90d59b1`。
- C 正式结果视图、rail 与 R 定位：`97794a7cf724a40ea7eef8dba783f16b4e1a67d7`。独立 UI 工作树原提交为 `1caea32af4cb13dcd51ec0f313ffc0370efcd8ad`；接入后两者整个 tracked tree 的 diff 为空。
- A 已串行移交 `agent_turn_tools.rs`、`implement_change_execution.rs`。C 对关联 `definition_revision.rs` 只做同一真实报告来源链的必要适配；未改 A 的 Ready 结果算法。

## 已交付行为

worker 使用唯一 API `control_plane::preview::environment::for_attempt(&RegistryState, &ProjectId, &ChangeId, Option<&AttemptId>)`，Change 来自 `session.change_id()`。前端 `PreviewRuntimeStatus.previewContext` 与已交付的环境 DTO 同步，没有实现平行 factory、补探测或自动启动。

Core attention 从 ImplementChange 的 `resultSourceTurnId` 经 canonical Turn 找到所属 Session，并核对 Project/Change。历史未知来源保持显式 null。聊天按照真实结果 Turn、当前 attention 或精确 Candidate 消费，不再用 receipt 创建者、`Turn.action_execution_id`、时间或后续消息猜归属。运行 Tab 沿用原 attention 与 Human 处理入口。

reviewer 归档附近提供独立只读结果入口，聊天历史不可用或尚未分页到提交位置时仍能读取该 reviewer 的正式记录。worker、reviewer、R 入口共用既有 Review 读取与内容组件。详情先显示代码结论和原因，再展示各 R、其定点 Evidence 反馈及可用的 R 定位链接；历史 Binding 评估与没有代码结论的旧记录保持原属性。

rail 仅消费 Host 轻量 `codebaseTag/codebaseApplicability`，Session 活动继续由原 SessionIndicator 表达。代码通过与 R 未通过可同时呈现，不推导 Ready 或 Accept。R 定位复用已有选择/滚动边界，Project/Change 身份隔离，保留 worker 草稿与旧 R 阅读位置。

## 实际检查与证明范围

| 检查 | 实际结果 |
| --- | --- |
| Core attention 定向测试 | `cargo test -p sdable-core change_runtime::tests::attention` exit 0，6 passed / 1 ignored；ignored 为原有外部快照目录 fixture，未新增跳过 |
| 新 canonical source 回读测试 | 独立重复执行 `attention_source_session_follows_the_canonical_report_turn_after_reload`，1 passed；属于上行集合，不另累加 |
| U2 四个浏览器文件 | 24/24，exit 0，约 9.8 秒；涵盖 entry/result/rail/subagent-detail |
| Change 状态浏览器回归 | 7/7；与额外 readable 组同次运行，结果分开保留 |
| R/E 受影响回归 | 父层补跑 5/5，0 skipped、0 flaky；真实非零滚动、草稿、后台阶段变化、键盘及窄屏 |
| 相关前端契约 | C 接入后 31/31，exit 0；包括 chat-capability、change-detail、review placement、session rail |
| 标准 TypeScript 入口 | UI 与 C 接入后均通过：4 projects、702 maintained sources |
| source-size | 通过，3 个原有声明式例外未改；ProjectEntry 为 873 物理行，未触发 900 行拆分 |
| OpenSpec strict | align-evidence-review-contract、group-evidence-review-sessions、clarify-preview-runtime-configuration 均 valid，exit 0 |
| C delta coverage 地址 | workspace 19、activity 9、conversation 9、managed execution 9，共 46 个 Scenario，缺失 0；只证明映射完整 |
| staged diff / ownership | 9 文件来源投影提交与 23 文件 UI 提交分别审查，未混入 Host 未验证生产者批 |

U2 的有效拒绝、系统失败、历史属性、无代码旧记录、过期异步响应、只读重取、分页、焦点返回、草稿和附件均由浏览器 fixture 覆盖。R 定位测试先断言 overflow 和至少 150px 实际滚动，再比较返回位置。窄屏、固定入口、代码通过但 R 否定、R 定位与 rail 截图已经目视检查。这些均不是原生 App 或真实 Provider 证据。

关键复现命令沿用仓库入口，无新增测试调度。浏览器使用已安装的 Playwright Chromium 缓存；临时和输出目录隔离：

```sh
node quality/typecheck.ts
node quality/checks/check-source-size.ts
node --test src/features/evidence/evidenceReviewPlacement.test.ts quality/cases/contracts/session-rail-presentation.test.ts quality/cases/contracts/chat-capability-views.test.ts quality/cases/contracts/change-detail-presentation.test.ts
playwright test quality/cases/preview/evidence-review-result.spec.ts quality/cases/preview/evidence-review-entry.spec.ts quality/cases/preview/evidence-review-rail.spec.ts quality/cases/preview/subagent-detail.spec.ts --workers=2
playwright test quality/cases/preview/execution-workspace.spec.ts --grep 'tab selection survives|workspaces retain|R and E switches|narrow R tabs|proof reason' --workers=1 --reporter=json
```

## 保留的失败

1. 正式四项目 typecheck 发现新增 nullable 字段的 fixture 接线遗漏，以及 ProjectEntry 空值窄化；均在相应 owner 范围内改正，最终标准入口通过。C 接入后首次重跑因 TMPDIR 目录不存在退出，建立隔离目录后通过；未把该次启动失败算作类型验证。
2. U2 早期运行保留了 fixture 展开状态、精确只读调用清单和 reviewer 操作区遮挡分页等失败。操作区改为正常布局，R 定位复用原选择边界；最终 24 项全部通过。没有删除或跳过仍承诺的场景。
3. 额外 `readable-evidence-review.spec.ts` 组 7/7 失败。首例 `automatic detail waits for a failed Board first page and resumes after retry` 在无 U2 的 C `96a9b058` 基线上同样 exit 1：`getByRole('dialog')` 匹配 4 个元素，其中三个为 error-notification，一个报告 ResizeObserver loop。其余六例存在错误通知遮挡，未延伸根因调查；不能把首例对照扩大成其余六例已逐一证明的结论。未修改该文件或底层错误处理，也未将本轮浏览器检查写成全绿。
4. 上一批 `entity-read-projection` 的 40/41 契约结果及缺少 actionExecutions 的 baseline 失败继续保留于前一份记录，本批未重跑或修复该问题。
5. Host 首次检查停于缺少打包资源。补齐输入一致的真实构建资源后进入业务编译；本批适配中的 import 与重复测试模块接线错误已修正。最终 Host 测试编译仍因下面两处 B 模块缺失退出 101，未执行任何本批 Host 测试。

## Host 生产者施工现场与阻塞

未交付 Host 批保留在 `review-source/harness` 工作树、`codex/review-source` 分支，基于 `96a9b058`，以下 7 文件为 unstaged，尚未 commit 或并入 C：

- `src-tauri/src/commands/agent_turn_tools.rs`
- `src-tauri/src/commands/command_support.rs`
- `src-tauri/src/commands/definition_revision.rs`
- `src-tauri/src/commands/implement_change_execution.rs`
- `src-tauri/src/commands/implement_change_execution/tests.rs`
- `src-tauri/src/commands/ready_request.rs`
- `src-tauri/src/control_plane/change/commits.rs`

同一生产函数在既有 Change/Work SQLite 原子边界内核对当前 revision/Attempt、选择或创建 receipt，并保存 needsInput、事项与真实 Turn。复用既有 current_implementation 查询、receipt builder 和 pending durable commit 保护。普通续聊不必经过显式 Run，因此 Human 解决旧 attention 后的新 Turn 保留原子创建新 receipt 的路径。认证复用 Ready 的已绑定当前 Turn 检查，Definition proposal 在写入前先检查来源；不改 Turn.action_execution_id 结算语义。

配套测试包含以下待执行断言：生产 persist 函数、SQLite 重开与 Core attention 回读、跨 Session receipt 复用、同 Turn 幂等/内容冲突、Human 处理后下一 Turn、写入失败无半提交与重试、Turn 终态保留 needsInput，以及真实 SessionController/with_tool_invocation 的认证拒绝。它们尚未运行；直接 DynamicTool 注册到 Provider/native 的整体路径也未证明。

最终编译命令：

```sh
cargo test -p sdable-desktop --lib implement_change_execution::tests --no-run
```

实际 exit 101，仅报告两处 E0433：

- `agent_turn_execution.rs:394`：找不到 `preview::environment`。
- `evidence_review.rs:181`：找不到 `preview::environment`。

另有三个未修改模块的 unused-import warning。父层已读取完整日志；格式与 diff 检查通过，不能替代编译成功和测试实际执行。遵循 commit 门禁，Host 批保持未提交，等待 B 明确交付 factory 提交后再联编、执行以上生产者测试及受影响的 Ready/Definition 结算回归，随后审 staged diff 和提交。

## 产物与后续验收

C 的忽略目录 `.test-results/review-experience/delivery-c2/` 保存最终 U2 截图与 last-run、父层五案 JSON、额外失败 traces、无 U2 基线单例 JSON/error-context，以及 Host 最终编译日志。早期 U2 失败产物仍保留在 UI 独立工作树，未清理。

完整 Core/Host/build 仍由 A 通过单一 Catalog 执行。本批没有真实 Provider、原生 App、真实数据迁移或 Ready/Accept 全链路通过证据；C1/U3 生产者闭环不能标完成。没有合并 init/main、发布、Human Accept 或 Current 推广。
