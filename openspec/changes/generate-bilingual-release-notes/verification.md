# 本地验证

- 系统类型检查 `pnpm typecheck` 通过。工作流 YAML 解析通过，确认只在准备步骤引用模型密钥，手动运行限定 main，候选校验只接收非敏感模式与目标提交。
- 九个发布相关测试文件共 71 项通过。测试以模拟 HTTP 响应核对 Chat Completions 请求、来源链接恢复、密钥隔离、超时、限流、拒绝重定向、无效响应与缺失条目。临时 Git 仓库覆盖复用、模型变化、失败时远端候选不变、人工修订及双语检查。使用以下命令复现。

```sh
CARGO_TARGET_DIR="$PWD/.test-results/automate-release-notes/cargo" CARGO_NET_OFFLINE=true node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --maxWorkers=1 quality/cases/scripts/bilingual-changelog.vitest.test.ts quality/cases/scripts/release-please-candidate.vitest.test.ts quality/cases/scripts/release-candidate-cli.vitest.test.ts quality/cases/scripts/release-candidate-plan.vitest.test.ts quality/cases/scripts/release-candidate-git.vitest.test.ts quality/cases/scripts/app-release-draft.vitest.test.ts quality/cases/scripts/release-packaging.vitest.test.ts quality/cases/scripts/release-framework.vitest.test.ts quality/cases/scripts/llm-release-notes.vitest.test.ts
```

- 命令行启用 llm 并清空密钥后，准备命令在访问服务之前拒绝缺失配置。App 与连接器目录的双语校验无需密钥并通过，模拟不存在的基线提交被拒绝。OpenSpec 严格校验和本次改动的 Git 空白检查通过。
- 仓库未配置本次模型服务，未添加密钥、调用真实模型、触发远端工作流或发布。真实服务的模型权限、成本和翻译质量需在维护者选定服务后按接入指南验证。第一阶段记录的无关全仓检查结果见 ../automate-release-notes/verification.md。
