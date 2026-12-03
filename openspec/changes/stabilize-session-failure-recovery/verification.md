# Verification — stabilize-session-failure-recovery

日期：2026-10-25。实现与验证基于 `init` 的 `3aee3bc65dba26099b27d9a57f3f5b61a30d41ce` 加本 Change 工作区改动。此次为外部工程施工，不是 Sdable 内部 Definition 确认、Ready、Human Accept、Current 推广或发布。

## 结果与证据层

| 检查 | 实际结果 | 证据边界 |
| --- | --- | --- |
| Core 错误契约 | **31 passed** | `cargo test -p sdable-core --lib error:: -- --nocapture`，覆盖错误目录、源类型、身份、handling_failed 和传输。不是完整 Core 套件。 |
| Host owner 回归 | **26 passed** | 最终编译后的原生测试可执行文件实际执行六个 filter：ProjectHandle 4、blocking 2、Turn failure 2、Session governance 7、Definition confirmation 5、receipt recovery 6。 |
| 隔离真实 Host 探针 | **passed** | `cargo test -p sdable-desktop --test session-failure-recovery-probe --features definition-command-test-support`。实际 Wry Host、命令、项目数据库与 Git；合成临时项目，**0 个原生窗口、0 次 Provider 派发**。 |
| 前端读取 owner 回归 | **33 passed** | `projectProjectionCollection.vitest.test.ts`、`useAgentInteractions.vitest.test.ts`、`applicationErrorReporting.vitest.test.ts`。证明失败暂停、旧事实保留、范围隔离及明确恢复；不是安装版 App 观察。 |
| TypeScript | **passed** | `node quality/typecheck.ts`：13 个 project、1,188 个 source files。 |
| Catalog 前端生产构建 | **passed** | `node quality/run-test-plan.ts frontend-build --workers 1 --no-report`；run `2026-10-25T04-03-39-466Z-3e7ceb99`，1 个 Definition、3 个检查通过。summary 中 planId 为 full，但实际只选择 frontend-build，不能解释为全套通过。 |
| 扩展错误呈现与契约 | 首轮 **41 passed、2 failed** | 六文件集合：errorReporting、applicationErrorResults、desktop、executionErrorObserver、module-errors、host-task-boundaries。失败详情见下表。 |
| Host task boundary 定向复跑 | **1 passed，8 未选择** | 原断言、原 timeout，仅重跑 `Clippy resolves aliased Tokio starts and JoinSet methods`，无并发 Rust 编译时通过；其余 8 项已在前一轮通过。 |
| OpenSpec strict | **passed** | `openspec validate stabilize-session-failure-recovery --strict`；Current 未修改。 |
| Scenario coverage | **映射生成成功** | `node quality/run-test-plan.ts coverage`：Current 2,313 项；受影响能力 196 项，其中 34 项现有无绑定。本 Change 11 项 Proposed Scenario 单独列在 coverage.md；映射不等于执行通过。 |

Host 探针实际断言了：

- Provider 历史请求保持 pending 时，含项目 Definition 候选的异步历史读取仍能完成真实 Git 目标校验。
- 同一 Completed Turn 可连续回读；关闭 Session owner 后，实际历史命令和完成结果投影保留同一个 20514/errorId；重开后仍读回原 Completed Turn。
- 同一关闭 owner 经四轮生产对账只新增一次诊断；重新注册实际项目 owner 后恢复扫描。
- 另一项目 Authority 关闭时，健康项目的 Definition 回执恢复仍成功；后台只报告关闭项目一次，健康项目预算未关闭。
- 邻近 Budget 测试另外验证最多三次、失败完成后间隔 5 秒/15 秒、耗尽后不再调用操作、250 个后续 Session 不再访问关闭依赖，以及独立工作可成功。

Rust 命令均经已有 `node tooling/build/src/application-build-context.ts run cargo …` 入口准备构建配置。Host 探针显式设置 `SDABLE_TEST_RESOURCES=target/debug` 和 `SDABLE_TEST_NODE`；没有替换正在运行的安装版 App。

