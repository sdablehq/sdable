# Typed input boundary hardening

日期：2026-10-19。基线：cc9c685dcca9cc60719b10633f7abd8ac1753c28。此批复用 Current error-reporting 及本 Change 的 Internal failure boundaries preserve available causes；只强化已成立传播合约的工程约束，不新增行为差量、持久数据格式或错误分类，不推广 Current。

## 统一问题清单

| 边界 | 现象与证据 | 统一处理 |
| --- | --- | --- |
| 输入适配 | ErrorInput 和 module_failure! 接受隐式 String；已分类错误经 to_string / format! 后可再次进入 capture，原身份已不可恢复。 | 删除 String 的 From 入口；纯文本根因在最近 owner 显式调用 message 工厂；原生错误使用 source / From，已分类错误原样传递。 |
| 输入展示 | ErrorInput 本是原生错误所有权句柄，但 Display 让传播代码直接降为文本。 | 句柄取消 Display；最终展示明确借用 as_error()，不消费或替代结构化对象。ScopedError 保留标准 Error/Display，不能破坏标准原因链。 |
| 遗漏处理 | 独立构造的结构化失败可被无意丢弃。 | 既有输入、分类错误和模块包装使用 must_use；编译契约覆盖直接忽略。 |
| 结果内失败 | 上一批 runtime LogBatch 已改为结构化 CommandError；最外层 Result 检查不能代替字段类型。 | 保持该字段强类型，验证生产者、成功结果内失败和真实消费者，不扫描任意 JSON 字段重新分类。 |

本批编译检查补充同根因入口：Agent 候选失败汇总先生成 Vec<String> 再上报；退休路由解码先抹去已经存在的 ErrorInput；部分正常拒绝适配丢弃验证原因。统一复用 combined / 原对象传播 / OperationRejection 原因承载，不改变选择顺序、拒绝条件或重试行为。其余持久摘要保留配套原诊断。

同一轮调用方复查还发现：Codex App 包发现、OpenCode 元数据解码与 Preview 指示器接收将原生 I/O、JSON 或接收错误先格式化；Startup Test 将 RuntimeStoreError 降为文本；初始化和模型目录将已收到的 JSON-RPC error 对象降为文本。这些入口统一保留已有原生原因，复用 RpcResponseError 的脱敏工厂；不改变发现规则、协议分支、超时、拒绝或恢复条件。

## 复用与取舍

复用 ErrorScope、ErrorInput、ScopedError、module_failure!、CommandError/AppResponse 和 handling_failed。使用 Rust 标准 From 类型约束、Error::source、must_use 和编译拒绝测试，避免自建异常基类或类型推断检查器。Clippy disallowed_methods 按方法定义匹配，不能将 blanket ToString 仅限制为特定错误接收者；因此不全局禁用 ToString，也不将字符串搜索当作类型证明。

纯文本是合法输入，只在明确的 message 工厂创建未分类叶节点；静态文本字面量可直接转成 ErrorInput。该规则防止隐式降级，不承诺阻止故意先抹去类型后再调用显式文本工厂。终端格式化不能改变原对象、原因或发生身份。存量持久化的 summary 字段及其配套 diagnostics 不在本批重塑格式。

