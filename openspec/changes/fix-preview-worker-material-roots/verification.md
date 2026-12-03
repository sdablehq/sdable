# 验证记录

执行日期：2026-10-13。基线：`d58d9a5af293c048d72289fbe2126bdd1a715563`。所有源文件改动位于独立工作树；工程验证与 App 交付均由外部工具执行，不表示 SDable 自托管、Human Accept、Current 推广或发布。

## 结果

| 检查 | 实际执行与结果 |
| --- | --- |
| OpenSpec | `openspec validate fix-preview-worker-material-roots --strict --json` 通过；相邻 `guard-preview-bundle-uninstall` 与 `encapsulate-tilt-supervision` 严格校验通过 |
| Scenario coverage | `node quality/run-test-plan.ts coverage` 退出 0；本 Proposed 的 6 个 Scenario 与执行入口见 coverage.md，未改 Current Catalog |
| Host 定向回归 | `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --lib -- runtime_log:: preview_provider::tests workspace_tilt:: workspace_worker::tests --nocapture`：59 passed、0 failed、4 ignored |
| 最终游标断言 | 调整测试为实际 Service 日志入口后，`node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --lib runtime_log::cursor_tests -- --nocapture`：2 passed、0 failed |
| 错误结果投影 | `node --experimental-strip-types --test apps/desktop/src/lib/applicationErrorResults.test.ts`：7 passed |
| 工程边界 | quality boundary、source size、`git diff --check` 通过；现有声明式例外保持不变 |
| App 打包 | `pnpm package:app --env test` 成功；前端、Rust release、产品资源边界及 19 个存储格式检查通过 |
| 实际 Tilt / worker | 使用本次 release worker、已安装 Tilt 与 Node，显式执行下述 ignored live 用例：1 passed、0 failed，52.22 秒 |

```sh
SDABLE_TEST_WORKSPACE_WORKER=<本次构建的 target/release/sdable-desktop> \
SDABLE_TEST_TILT_ENTRY=<已安装的 Tilt 可执行文件> \
SDABLE_TEST_NODE=<Node 可执行文件> \
node tooling/build/src/application-build-context.ts --env test run \
  cargo test -p sdable-desktop --lib \
  workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor \
  -- --ignored --nocapture
```

Live 用例使用临时目录与本地源材料 fixture：共享材料根与项目运行根不同，经真实 Tilt 启动 release worker 和 Node 服务，验证启动、停止、再次启动、工作区保留和 supervisor 释放。它不声明签名生产 Bundle、原生 Tauri Preview 或真实 Agent 验证。

本次 App 主可执行文件 SHA-256：`e8a8e7e5c5bcbe38997b183932937784d1eb7c51d4864dc1056c1b12ce959af0`。构建配置保持 test，沿用既有本地 Preview catalog；未将地址切到 production。

## 过程中的失败与收敛

- 首次 Host 编译缺少工作树的 App runtime 资源；通过既有 `build-app-runtime.ts` 准备后继续，未绕过 build.rs 校验。
- 初版将缺失文件空读推广到共享入口，导致诊断历史的既有测试失败（16 passed、1 failed）。随后把新语义收窄到 Service 日志入口，诊断历史继续严格读取。调整后曾出现调用参数遗漏的编译错误，补齐适配后，上表 Host 定向回归包含该历史错误身份与恢复用例并通过；未删除或放宽原断言。
- 现有 Core 与 Host 未使用项警告保留；安装依赖时出现 connector dist 尚未准备的 bin 警告，安装退出 0，本次未改相关实现。
- 补充执行 `codesign --verify --deep --strict` 时，新包与原可运行 App 均报 `code has no resources but signature indicates they must be present`。这是两者共同存在的签名验证限制；本次未修复或重签名，不声明正式签名或公证验证通过。

## 原生与 Agent 范围

修复前曾在原生 App 复现运行页重复 ENOENT，并确认关联 Service 日志尚未生成。用户随后明确要求仅做独立 CR、停止原生界面验证。因此修复后未做原生 UI 验收，未重新执行用户的 Change、未启动真实 Agent，也未修改冻结 Attempt 或手工修正运行数据。完整 Core / Host 套件未运行；4 个独立 live 用例默认 ignored，其中仅本次相关启停用例按上表显式运行。