## 未通过与未验证范围

| 执行/检查 | 保留的原始结果 | 对本次结论的限制 |
| --- | --- | --- |
| 新真实 Codex ACP/MCP 探针 | **整体 failed**。真实 Agent 按 first、second、recover 各调用一次；AppResponse 编码和实际 MCP stdio 均为 20514、20514、0，前两次 errorId 相同，第三次返回 42。之后资源关闭仍为 ResourceVerification unconfirmed；原两秒命令观察及后来 15 秒 owner 观察均未确认关闭。 | 已证明真实 Agent 收到稳定源错误及显式重开结果；**未证明完整进程关闭与零遗留 owner**。不修改断言、不把 partial JSON 的 incomplete 状态写成通过。只使用合成 ProjectHandle，不等于真实用户项目的 Provider 历史恢复或原生窗口 E2E。 |
| 既有真实 Codex 重启历史测试 | **failed** 于第一轮精确回复断言，实际回复附有 skills-description-warning。 | 第一轮真实 Provider 已执行，后续重启/历史恢复步骤未完成；不改断言消除环境输出。 |
| 完整 Definition-save Host 探针 | 本次历史/错误身份断言已通过，随后 **failed** 于 Definition 保存的 process-use lock，错误 40007。 | 不宣称完整 Definition 保存通过；未扩大调查或修改该进程锁路径。独立历史/恢复探针保留同样相关断言并通过。 |
| module-errors AST 合约 | **failed**：`acceptance_and_worktree.rs` 声明 `get_accept_progress`，目录未登记。 | 已直接核对基线 HEAD 同样存在声明且无登记；本次未修改该命令，不扩大到无关错误目录修复。 |
| 首轮 host-task-boundaries | 一个用例在并发 Rust 编译/锁等待时超过原 5 秒 timeout。 | 按原配置单项复跑已通过；首轮失败仍保留，未修改 timeout。 |
| 全仓 source-size | **failed**：`quality/catalog/definitions.json` 32,260 行超过已登记 32,000 行。 | Catalog 与 HEAD 字节完全一致；没有提高上限或改写无关 Catalog。本次触及的行为源码全部低于 900 行，最高为 SessionController 853 行。 |
| 完整 Core/Host 套件、安装版原生 App、真实用户数据重启恢复 | **未执行** | 不以定向测试、合成 Host 或 MCP 探针替代这些证据。 |

对 ResourceVerification、Definition process-use lock 和既有 Catalog 问题只作了判定相关性所需的检查；没有扩展本次修复范围。原始 panic 的因果链由故障运行日志与真实 Host 历史路径共同定位；关闭句柄不能取得原 unwind payload，因此新诊断只标明 panic 退役，不伪造它与原 panic 的 errorId 关联。

## 本地执行记录

受控合成证据保存在 `.test-results/manual/session-failure-recovery-20261025/`（忽略目录，不作为产品源码提交）：

- `core-error.log`、`host-test-build-final.log` 与六份 `*-final.log` owner 结果。
- `session-failure-recovery-probe-final.log`：最终隔离 Host、失败结果回读与两项目隔离结果。
- `closed-storage-agent-final.log`、`closed-storage-agent.json`，以及 `closed-storage-agent.json.diagnostics-84836-1792901994035522000/`：真实 ACP/MCP 已断言阶段、关闭未确认与实际失败位置。更早两秒观察保留于 `closed-storage-agent-observed.log` 和对应 diagnostics 目录。
- `real-codex-history.log`、`definition-full-probe-tail.log`：未通过的扩大 runtime 检查。
- `openspec-strict.log`、`scenario-coverage.log`、`source-size.log`，以及最终格式与范围检查记录。
- Catalog 构建证据为 `.test-results/runs/2026-10-25T04-03-39-466Z-3e7ceb99/summary.json`。

前端定向回归、TypeScript 和首次扩展集合的原始结果由本次执行输出保留；不凭关联目录、编译发现或测试装配推断执行。工程 commit 只收束本次代码与 Proposed 文档，不改变上述失败和生命周期边界。