参考：[Rust Display](https://doc.rust-lang.org/std/fmt/trait.Display.html)、[must_use](https://doc.rust-lang.org/reference/attributes/diagnostics.html#the-must_use-attribute)、[Clippy disallowed_methods](https://clippy.rust-lang.org/master/index.html#disallowed_methods)。

## 有限实施批次

1. 强化 Core 输入与模块工厂，并以编译器发现必须适配的真实调用方。
2. 逐处区分原生/已分类错误与纯文本根因；终端展示显式借用原生视图，保留同源诊断。
3. 执行编译拒绝、Core/Host 错误契约、实际消费者和真实 Agent 路径，记录成功、失败与未验证边界；独立 commit 收束。

## 验证

所有命令在本任务 worktree 执行，Cargo 使用独立的 `.runtime/observation-cargo-target`、4 个编译 worker 和 test application build context。Host 测试以 `TAURI_CONFIG={"bundle":{"resources":[]}}` 编译，不改变正式打包资源或安装产物。下面是本批实际执行结果，不是 Catalog 全量通过声明。

| 验证 | 实际结果 |
| --- | --- |
| Core 错误契约 `cargo test --locked --offline -p sdable-core --lib error::` | 31 passed；覆盖原生原因、同一 occurrence、模块包装、handling 与运输回读。日志：`.runtime/typed-error-core-tests3.jsonl`。 |
| Core ManagedJson `cargo test --locked --offline -p sdable-core --lib managed_storage::` | 14 passed；新增实际 I/O 来源的 typed validator，覆盖 create/open/read/update 拒绝、无部分发布、修正重试和重新打开。日志：`.runtime/typed-error-managed-tests.jsonl`。 |
| `cargo test --locked --offline -p sdable-core --doc` | 8 个 compile-fail 示例全部 passed；禁止隐式 String 回灌、ErrorInput 直接格式化以及忽略 must_use。日志：`.runtime/typed-error-doc-tests.jsonl`。 |
| Host 编译及 Agent 定向测试 `cargo test --locked --offline -p sdable-desktop --no-default-features --lib agents:: --message-format=json` | 测试目标编译成功；112 passed、1 failed、4 ignored。新增 OpenCode JSON 原因、Codex App I/O/JSON 原因、初始化和模型目录 RPC 原对象/脱敏/重试测试通过。失败见下表。日志：`.runtime/typed-error-agent-producers2.jsonl`。 |
| 同一已编译 Host 测试目标的 owner/consumer 子集 | 106 passed、1 failed、1 ignored。过滤 response、runtime_log、acp_contract、protocol_tests、durable interaction refusal、Definition refusal、native indicator、resource owner、removal、bundle delivery、Agent intent 与 startup。包括 19 个 response 测试、结果内 LogBatch 诊断、存储恢复和拆分后的 11 个 bundle delivery 测试。日志：`.runtime/typed-error-owner-contracts.log`。 |
| 前端与 Native AST 契约，5 个 Vitest 文件 | 37 passed、1 failed；applicationErrorResults、errorReporting、agentToolResult 与 error-projection 文件通过；module-errors 的 String failure 检查执行后在既有 scope inventory 上失败。日志：`.runtime/typed-error-consumer-tests.log`。 |
| Catalog/Runner 的 2 个 Vitest 文件 | 20 passed。既有 Core Catalog definition 新增 process adapter 执行 Rustdoc：cargo-test adapter 会转 nextest，不能代替 doc tests。日志：`.runtime/typed-error-catalog-tests.log`。 |
| OpenSpec strict 与 coverage | `complete-structured-error-propagation` Change 和 Current `error-reporting` strict 均通过；`node quality/run-test-plan.ts coverage` 成功，受影响的 42 个 error-reporting Scenario 均绑定。全库 2050 个 Current Scenario 中仍有 113 个未绑定，不在本批补齐。 |
| 源文件大小、格式和 diff | source-size 检查通过；所有本批 Rust 文件完成 rustfmt，均低于 900 物理行；`git diff --check` 通过。 |
| 最终 Host Clippy | exit 101，3 个既有 `Scope::spawn` 错误，未新增该类错误。日志：`.runtime/typed-error-clippy-final.jsonl`。 |
| 真实 Codex ACP | 已执行，整项 failed；结构化响应阶段通过，关闭及后续 caller departure 证明受限，见下文。 |

### 保留的失败与范围

| 位置 | 证据与影响 | 本批处理 |
| --- | --- | --- |
| `commands/acceptance_preflight/qualification.rs:142,144,150` | Clippy 禁止 `std::thread::Scope::spawn`；文件未被本批修改。 | 保留 3 个错误，不关闭规则，不修无关执行边界。 |
| `commands/acceptance_and_worktree.rs:get_accept_progress` | Native AST 发现 scope 未登记到 ERROR_CODES；调用与错误目录均未在本批改变。 | 保留失败，不为获得绿色结果改目录或断言。 |
| `agents::turn_protocol::messages::tests::rpc_failure_keeps_native_object_and_io_cause_through_response` | RPC 对象/脱敏断言通过；既有 `write_rpc` 的 BrokenPipe 检查在查找 std::io::Error 时得到 None。写入实现、原生 From 适配与此断言未改变；当前 serde_json::Error 的 source 只返回内层 io error 的 source，未暴露 io 节点本身。 | 这是既有第三方原因链暴露问题，不是本批 String 入口移除导致的类型回灌；保留失败，未改写断言或额外修复写入模型。未另做旧 commit 的运行对照。 |
| `agent_runtime::protocol_tests::claude_catalog_discovery_is_transient_and_preserves_capabilities_per_model` | 期待日志 `new\nclose:catalog\n`，实际仅 `new\n`；关闭实现和该断言不在本批改动中。 | 保留失败，未扩展到协议关闭行为调查或修复。未另做旧 commit 的运行对照。 |
| 真实 Codex ACP 关闭 | `90806`，`ACP Session close remains unconfirmed; owner retained`；phase=`childReap`。 | 不将 partial 结果当整项通过，不扩大到关闭生命周期修复。 |

### 真实 Agent 的已证与未证

本批单独执行既有 ignored case `agent_runtime::host_failure_live_tests::codex_host_command_failures_keep_identity_and_settle_after_client_leaves`，使用已安装的 Codex CLI/ACP connector 与隔离临时项目。真实 Agent 仅依次调用 success、error、panic，各一次：

- success code=0；error code=30501；panic code=90801。
- Host 与实际 MCP 运输的 code、errorId 和完整 data 相等；NotFound 与 rawOsError=2 保留。
- 3 次调用没有重放；两个失败在 ACP 中为 Incomplete tool facts。
- 断言后落盘的 receipt 为 `structuredResponsesAsserted`；随后关闭失败，overallStatus=failed、cleanupStatus=failed、callerLeftStatus=notExecuted。
- 关闭失败 errorId：`8f58c864-0ee9-4bf0-95f6-1fffda0dfeef`。原始 receipt、MCP 发现、ACP parts 与 Host 日志位于 `.runtime/typed-error-live-proof.json.diagnostics-92976-1792384664748769000/`。

该执行证明真实错误传递到 Agent，不证明连接关闭、调用方离开后收尾或正式原生 App 的 UI 操作。未执行 Native Cua、Human Accept、Current 推广、合并 init 或发布；完整 Core/Host Catalog 与前端 build 本批未重跑。运行结果尚未登记为 SDable Evidence。

## 文件拆分与工程边界

类型适配使原 bundle delivery 测试文件经 rustfmt 达到 913 行。按安装/发布与卸载/恢复责任，将 5 个卸载测试迁入同一测试 owner 的 `uninstall_tests.rs`；原文件保留 6 个安装/目录/发布测试及共同 fixture。11 个原断言测试全部实际通过。拆分后原文件 607 物理行 / 587 非空行，新文件 310 / 296；未按行数机械切块。

主要代码改动是共同类型约束，以及由编译器发现的实际调用方适配。存储格式、版本、迁移身份与正式产物未改；迁移源码的纯类型适配不刷新历史摘要。

## 提交状态

用户于 2026-10-19 明确授权“允许，仅提交本批并保留失败记录”。已完成实现、定向执行和 staged diff 审查，按此授权仅以独立 commit 收束本批类型强化，并原样保留上述失败及证明限制。该授权不将失败结果改写为通过，不授权额外修复、合并 init、推广 Current、Human Accept 或发布。

## 后续集成授权与基线对照

用户随后明确授权：既有失败与本批无关时，可以保留失败直接合并 init 并推广 Current。最新 init 的独立对照已复现上述两个 Host 测试和 Native AST 的相同失败；此前“未另做旧 commit 运行对照”是本批提交时的记录，现已由这次对照补充。完整结果、目标身份和 Current 推广边界见集成验证。本类型强化落实现有 error-reporting；本 Change 中其他未完成条目仍为 Proposed。
