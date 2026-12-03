# 第三批基础契约验证

本批只修复前端桥接 commandId 参数的类型收窄，以及 Host 私有 Accept 编译 fixture 的普通模块装配。默认 UUID 生成、字符串命令身份、请求输入与现有断言保持不变；不增加产品语义，不修改 Current、Scenario 或 scenarioBasis。

## 改动边界

- `apps/desktop/src/lib/desktop.ts`：acceptChange、recoverAccept 的 commandId 显式声明为 string，与 getAcceptProgress 和 Host String 契约一致。
- `apps/desktop/host/src/lib.rs`：用普通 #[path] 模块替换 include!，fixture 继续作为 commands 内 acceptance_and_worktree 的同级模块。
- `quality/fixtures/managed-accept-boundary.rs`：添加专用 cfg 文件 guard，排除普通正式编译。
- `quality/checks/check-quality-boundary.ts`：在既有 compiler fixture 登记内精确登记上述路径、内联模块基目录和专用 guard；未禁用检查或泛化允许 quality 依赖。

## 已执行验证

- `node quality/typecheck.ts`：通过，13 projects、981 maintained sources。
- `pnpm --filter @sdable/quality exec vitest run --config vitest.config.ts --project apps/desktop apps/desktop/src/lib/desktop.vitest.test.ts`：通过，1 file、6 tests；保持非 UUID request 输入与既有断言。
- `node quality/checks/check-source-size.ts`：通过。
- `node quality/checks/check-quality-boundary.ts`：通过。
- `git diff --check`：通过。
- 使用 `resolveApplicationBuildContext`、`buildContextEnvironment` 后执行 `cargo rustc -p sdable-desktop --lib --no-default-features --message-format=json -- --emit=metadata -A dead_code`：普通 Host 库编译通过（exit 0）。
- 同一 Cargo 命令增加 `--cfg sdable_managed_boundary_fixture --cfg sdable_managed_boundary_case="private_accept"`：按预期 exit 101，唯一有身份的错误为 E0603，明确指向 `accept_change_impl`；诊断显示 fixture 从 commands 内普通模块路径加载，成功保留真实同级调用隐私边界。

## 保留的失败与验证限制

- `node quality/checks/check-host-execution-boundaries.ts`：失败于未修改的 forbidden_action_store 外部 fixture，出现 E0432（ActionCommit 导入）、E0603 与 E0308，未进入 managed fixture 检查。不把局部通过描述为完整门禁通过。
- 按同一 runner 的 buildContextEnvironment 和 cargo rustc 参数直接编译 managed positive：失败 E0599，已有 fixture 调用不存在的 ManagedExecution.execute；本批不修复该 API 漂移。
- 初次从根 node_modules 调用 vitest 失败 MODULE_NOT_FOUND；改用其 quality owner 安装执行后通过。
- 本批没有重建已安装 App，也没有新增 native UI、真实 Agent 或 Human Accept 证据。

日志保存在 ignored `.test-results/foundation-types.log`、`foundation-vitest.log`、`foundation-boundaries.log`、`foundation-managed.log` 和 `foundation-targeted.log`。

## 父级最终收束与独立审查

父级的 rustfmt --check 首次指出 cfg 排版、模块声明排序及同文件 use 排版差异；只格式化两个已修改 Rust 文件。fixture 将 all 的两个条件写为两个等价的文件级 cfg，首行复用已有 compiler-fixture guard，外层仍限定 private_accept。没有关闭格式检查或放宽正常产品依赖许可。

在最终文件上，父级再次执行 source-size、quality source boundary 及 `rustfmt --edition 2024 --check --config skip_children=true apps/desktop/host/src/lib.rs quality/fixtures/managed-accept-boundary.rs`，全部 exit 0。父级独立重跑上述两种真实 Cargo 编译：normal exit 0，无错误；private_accept exit 101，唯一有身份错误 E0603，消息为 function accept_change_impl is private。结果见 `.test-results/foundation-parent-targeted.log`；两份原始 Cargo JSONL 分别为 `foundation-parent-normal.jsonl` 和 `foundation-parent-private_accept.jsonl`。

两次全新 gpt-6.1-sol 只读 CR 分别审查施工版本和格式收束后的最终四文件，均无可行动 P1/P2。最终审查确认双 cfg 等价、精确装配登记未泛化放宽、Rust 其余格式变化不影响业务，以及 commandId 沿真实生产调用和回读使用同一字符串身份。独立审查没有冒称执行测试。

完整 Host 门禁的 all-targets 阶段同时记录了 lib test 的 125 个编译错误；这不影响普通 lib 与 private_accept 的定向证明，但完整门禁保持失败。上述证据不证明整个 Host 测试套件通过。
