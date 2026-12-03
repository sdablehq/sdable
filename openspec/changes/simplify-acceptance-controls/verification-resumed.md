# 恢复实施后的阶段验证

日期：2026-10-12 至 2026-10-13。隔离分支：codex/acceptance-controls，工程基线：8fa3922a4，已包含 init=a57e01087。当前实现与独立 CR 已完成；最终 Catalog 和补充契约检查保留三项范围外失败，原生环境仍有缺口。用户审阅这些限制后，明确允许保留限制完成工程提交，并与此前改动一起合入 init；未推广 Current、Human Accept 或发布。

## 早期局部检查（保留原始范围）

| 检查 | 实际结果与边界 |
| --- | --- |
| OpenSpec strict | simplify-acceptance-controls、allow-accept-after-basis-change、align-evidence-review-contract 均 valid=true，issues=[]，exit 0 |
| Scenario 映射 | 本 delta 4 个 Requirement、42 个唯一 Scenario；coverage 42/42，无缺项、重复或额外映射。仅证明映射完整 |
| Core Effect 身份 | authority::effects::tests 2/2 通过，覆盖同 holder 重获后的旧释放/结算拒绝，以及持久重启后旧身份失效、原回执可恢复 |
| Core 活动 writer 查询 | current_writer_query_tracks_release_and_restart_without_replaying_prepared_receipts 1/1 通过，覆盖释放、重启、Prepared 回执保留与不自动重放 |
| Core 意见与恢复 | saved_review 过滤组 3/3 通过，覆盖保存意见、Accept、重启、原 Rework 与最终收口失败后的恢复 |
| 停止与最终提交组件 | control.rs 邻近测试 2/2 通过：已接纳停止/已到期不进入最终提交；提交获准后的停止不改写真实结果。当时尚未接入 Host owner，该早期结果不能作为生产命令已接通的证据；本轮接线后的结果见下文 |
| 前端 Catalog | Run 2026-10-12T15-42-24-975Z-1b51cd01：frontend-build 通过（3 个构建检查）；accept-interaction 33/33 通过；limitations=[] |

Core 使用现有共享 target、CARGO_PROFILE_DEV_DEBUG=0、CARGO_PROFILE_TEST_DEBUG=0、CARGO_INCREMENTAL=0，执行 cargo test --manifest-path crates/sdable-core/Cargo.toml 下的上述三个过滤组。存量 unused import/unused mut 警告保留，未扩张为本任务修复。

control.rs 通过临时 Rust 测试入口引用实际源文件与邻近测试，链接现有 sdable_core 编译产物后执行。初次入口遇到 E0583，增加显式邻近测试路径后 2/2 通过；该结果只证明该组件，未执行完整 Host 套件。

前端通过既有 startRun({ selection: "full", definitionIds: ["frontend-build", "accept-interaction"], workers: 1, report: false }) 执行。冻结工作树为 dirty，revision=8fa3922a4d97d8afc45e060b1545a33cf7937a47，artifactDigest=37372c707143ee81cff2a4522b3e79ea0ccf186d9ca5f84fbdc2d535d486a328。交互测试使用生产 UI 与受控 Host 投影，不能证明真实 Host 命令或原生 Agent 路径。

## 2026-10-13 接线与真实进程验证

本轮按同一 owner 边界归集并收束以下问题：

| 问题与原因 | 实际改动与验证边界 |
| --- | --- |
| 活动投影依赖已取得的 lease，预检阶段不可见，列表投影也未附加执行 owner | 详情和列表均读取 Host 中当前真实执行；操作占用与目标写锁分开。Project Stop All 在清除 Core 状态前先停止这些 owner |
| commandId 可在恢复中复用，迟到停止可能命中后续执行；finished 早于实际释放 | 每次运行使用 Host epoch 与已有序列生成 executionId；停止按该身份匹配。结束须等待工作、进程和 lease 释放，失败保留原 owner 与诊断 |
| Stop 和最终提交缺少共同准入点 | 同一执行控制边界决定先接纳哪一项；已进入最终提交后保留真实结果。停止等待中的持久化重试走现有 blocking 边界，超时只结束等待 |
| 最终提交失败时，失败记录和释放错误被忽略 | 保留原生产者错误，并将结算错误附加为 handling_failed；新增真实 SQL 故障及实际 response 消费验证 |
| macOS 对仅剩僵尸成员的进程组也返回 EPERM，正常退出被误认为无法停止 | 在原进程 owner 中核对组成员真实状态；没有可运行成员才继续 reap，真实权限与读取错误继续传播。直接执行替换路径验证后删除旧守护源码和模块 |