## 独立代码复核与本地交付

独立 reviewer 只读审查完整差量、新文件、Current 与相邻 active delta，并交叉核对 Host、live 与打包的实际输出，结论为“本次差量未发现需要修复的新增缺陷，可继续提交收束”。复核覆盖共享材料路径、项目资源清理、Service 空读边界、真实错误与诊断历史保留；未进行原生 UI 或真实 Agent 验证。

附带发现：基线已有的 `attempt_runtime_lifecycle.rs` 失败汇总从 `last_error` 重建 Host 返回错误，原 diagnostic 留在 service context。该段本次未改，不阻断修复，也未扩展调查；现有 worker 的错误发布测试不能作为 worker 到 command response 的 errorId 全链一致性证明。

已将同一构建包放到原工作区的 `target/release/bundle/macos/SDable.app`，旧包保留于该工作区 `.runtime/app-backups/20261013-preview-worker-roots/SDable.app`。复制前后比对了 4972 个目录、文件与符号链接条目，并在替换时再次检查新旧可执行文件摘要。当前运行进程未重启，修复在下次启动生效。上一阶段源码仅提交独立分支；后续显式合入记录见下文。

## 显式合入 init 的隔离验证

用户随后明确授权尝试合入 `init`。目标检查时为 `68975b10d909b4757cc5a37cad5139550491b0ca`，原修复为 `d94cde698219308d3107ccf11ad9eada93337617`，共同基线为 `d58d9a5af293c048d72289fbe2126bdd1a715563`。两边工作树干净，目标已前进 7 个提交；复用本任务隔离工作树创建 `codex/merge-preview-worker-roots-into-init`，采用 `--no-ff --no-commit` 试合并。

唯一冲突在 `attempt_runtime_lifecycle.rs`：目标将实际 Preview 启动及进度生产移入 `control_plane::preview::progress`。合并保留该 owner、opaque receiver、ManagedExecution 的消费与任务等待，仅让调用方把 Registry 的共享 Bundle root 传入该 owner，再转发给 Tilt。目标新增的 runtimeRecovery Active 事件保留。没有恢复旧的 command 自建 channel / spawn 路径，也没有改变两个 delta 的语义。

| 检查 | 隔离合并结果 |
| --- | --- |
| 独立合并 CR | 未发现可操作合并缺陷；确认双方相关行为保留。原修复 20 个文件中 18 个与原提交内容相同，另两个为已核对的合并适配；另扩展目标的 progress owner 参数。后续仅补本验证记录 |
| 两个 delta strict | `fix-preview-worker-material-roots`、`govern-execution-progress` 均 valid，0 issues |
| Current coverage | `node quality/run-test-plan.ts coverage` 退出 0；未把 Proposed 映射当作全局执行证明 |
| Host 编译与执行 | 下述定向命令退出 0：67 passed、0 failed、4 ignored；测试编译 2 分 29 秒，实际执行 4.19 秒 |
| 差量与冲突 | staged whitespace 检查通过，未解决冲突为空；两个手动适配文件均低于文件规模触发阈值 |
| quality boundary | 退出 1：`apps/desktop/host/src/lib.rs: product dependency on quality/ is not an allowed assembly point` |
| source size | 退出 1：`Rust behavior source must use semantic modules instead of include!: apps/desktop/host/src/lib.rs:650` |

```sh
node tooling/build/src/application-build-context.ts --env test run \
  cargo test -p sdable-desktop --lib -- \
  runtime_log:: preview_provider::tests workspace_tilt:: workspace_worker::tests \
  control_plane::managed_execution:: control_plane::preview::stopping::tests --nocapture
```

两项工程检查失败来自目标 `init` 已有的编译期测试夹具引用。`lib.rs` 与相关 checker 相对该目标均没有本次差量，独立 reviewer 也确认不属于合并缺陷。按当前独立 CR 的收束要求，保留并报告这些既有结果，不修改夹具、门禁或测试断言，不把失败写成通过。

本阶段只集成源码，不重新打包或替换 App；前文的 App 和 live 证据属于原修复提交，并非此合并结果。未做原生 UI、真实 Agent、完整 Catalog、Current 推广或 Human Accept。主工作区仅在提交前再次确认目标身份及干净状态后 fast-forward，Git 集成不改变上述证据边界。
