# 验证记录

日期：2026-10-25。源码基线：`d2760764b1ab704bcfeb0ac041887d6f7a21c9b3`（init）。
本次采用外部工具和手工治理；Change 仍 Proposed，未推广 Current，未执行 Ready、Human Accept、合并或发布。

## 原生现象与修复边界

实际安装 App 的同次 Host 运行在 2026-10-25 13:44:40 +08:00 记录了 `refresh_agent_models` 的三个失败：ACP 关闭准入拒绝（30530）、Cursor 与 OpenCode 模型目录失败（30121）。原生日志只证明修复前现象。

因果链为：应用退出关闭仍在执行的启动探测 → 有限进程的退出信号或 ACP 关闭拒绝/EOF → 上层把中断当成 Provider 故障 → 目录 Failed 和后台诊断。改动由原资源 owner 产生有类型的中断，发现消费者只将无 handling failure 的该类型结算 Pending；实际关闭和回收仍由原 owner 负责。

恢复复用原 Ensure 和 generation。取消退出、从失败返回以及更新操作返回后补充 Pending；如果返回先于旧代次结算，迟到的中断结算再次通过同一入口尝试恢复。Ready、真实 Failed、配置资格和业务工作不被重新执行。

## 实际执行

### Host 定向回归

通过支持的应用配置入口重新编译了当前工作区 Host 和 Core，再执行：

```sh
node tooling/build/src/application-build-context.ts --env test run \
  cargo test --locked -p sdable-desktop --lib -- \
  commands::agent_model_discovery:: \
  control_plane::process:: \
  control_plane::task_supervisor:: \
  agent_runtime::acp_catalog:: \
  agent_runtime::acp_process:: \
  agent_runtime::acp_transport::readers:: \
  agent_runtime::connection_shutdown_tests:: \
  agents::catalog::metadata::discovery_tests:: \
  agents::catalog::model_catalog::tests:: \
  commands::app_exit:: \
  commands::app_update::tests:: \
  --test-threads=1
```

结果：**140 passed、2 failed、2 ignored**，测试执行 42.45 秒。新增四个普通发现契约用例及后台报告用例全部通过；既有 ACP 准入与初始化写入用例补充的错误传播断言也通过。两个 ignored 为显式 live 用例，随后分别执行。不是完整 Core/Host Catalog 套件，也没有前端改动或前端构建结论。

本机原始日志：`.runtime/exit-model-discovery-9wsqotjv/final-host-tests.log`；存在性或测试发现本身不算执行通过。

### 真实 OpenCode

使用本机安装的 OpenCode 和 Node 显式路径，分别执行两个 ignored 测试：

- `commands::agent_model_discovery::tests::closing_tests::live_provider_model_discovery_exit_settles_pending`：1 passed，0.17 秒。实际模型查询子进程注册后被原 process owner 关闭并回收；生产目录消费者返回 Pending、无故障诊断、无剩余受管进程。
- `agents::catalog::model_catalog::tests::live_provider_model_catalog_observes_current_budget`：1 passed；4,824 ms 读取到 154 个模型。

两次执行使用重新编译的同一 Host 测试可执行文件，设置 `SDABLE_LIVE_AGENT=opencode`、`SDABLE_LIVE_EXECUTABLE`、`SDABLE_LIVE_NODE`，并带 `--ignored --exact --test-threads=1 --nocapture`。它们是独立的真实 Provider 只读查询/进程关闭验证；没有发送 Prompt、没有 Agent Turn，不能替代原生 App 退出或返回界面的端到端证据。日志分别为同一证据目录的 `live-close.log`、`live-catalog.log`。

### Spec、覆盖与基础检查

- `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate settle-agent-discovery-on-exit --strict`：通过。
- `node quality/run-test-plan.ts coverage`：退出码 0；Current 相关 198 行，27 个既有空绑定。六个 Proposed Scenario 使用 [coverage.md](coverage.md) 的真实测试映射，不伪装为 Current 覆盖。
- 本次 20 个 Rust 文件的 `rustfmt --check --edition 2024 --config skip_children=true`、`git diff --check`：通过。最大文件 800 个物理行，未触发 900 行拆分门禁。
- 通过同一应用配置入口执行生产 Host `cargo clippy --locked -p sdable-desktop --lib`：退出码 101。唯一 error 是未修改的 `control_plane/process/effect.rs:62` 调用已禁用的 `tokio::task::block_in_place`；该文件、lint 配置和 crate 入口均与基线一致。未放宽 lint，未扩展修复；完整输出保留在同一证据目录的 `clippy.log`。
- `node quality/checks/check-source-size.ts`：失败；唯一报告为未修改的 `quality/catalog/definitions.json`，32,260 行超过其 32,000 行例外上限。基线内容相同，未放宽门禁。

## 保留的基线失败

在临时隔离目录从上述基线 commit 导出未修改源码，并通过相同构建配置、现有打包资源和实际 Rust 编译重跑两项测试，得到相同失败：

1. ACP 目录发现超时：期望 1 个 handling error，实际 0。该 fixture 未声明 Session close 能力；本次没有改写它的断言或协议能力。
2. 协议管道标志：F_GETFL 期望 1，实际 65537。本次修改的同文件其他用例不改变这段 pipe/flag 行为。

对照日志保存在上述证据目录的 `baseline-tests.log`。这些失败不是本次引入，但意味着相关范围并非全绿；仅记录，不扩展修复。

## 验证过程中的无效或中间结果

- 首次直接运行 Cargo 被 build script 拒绝，缺少应用配置输入；未执行测试。改用上述支持入口后执行。
- 初轮发现用例 6/6 通过；初轮扩展回归 120 passed、2 failed。最终结果以上述重新编译后的 140/2/2 为准。
- 一轮共享 Cargo target 的校验复用了隔离基线的测试产物，新用例未被发现。该轮结果不计入修复后证据；随后刷新编译输入，日志明确重新编译当前工作区 Host/Core，并实际执行新增用例。
- 最终顺序执行保留原断言，没有跳过已知失败。两个 live 用例的默认 ignored 状态不代表未验证，它们的显式执行已单独记录。

## 尚未验证

未重新打包、替换或启动用户安装的原生 App，因此尚无修复后「停留 Projects → 直接退出」和「返回应用」的原生观察。真实 Cursor/Codex 的关闭、真实 ACP Provider 与真实模型 Turn 未执行；对应关闭语义由生产边界和受控真实子进程/ACP fixture 验证。当前 commit 仅收束源码、delta、测试和记录。
