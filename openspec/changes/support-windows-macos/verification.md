# 首批工程验证

基线为 `dev@2069f98cd`，独立分支 `codex/windows-macos`。本地系统为 Apple Silicon macOS。当前完成 [清单](tasks.md) 的 P01、P02、P03 工程接线。

| 检查 | 实际结果 | 证明范围 |
|---|---|---|
| `pnpm check:architecture` | 通过 | 全仓受检作用域与首批平台规则 |
| `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality quality/cases/scripts/dependency-boundary.vitest.test.ts` | 10 项通过 | 初次新增反例发现带条件的 use 被漏检。修正语法访问器后重跑通过 |
| `pnpm exec tsc -b quality/tsconfig.node.json --pretty false` 和 `pnpm typecheck` | 通过 | 起初 NodeNext 不能解析会话类型依赖，补全 sessionMessage.ts 和 structuredInput.ts 中两处类型导入后缀。无运行时行为改动 |
| `cargo test --locked --offline -p node-runtime-probe -p agent-transport -p process-control -p preview-integration-protocol -p writer-lock` | 15 项通过 | Node 7，传输 4，取消 1，预览协议 1，写锁 2。新建的 4 个 Node 共同用例含注入输出，未在 Windows 启动 npm.cmd |
| `cargo test --locked --offline -p sdable-core --lib openspec::gateway` | 5 项通过 | 原有显式 CLI、隔离搜索路径、工作目录和环境约束 |
| `cargo test --locked --offline -p sdable-core --lib node_runtime` | 22 项通过 | 入口选择、恢复、超时、发现、诊断与版本处理 |
| [CI](../../../.github/workflows/desktop-contracts.yml) 本地演练 | 四组共 10 个共同用例。相同清单通过，删掉一个 Agent 用例后 diff 拒绝并列出差异 | 从 YAML 提取实际收集与比对命令，在临时目录执行。仅替换 Cargo 清单路径。对照清单均来自同一台 Mac，不是 Windows 结果 |
| `openspec validate support-windows-macos --strict` | 通过 | 通过现有本机托管 OpenSpec 入口校验纯工程变更，未修改 Current Spec |

## 未验证范围

本机仅安装 `aarch64-apple-darwin` Rust 目标。未在 Windows 上编译或运行，未创建 PR、触发远端流水线或配置必需检查。尚未验证 Windows Host、真实 Agent、签名安装、升级、文件系统和进程回收，也没有实际运行隔离容器或原生自动化。完整平台支持按 M1–M4 另行验收。