先以最小 C 探针对自身子进程复现：仅剩退出 leader 时 kill(-pgid)=-1/EPERM；仍有活成员时发送成功。核对 [Apple XNU 的组信号实现](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_sig.c) 与 [libproc 成员读取接口](https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.c)。Context7 的 libc 文档未命中该平台语义，改用上述上游源码和本机探针确认。ACP 的 PID/启动时间进程树清理与本次专属组收束拥有不同生命周期，未把它们合并成第二控制面。

| 实际检查 | 结果 |
| --- | --- |
| 初次直接 Host cargo | build.rs 拒绝缺失应用配置，未执行用例；随后改用仓库 application-build-context.ts --env test run 入口 |
| Host acceptance 过滤组 | 编译通过；35 项中 33 通过、2 失败，失败即上述 macOS 普通退出/后台 hook 的 EPERM，原始失败保留 |
| 修复后 process::output 邻近组 | 7/7 通过，包含普通失败、绝对超时、实际停止、A/B writer 释放、后台 hook、观察者丢弃及注册异常回收；原失败断言未削弱 |
| 旧路径扫描 | acceptance_process、sdable-acceptance-owner、parent_liveness 无运行源码残留；公开 stop_all_changes Rust 注册与 TS wrapper 已删除。私有 stop_all_changes_under_fence 仍服务现有 Project Stop；历史错误身份 40128 保留 |
| OpenSpec strict 复核 | 三个相关 Change 均 valid=true、issues=[]、exit 0 |
| 独立 CR | 全新上下文 gpt-6.1-sol 只读审阅 init=a57e01087 至候选 HEAD 与本轮 staged/unstaged/untracked；无 actionable findings。审阅涵盖 owner、释放、停止/最终提交、迟到身份、Project Stop、普通/prepared 回读、投影和意见；不代表测试或原生验收 |
| 完整 Catalog 第一次 | Run 2026-10-13T01-53-52-184Z-aa813922：协调器缺少 cargo-nextest，4 个定义均 incomplete、0ms，未执行用例 |
| 最终 Catalog | 核对现有 nextest 0.9.146 与仓库锁定版本一致后通过 SDABLE_NEXTEST_PATH 冻结输入。Run 2026-10-13T01-57-28-617Z-c80ed8b1，artifactDigest=25cf6c8e275c5a09276573426342c2e819ac6127a263d39b5a6cb8372c39e43b；最终 outcome=failed，逐项结果与失败边界见下文 |

每次总执行预算为 30 分钟，停止等待预算为 10 秒；步骤和 UI 读取不会续期。所有数值都在既有 owner 中定义，无新增配置或心跳机制。Host 整体崩溃仍按已确认 Spec 处理，不承诺残留子进程自动终止。

## 最终验证结果与范围外失败

最终 Catalog 于 2026-10-13T02:18:59.904Z 结束，选择 core、native-parity、frontend-build、accept-interaction 四个现有定义，workers=1。冻结依据仍为上述 dirty 工作树与 artifactDigest；随后仅补写验证记录，未改变已审运行源码。

| 定义或检查 | 实际结果 | 证据边界 |
| --- | --- | --- |
| Core 完整套件 | 773 通过，2 按既有配置跳过 | 不是原生 App 或真实 Agent 证据 |
| Host 完整套件 | 1052 通过，1 失败，68 按既有配置跳过 | 验收预检、普通及 prepared 恢复、停止与最终提交、真实进程收束、最终提交失败结算用例均通过；套件整体失败 |
| core 定义 | failed：1826 passed、70 skipped、1 failed | passed 数含 runtime 准备步骤；Host 失败后该定义的后续步骤未执行，不把它写成完整定义通过 |
| native-parity | 14/14 通过 | 原生命令静态及 Rust 契约，不是原生 App 运行证据 |
| frontend-build | 3/3 通过 | 生产构建、质量边界与 chunk 检查 |
| accept-interaction | 33/33 通过 | 生产 UI 与受控 Host 投影，不替代真实 Host/Agent 闭环 |
| 补充 Node 契约 | 65 项中 63 通过、2 失败 | 手动执行 core 定义原有的 11 个错误传播及响应契约文件，不改变 Catalog 的失败状态 |

