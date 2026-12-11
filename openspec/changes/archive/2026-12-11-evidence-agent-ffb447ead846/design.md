## 参数与错误归属
只在 kind=code 显式提供 evidence.commit 时执行。工具 Schema 与 Rust 入口使用一致的格式约束。复用已有 Git OID 判断并按最小范围开放：40 或 64 个十六进制字符，非全零。短号、长度错误、非十六进制或全零均在解码接纳边界产生带字段路径的类型化拒绝。示例提示为“请提供完整 Git 提交哈希；如需读取当前工作区，请省略此字段”。

合法外形继续使用既有的 Git 解析与精确身份核对。若成功解析但原输入经证实为缩写（如 SHA-256 仓库的 40 位前缀），由来源边界按已知的参数不匹配返回纯拒绝。仓库权限、读取或进程故障保留原身份。复用既有解析结果，避免额外 Git 调用。错误分类位于仍知晓参数来源的边界；沿用 handler 与 bridge 的 OperationRejection 投影。

## Spec 归属
在 Current「Host 依权威材料验证并原子保存 Evidence 绑定」既有引用场景中补充本条件。保留其他场景及 align-evidence-review-contract 中的 Binding 行为；工具结果与 classify-session-tool-failures 已定义拒绝及报告资格，无需重复新增或删除 Requirement。

## 已核实的 Evidence 调用链与责任位置

扫描基线为 dev 的 8a2416592。下表 Rust 路径相对 apps/desktop/host/src。

| 责任位置 | 当前行为 | 实施或核对点 |
|---|---|---|
| commands/session/agent_turn_tools/mod.rs:426、445、491，SubmitEvidence 工具 | 公开字段为 evidence.commit。说明要求完整提交号，Schema 仅要求非空；handler 解码后调用 capture_evidence::submit | 公告 Schema 表达合法完整 OID；在 Rust 请求解码接纳处，对 kind=code 且显式提供 commit 的值执行同一格式规则。无效值在读取 Project、工作区或启动 Git 之前返回，定位 evidence.commit。 |
| commands/capture_evidence.rs:25、204、259、306、352，CodeReference 与 ReferenceSubmission::code | Some(commit) 原样生成 CommitFile，省略时生成 WorktreeFile；submit_reference 先查询重放回执，再读来源并提交快照 | 在字段仍属于工具请求时完成格式拒绝；经接纳的引用沿用原请求键、重放与原子保存。历史回执继续使用首次保存的来源。 |
| git/paths.rs:167，valid_oid | 已有恰好 40 或 64 位、ASCII 十六进制、非全零检查 | 复用此判断向 Evidence 入口提供有限访问；通用格式判断无 Git 子进程。 |
| commands/change/evidence/reference_source.rs:26、68；git/committed_files.rs:5、35；git/allocation.rs:12 | read_selected_commit_files 调用 verify_exact_commit；输入能解析但与完整身份不同，当前返回 ReadFailed | 复用已取得的解析结果。成功解析且证实输入是前缀时，保留可辨认的不匹配原因，由 Evidence 来源边界转成字段拒绝；实际读取或权限失败按原错误返回。 |
| git/error.rs:63；agents/tool_outcome.rs:40、49、96、110 | 泛型读取失败归为 gitOperationFailed；工具已支持 tool_rejection_data、from_rejection，continue_on_git_change 处理材料变化 | 复用类型化拒绝，给出字段路径和修正提示。分别验证纯拒绝、真实读取失败和既有材料变化语义。 |
| agent_runtime/acp_mcp_bridge/request.rs:57、79、176；commands/session/agent_turn_execution/mod.rs:594 | bridge 把纯拒绝返回给 Agent，将真实故障交给 report_retained | 同一请求在 handler 和 bridge 均返回 isError=true 与具体原因；只有真实故障产生应用报告。 |
| apps/desktop/src/lib/applicationErrorReporting.ts:90、applicationErrorResults.ts:98（前端路径） | 桌面观察 Host 诊断并呈现故障 | 用现有订阅观察 Toast 次数和 errorId，修正发生在 Evidence 生产者，不在前端按 90901 或文案过滤。 |

### 验收位置与既有样例

- commands/capture_evidence/tests.rs 与 commands/change/evidence/reference_source.rs 的相邻测试覆盖真实入口、提交文件、工作区来源及重放；以同一路径验证短号零写入、合法完整号读取原文和省略字段读取工作区。
- agent_runtime/acp_mcp_bridge/request/tests.rs 的 image_submission_reports_storage_failure_but_only_returns_input_refusal 已覆盖「输入拒绝／真实存储故障」的区分，沿此模式验证代码引用；桌面计数使用仓库根 quality/cases/application/application-error-boundaries.page.vitest.test.ts。既有图片用例的记录在 openspec/changes/classify-session-tool-failures/coverage.md。
- 以具备 Running Attempt 的真实 Agent 提交短号 5d98c36e8 这一类输入并改用测试仓库自身的完整提交号；记录修正前后的工具回执、Evidence/Binding 数、故障报告与 Toast 次数。真实 Git 故障用同一次失败的 errorId 核对两端。