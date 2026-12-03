# 验证记录

日期：2026-09-27。范围为本次工作区实现，不把工程提交等同于 Current 推广、Human Accept 或发布。

## 根因与实际修复

原 Host 常量指向已经不存在的 `Contents/Resources/codex`。本机 `codex-app` 配置仍有效；新安装的 App 清单声明 `bin/codex`，启动脚本和 App 子进程使用同一内核。失败发生在入口解析，早于 ACP 初始化。

修复后通过 macOS 的 `com.openai.codex` 应用登记定位当前 App，在资源树内发现唯一包声明，再执行声明入口。生产 Catalog 已不包含固定 App 安装路径、固定 CLI 包目录或旧二进制路径。全部内置运行时的单次解析与批量观测共用来源分派；自定义 ACP 保留 Human 明确程序。

## 已执行检查

| 检查 | 结果 |
| --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml agents::catalog --no-default-features` | 34 passed，2 个 opt-in live 检查按默认忽略；本次新增的真实安装检查随后单独通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml agents::tests --no-default-features` | 32 passed，涵盖自定义程序、稀疏选择、无效显式选项与 Provider 既有行为 |
| `cargo test --manifest-path src-tauri/Cargo.toml agents::executable_resolution --no-default-features` | 4 passed，1 个无关 Claude live 检查忽略；含 shell 噪声、缺失/失败区分、超时和重试 |
| `cargo test --manifest-path src-tauri/Cargo.toml commands::agent_connection::connection_state_tests --no-default-features` | 1 passed |
| `node --test tests/contracts/test-catalog.test.ts tests/contracts/agent-connection-entry.test.ts tests/contracts/agent-intent-empty-selection.test.ts` | 21 passed |
| bundled OpenSpec `validate discover-agent-runtime-entrypoints --strict --json` | 通过，8 个 Proposed Scenario |
| bundled OpenSpec `validate --specs --strict --json` | 33/33 Current specs 通过；仅有既有长 Requirement 的 INFO 提示 |
| `validateCatalog` 与 `buildCoverageMatrix` | Current 1492 个 Scenario，0 个缺失绑定，其中 agent-connection 49 个；Proposed 映射单列于 coverage.md |
| 源文件规模、发布框架、所改 Rust 文件格式、`git diff --check` | 通过 |

Rust 编译只有现有未使用符号告警，本次未扩大到无关清理。

## 本机真实 Agent 路径

以已安装的官方 codex-acp 1.12.0 的 `dist/index.js` 作为 `SDABLE_CODEX_ACP_CONNECTOR`，执行：

```sh
cargo test --manifest-path src-tauri/Cargo.toml installed_codex_app_connects_through_shared_runtime_resolution --no-default-features -- --ignored --nocapture
```

结果：1 passed，6.24 秒。测试经生产 `executable_for` 与批量观测解析入口，确认二者一致；生产身份探测返回 `codex-cli 0.158.0-alpha.2.1`，随后 `SessionController.prepare` 完成真实 ACP 初始化，观察到连接存活，再释放本次连接。配置值前后一致。未手工向测试注入 Codex 二进制路径，没有发送模型提示或改写 SDable 配置。

## 证据边界

- App 改名、安装目录和包目录移动、入口变化、多个声明、越界与修复后重试由 fixture 证明；真实安装只验证当前这一个 App 版本。
- 所有内置 Agent 的发现分派和既有适配器通过离线回归；其他 Provider 的真实在线连接未在本次逐一重跑。DeepSeek/Pi 仍是 configuration-only。
- 未兼容缺少包声明的旧 App，也不声称任意未来声明或协议变化无需适配。CLI 与 App 的显式来源不自动互换。
- 未重建或替换当前运行中的 SDable 安装包，未执行 installed SDable UI 验收、模型 Turn、Human Accept 或 Current 推广。
- 用户既有的 `.visualizations/agent-intent-graph.html` 保持原状，不纳入本次提交。