补充契约实际命令：

```sh
node --test quality/cases/contracts/module-errors.test.ts quality/cases/contracts/error-projection.test.ts quality/cases/contracts/response-i18n.test.ts quality/cases/contracts/preview-mcp-result.test.ts apps/desktop/src/lib/errorReporting.test.ts apps/desktop/src/lib/applicationErrorResults.test.ts apps/desktop/src/lib/agentToolResult.test.ts apps/desktop/src/actions/executionErrorObserver.test.ts apps/desktop/src/lib/desktop.test.ts apps/desktop/src/lib/lifecycleResult.test.ts apps/desktop/src/actions/projectProjectionCollection.test.ts
```

| 范围外失败 | 原始现象与位置 | 与当前差量的关系 |
| --- | --- | --- |
| Host 工作区补偿 | commands::change_execution::tests::compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence 在 commands/change_execution/tests.rs:74 遇到 ManagedPathOutsideRoot | 与此前记录相同；测试及所属实现相对 init 无差量 |
| 子 Agent 错误展示 | error-projection.test.ts:174 报告 SubagentDelegationConversation.tsx 仍有直接 role="alert" 文本 | 测试与消费者相对 init 无差量；不属于本次验收错误投影修改 |
| Service 错误 scope | module-errors.test.ts:16 报告 service_configuration.rs 的 connect_project_service_dependency 不在 ERROR_CODES | 生产者、检查器与测试相对 init 无差量；本次 catalog 只追加四个验收身份，未删除或重命名已有条目 |

独立 CR 随后对三项失败作最小只读相关性补审：没有新增 actionable findings，三项均保留为范围外验证失败。未调查其根因、修复源码、改写断言或重复运行已知失败。上述失败及原生/真实 Agent 缺口使本轮完整验证未闭环，不能据此声明“无误”。

## 当前边界与未完成项

- 已核对两种同名 WriterLease：authority::WriterLease 用于 Project Effect 身份与围栏，目前生产消费者主要是 Accept/恢复；managed_storage::WriterLease 管存储写入所有权，本次不替换后者。
- Host 项目激活在发布 ActiveProjectData 前调用现有 recover_after_restart；不需要新增锁表、续租或跨进程接管机制。
- UI 子任务 fe9e87857 已整合；执行 owner、列表/详情投影、停止和最终提交接线完成。新增字段仅为运行期 DTO，不改变持久格式，无需新增存储版本。
- 自动审批曾拒绝执行 owner 的替换补丁，理由为影响较大且替换安全性尚未证明；被拒绝的调用未执行。随后用户明确批准隔离源码修改与继续验证，执行 owner 接线已恢复；本轮检查及独立 CR 结果如上，该历史审批拦截已解除。
- 指定模型的三个原子任务恢复曾遇到容量不足，主代理继续实施；未切换模型。后续独立 gpt-6.1-sol CR 已完成，结果如上。
- 2026-10-13 最小环境复核：Connector catalog 仍为 schemaVersion=3、connectors=[]；本地 Registry 的 /-/ping 仍为 ECONNREFUSED。本轮未重复启动已知缺少此前提的原生/真实 Agent 用例，也未擅自修改 Connector 发布链。
- 2026-10-13 已向用户呈现具体候选、三项范围外失败及原生/真实 Agent 缺口，并取得保留这些限制、提交及与此前改动一起合入 init 的明确允许。该允许仅解除本次工程收束的验证阻塞，不授权顺带修复范围外问题，也不改变任何失败或未验证结论。
- 集成前再次确认 init=a57e01087、工作区干净且为候选祖先；当前 75 个有差量的源码、测试和 Catalog 文件与最终 Run 的冻结材料逐字节相同。实际工程提交及快进结果以 Git 历史为准。

此前原生验证及非本任务失败仍以各自历史记录为准，不转写成本轮结果。不据局部通过声明整体完成。
