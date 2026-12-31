# 验证记录

## 候选、定稿及交付

在 dev 工作区执行 8 个测试文件，65 项全部通过。首次共用 Cargo target 的清单测试遇到并行原生测试占锁超时，改用隔离的 Cargo 目录离线重跑通过，未调整用例超时。复现命令如下。

```sh
CARGO_TARGET_DIR="$PWD/.test-results/automate-release-notes/cargo" CARGO_NET_OFFLINE=true node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --maxWorkers=1 quality/cases/scripts/bilingual-changelog.vitest.test.ts quality/cases/scripts/release-please-candidate.vitest.test.ts quality/cases/scripts/release-candidate-cli.vitest.test.ts quality/cases/scripts/release-candidate-plan.vitest.test.ts quality/cases/scripts/release-candidate-git.vitest.test.ts quality/cases/scripts/app-release-draft.vitest.test.ts quality/cases/scripts/release-packaging.vitest.test.ts quality/cases/scripts/release-framework.vitest.test.ts
```

- Release Please 使用项目锁定依赖和模拟仓库，覆盖产品提交过滤、英文分类、同版本刷新、重复生成、人工修订及共享改动补建。
- 候选生成注入模拟双语生成器，核对 PR 预览与提交的 CHANGELOG。覆盖未知、漏用来源、缺译和中文界面英文回退。
- 交付测试使用本地模拟 GitHub 及临时制品，覆盖下载链接、版本比较、内部记录隔离、摘要与重试。生产更新清单检查与当前工作区定稿一致。未调用模型、推送真实候选、签名、公证或发布。

## 静态和规范检查

- `pnpm typecheck`、`pnpm release:check`、`pnpm release:candidate verify --product app` 和 `pnpm release:candidate verify --product connector-catalog` 通过。当前分支验证的版本为 App 0.2.3、目录 0.1.2，保留工作区已有的 Unreleased。
- `OPENSPEC_TELEMETRY=0 node apps/desktop/.runtime/openspec/package/bin/openspec.js validate automate-release-notes --strict --no-interactive` 通过。发布改动 `git diff --check` 通过。
- 额外运行 `node quality/checks/check-quality-boundary.ts`，两处本次未修改的 Rust 测试文件缺少文件级 `#![cfg(test)]`，分别为 `apps/desktop/host/src/commands/application/lifecycle/local_document/chat_image/tests.rs`、`crates/sdable-core/src/session/structured_input/tests.rs`。调用 `quality/config/source-size-inspection.ts` 扫描还报告当前树 7 个及嵌套工作树 34 个超限文件，均不属于本次发布改动。未改写这些文件。
