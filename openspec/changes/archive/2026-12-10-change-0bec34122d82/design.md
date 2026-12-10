## Agent 接口
```ts
type Range = { startLine: number, endLine: number }
type Input =
  | { kind: "text" | "image", summary: string, content: string }
  | { kind: "code", summary: string, path: string, commit?: string, range?: Range }
  | { kind: "terminal", summary: string, captureId: string, range?: Range }
  | { captureId: string, summary: string } // 现有 Preview 截图
type Binding = { requirementKey: string, applicabilityRationale: string, limitations?: string[] }
sdable_prepare_terminal_capture({ requestKey }) → { captureId, outputPath }
sdable_submit_evidence({ requestKey?, evidence: Input, bindings?: Binding[] })
```
文本 content 是正文，图片 content 是原图 data URI。普通提交必传 requestKey，Preview 截图按既有 Capture 和用途派生回执身份。普通结果沿用 {evidence, bindings}，截图沿用图片及采集事实两份结果。summary 为作者单段摘要，按现行规则校验。Project、Attempt 和会话由 Host 取得。
## 执行顺序、调用方与代码落点
以下路径相对仓库根目录，标有“拟新增”的模块是本次实现落点。

| 时机 | 调用方 → 责任上下文 | 代码及结果 |
|---|---|---|
| 命令执行前，Agent 调用 prepare | agent-collaboration → change-lifecycle → execution-workspace | `apps/desktop/host/src/commands/session/agent_turn_tools/` 发布工具并转交已绑定 Session/Turn。Host 复用 `load_bound_running_runtime`、`commands/change/workspace/workspace_resolution::verified_change_workspace` 核对 Attempt 和工作树；工作区模块分配文件，工具原样返回 `{captureId, outputPath}`。 |
| 命令运行至退出 | Agent 的原执行环境 → 分配的文件 | Agent 可执行 `pnpm test > "$outputPath" 2>&1`；退出后选择全文或片段提交。命令成功、失败都能留下材料。写入期间不观察文件，也不发布 Evidence。 |
| 收到 submit | agent-collaboration → acceptance-evidence；Host 编排器按需调用 execution-workspace | 在 `commands/capture_evidence.rs` 的既有分派处接入引用输入，业务编排留在 `commands/change/evidence/`。先调用 Core 的原回执重放；首次提交才取绑定工作区、解析来源和范围。材料读取与提交持有工作区使用权，收尾等待在途使用者退出。 |
| 接纳与发布 | Host 证据命令 → acceptance-evidence → persistence | `crates/sdable-core/src/authority/repository/proofs.rs` 用现有 Project 写事务核对 Attempt 和绑定，调用 `crates/sdable-core/src/evidence.rs` 保存快照和回执。成功提交后经 `candidate_gate::submit_evidence_inner` 所用的变更投影失效通知刷新摘要。分配和写日志不会使材料出现在证据列表。 |
| 退役或回收 | change-lifecycle → execution-workspace → persistence | Change 决定可清理的 Attempt/Workspace。Accept 在 `commands/change/acceptance/acceptance_closing/` 和工作树回收链路接入，Delete/Remove 在 `commands/change/lifecycle/change_cleanup.rs` 的原清理进度接入。使用者关闭后，由同一工作区模块清理并返回实际结果。 |

### 工作区拥有临时文件与登记
在 `apps/desktop/host/src/commands/change/workspace/terminal_capture.rs`（拟新增）集中实现 `prepare(boundAttempt, requestKey)`、`read(boundAttempt, captureId)`、`release(boundAttempt)`。绑定参数由 Host 构造。文件只在已核验工作树内的 `.sdable/tmp/terminal/<captureId>.log`，排除规则复用 Git 工作区 owner 的初始化与材料指纹规则。文件和独占创建归此模块，服务运行时仍负责托管服务自己的日志。
登记由执行工作区拥有，持久化适配落在 `crates/sdable-core/src/project_storage/` 的 Project SQLite。以 (attemptId, requestKey) 唯一，保存 workspaceId、captureId 及是否已完成创建；相对位置按 captureId 派生，返回的绝对路径只在调用时拼出。先事务保留登记，再独占创建并确认可写，最后标记已就绪并返回。分配重试复用同一登记：创建中断从原位置继续，已就绪文件保留已有字节；就绪文件遗失时报告原登记失效，可用新请求重新留存。
Attempt 继续使用时（含同一 Attempt 的返工、Host 重启）保留登记和文件。提交后亦可继续引用其他行。Attempt 退役但工作树复用时只删该 Attempt 的登记文件；整棵工作树获准回收时复用原 Git 清理及后置核验。物理删除已确认后才撤销对应登记，失败或中断从原清理依据继续。关闭页面、结束某个 Turn 或完成一次提交均不触发回收。

### 提交时取样，读取时使用快照
commit 代码调用 `apps/desktop/host/src/git/committed_files.rs::GitSession::read_selected_commit_files`；工作区代码按仓库相对路径在已核验工作树内取一次字节。终端调用工作区模块按登记读取普通文件。Host 证据适配在 `commands/change/evidence/` 对两种字节输入共用行截取：1-based 闭区间，省略取全文；保留换行、制表符和 ANSI。工作区整文件摘要与片段取自同一次读取；来源不适用或范围越界时返回原因，证据事务不产生部分结果。
Project SQLite 永久记录按现有 Evidence 保留周期管理：保存提交时所选原文、contentHash、origin、作者摘要、绑定及回执；日志全文仅在选择全文时成为正式原件。暂存登记、正式快照分开存储。工作树清理不影响已提交证据，Change 本身进入删除时遵循既有业务材料清理规则。持久格式变化由 Project SQLite 唯一相邻升级迁移，Host `apps/desktop/host/src/storage_upgrade.rs` 调用。
## 交给阅读端的契约
```ts
type Origin =
  | { type: "commitFile", path: string, commit: string, range: Range }
  | { type: "worktreeFile", path: string, fileHash: string, head?: string, range: Range }
  | { type: "terminalCapture", captureId: string, range: Range }
EvidenceRecord.origin?: Origin
getEvidenceOriginal(projectId, changeId, evidenceId) → Promise<string>
```
origin 描述材料位置；既有 source 描述观察来源。range 是实际保存区间。旧记录使用原有正文和已知来源。Project 库内证据从数据库归属取得 project_id，按需在对外 DTO 投影。attempt_id 与 observer_session 记录执行与观察归属，沿现有资格与历史来源规则处理。