## 2026-09-27：探测失败的修复路径

本扩展将连接前运行时发现/身份失败写回既有本机观测，并以 `runtimeUnavailable` 正常结果返回；实际 ACP 与存储/执行器异常仍走原错误通道。UI 消费 Host 的所选来源与修复类型，提供重新探测、完整诊断复制、主动切换已找到来源，活动 Turn 配置锁仍生效。界面状态使用本地化文案，不把内部包路径作为用户必须填写的信息。

### 验证结果

- `cargo test --manifest-path src-tauri/Cargo.toml commands::agent_connection --no-default-features`：15 passed，覆盖原连接分层、所选 App 失效而 CLI 可用、来源修复类型、真实异常与正常不可用结果区分。
- 同一 Cargo 命令的 `commands::agent_availability` filter：7 passed，覆盖核对结果回写、保留其他来源与用户配置、拒绝陈旧观测、修复后新结果发布。
- 同一 Cargo 命令的 `agents::catalog` filter：35 passed、2 ignored；新增空版本失败后修复，保留来源解析与 App 包移动/缺失/歧义回归。
- `installed_codex_app_connects_through_shared_runtime_resolution -- --ignored --nocapture`：1 passed，真实 Codex App `codex-cli 0.158.0-alpha.2.1` 经当前声明入口及已安装的官方 ACP 连接器完成 initialize，结束后释放本测试连接；未发送模型消息或修改用户配置。
- `tsc -b --pretty false`：通过。
- Node 契约：`setup-guide.test.ts`、`agent-connection-entry.test.ts`、`agent-model-discovery.test.ts`、`test-catalog.test.ts`：30 passed。更新启动归属的陈旧断言以验证实际 `StartupPreparation` 边界；未修改启动行为。
- Playwright：`agent-runtime-recovery.spec.ts`、`agent-connection-layers.spec.ts`、`settings-connection-repair.spec.ts`、`agent-connection-notice.spec.ts`：45 passed，中英文覆盖指导、复制完整诊断、探测再次失败后恢复、安装前主动选择可用 CLI、活动 Turn 锁，以及共享 Chat 入口。初次回归发现祖先 `aria-disabled` 阻断 CLI 选择，已移除笼统禁用并保留认证区域与具体操作锁，最终全部通过。已查看中英文截图。
- 严格 OpenSpec delta 校验与 33 个 Current Spec 校验通过；Scenario coverage 1492、未绑定 0，其中 agent-connection 49。新 Proposed 场景映射见 coverage.md。
- 源文件大小、发布目录一致性、限定文件 rustfmt、`git diff --check` 通过。

### 扩展检查的既有失败

`module-errors.test.ts` 与 `error-projection.test.ts` 合计 17 passed、1 failed。失败是全仓错误目录登记检查：`cancel_app_update_confirmation` 和 `restart_after_uncertain_install` 缺少目录项。对 HEAD 与工作区分别扫描原命令签名和各自错误目录，得到完全相同的两个缺项，确认不是本扩展引入。本次 `refresh_agent_availability` 已登记为 30140，全部数字错误码无重复。未绕过或修改该失败测试，未把该组合检查宣称为通过，也未将应用更新行为混入本次提交。

### 证据边界

上述证据证明源码 Host、离线回归、浏览器交互和本机真实 ACP 初始化。浏览器用 Host 契约 fixture，未证明安装版 Tauri 的这条新命令已交付；当前运行的 SDable 未重新打包或替换。未完成完整模型 Turn、安装包验收、Current 推广或 Human Accept。本次工程收束不代表这些生命周期状态。

## 测试工作台整合说明（2026-09-28）

以上命令保留原执行时路径。合入测试工作台后，Node 与浏览器测试位于 `quality/cases/`，Rust 私有测试也由该目录装配；本次新材料的集中结果见 [工作台验证记录](../build-test-workbench/verification.md)，不继承上面的历史通过状态。
