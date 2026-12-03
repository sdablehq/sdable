# 验证记录

日期：2026-10-14。基线：`a24fccdb729f1292dd2aca312a99d27c199d81f9`。Node `24.15.0`，pnpm `11.5.0`，Vitest `5.0.4`。

## 本次结果

| 检查 | 结果 |
| --- | --- |
| `pnpm install --frozen-lockfile` | 通过；完整 13 个工作区安装完成，未重新解析或改写锁文件 |
| `pnpm test:vitest` | 加载新配置，root 指向仓库，未发现测试，按预期退出 `1`；这是空集合语义检查，不是用例通过 |
| `node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --incremental false --pretty false` | 通过；新配置所属工程检查成功 |
| OpenSpec `validate introduce-vitest --strict --json` | 通过；显式无 Spec 行为改动，零 delta 合法 |
| OpenSpec `validate release-verification --type spec --strict --json` | 通过；使用仓库现有锁定的 OpenSpec CLI |
| `node quality/checks/check-quality-boundary.ts` | 通过 |
| 既有 Scenario coverage 投影与 Git 内容身份比较 | Current 1,676 个 Scenario、50 个 Definition；fast 无 missing/stale，full 仍有 50 个 missing、10 个 stale；相关输入与基线相同 |
| package 与锁文件差异审查 | 既有依赖版本、脚本和所有原有锁文件项保留；只新增 Vitest 及其依赖闭包、命令入口 |
| `git diff --check` | 通过 |

## 保留的全仓失败与环境提示

- 第一次 `pnpm typecheck` 因仅安装 quality 筛选范围，缺少 build-tools 包的本地 `esbuild` 链接而提前退出。随后执行完整工作区的 frozen-lockfile 安装，消除了该环境缺失。
- 完整安装后的 `pnpm typecheck` 仍失败：`apps/desktop/src/lib/desktop.test.ts:121`、`:122` 的 `"request"` 不满足 UUID 模板类型，错误均为 `TS2345`。这是前次诊断已记录的既有失败；相关文件、类型配置与既有依赖版本均未修改。本次未改断言、跳过检查或将其记为通过。
- 安装提示 `connectors/codex/dist/index.js` 尚未构建，因此无法建立 `sdable-codex-acp` bin。该入口不参与本次 Vitest 配置启动，不额外构建 Connector。
- `pnpm peers check` 报既有 `i18next@24.2.3` 要求 TypeScript `^5`，仓库固定版本为 `7.0.2`；相关锁文件项未变，不在本次修复范围。
- coverage 的 full 缺口保持原样，未通过重绑、删项或新增虚构 Scenario 消除。

## 证据边界

尚未接入任何 Vitest 测试用例，也未增加 Catalog 适配器或生成新的 Catalog Run。未重跑完整 Core、Host、Playwright、原生 App 或真实 Agent 验收。用例分组、fixtures、mock、Provider 与 Catalog 结果接入由后续统一规划决定。

本次仅为外部开发工具完成的工程基础准备，不表示自托管、Ready、Human Accept、Current 推广、合并或发布。
