# 合入 init 的集成验证

日期：2026-10-01。本记录只描述本次工程合并和实际验证。

## 合并范围

- 精简实现来自 `5b11dbe3`，保留已经批准的源码指纹、重复 Managed JSON digest、源码形状测试和重复执行入口删除。
- `f1269f22` 合入主分支 `c3e28ce80` 的严格 TypeScript 迁移。所有维护源码继续由统一类型检查覆盖，历史数据与发布兼容性 lock 保持原样。
- 随后纳入主分支 `319763b08` 的官方 CUA SDK 替换。其运行时代码和分发实现完整保留，Catalog 继续指向新的 SDK 暂存测试与 fixture。
- 全部集成工作在隔离的 `codex/simplify-checks` 工作树完成。主工作区原有并行修改由所属工作提交后，才进入本次合并。

## 冲突处理

TypeScript 迁移新增的打包和类型检查代码仍引用已经删除的 `legacy.source`，造成分发测试导入失败。现有 `stage-service-bundle.ts` 导出三个历史解码器文件名，供打包和类型检查共用；文件名表达构建范围，不恢复源码摘要或运行时格式字段。测试证明这三个历史解码器可继续按 JS 打包，新维护的 JS 文件仍被类型检查发现。

首次统一类型检查发现两份测试的三个可空索引诊断，使用主分支现有 `required` 辅助收窄后通过，原断言语义保持不变。首次失败日志 `typecheck.log` 保留。

Catalog 保持 39 个 Definition、1515 个唯一 Scenario 绑定地址，保留主分支新增的 `typecheck` 定义和 CUA SDK 测试命令。已删除的 shape tests 与四类 scanner 没有复活。针对变更步骤的文件存在性审查无缺失。

## 实际验证

本地日志位于 `.test-results/merge-init-20261001/`，不提交测试输出或构建产物。

| 检查 | 结果 | 日志 |
| --- | --- | --- |
| 首轮合并涉及的界面契约、Catalog、Managed JSON、storage formats 与 maintenance | 57/57 通过，无 skipped | merge-contracts.log |
| 首轮严格 TS 与暂存契约 | 8/8 通过，无 skipped | typescript-contracts.log |
| 最终 TS/暂存、Catalog、存储兼容性与分发、Tilt、CUA SDK 及 fixture 九个 Node 测试文件 | 36/36 通过，无 skipped | final-contracts.log |
| `pnpm package:app` | 退出 0；统一 TypeScript 检查覆盖 4 个项目、659 份维护源码；前端生产构建、原生 Release 编译和 App bundle 完成 | final-package-app.log |
| 打包链内正式源码/产物边界与 Tauri bundle 检查 | 通过；实际 bundle 资源和 16 类应用存储格式通过，未出现源码指纹拒绝 | final-package-app.log |
| `openspec validate --all --strict` | 73/73 通过 | final-openspec.log |
| `node quality/run-test-plan.ts coverage`、Catalog schema 与 Scenario 投影 | 退出 0、0 diagnostics；1548 个 Current Scenario，36 个缺失可执行绑定如实保留 | final-coverage.log、final-scenario-summary.json |
| Source size 与 staged diff 检查 | 通过 | final-source-size.log；Git 检查结果 |

最终九个 Node 文件为：

```sh
node --test \
  quality/cases/typescript/typecheck.test.ts \
  quality/cases/typescript/staging.test.ts \
  quality/cases/contracts/test-catalog.test.ts \
  quality/cases/scripts/storage-compatibility.test.ts \
  quality/cases/scripts/storage-distribution.test.ts \
  quality/cases/scripts/tilt-notices.test.ts \
  runtime/preview-tauri/cua-sdk.test.ts \
  scripts/stage-cua-sdk.test.ts \
  quality/fixtures/fake-cua-sdk.test.ts
```

Node 分发检查使用已有 writer-lock helper；包构建在工作树自己的依赖、runtime 和 target 目录执行。最终 App 位于 `target/release/bundle/macos/SDable.app`。表中测试范围有重叠，不相加为独立总数。

## 证据边界

原简化任务中的全量 Core/Host、基线失败、已删除绑定和未处理问题见 [原验证记录](verification.md)。本次没有重跑完整 Host/Bundle/浏览器和 live 验收，原始失败日志继续保留。

主分支 CUA 提交记录的主目录 `.sdable/` 历史源码枚举问题与公开发布许可缺口，继续保留在 [CUA 验证记录](../migrate-cua-native-sdk/verification.md)。本次完整构建来自隔离工作树；主目录仍存在 `.sdable/`，该目录上的构建入口未在本次重新验证。

未启动已安装原生 App、执行真实 Provider/Agent 验收或公开发布。Current 未推广，active Change 未归档。工程合并与 commit 不构成 SDable Run、Ready、Definition 确认或 Human Accept。
