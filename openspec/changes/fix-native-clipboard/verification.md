# 验证记录

验证日期：2026-10-13。实现基于 `89fac25fa54bcc914c2c52598f4ebab2879456e8`，在隔离的 `codex/fix-native-clipboard` 分支执行。本文记录代码修复与工程验证，不代表原生验收、Human Accept、Current 推广、合并或发布。

## 范围

共享 `copyText` 在真实 Tauri 标记下调用官方 `writeText`，浏览器环境保留原浏览器路径。Host 注册插件，`main` 窗口仅授予 `clipboard-manager:allow-write-text`。Tauri 生成的权限 schema 同步更新；schema 列出插件可用权限不等于授予这些权限。

原生写入失败直接进入既有 `reportedOperation`；不增加错误身份、自动重试或第二写入通道。既有诊断序列化、可选诊断文本和 Human 显式重试保持不变。真实网页 Preview worker 的剪贴板权限由其原 owner 负责，本次不涉及。

## 已执行检查

| 检查 | 实际命令或入口 | 结果与证明范围 |
| --- | --- | --- |
| OpenSpec delta | 仓库锁定的 OpenSpec CLI：`validate fix-native-clipboard --type change --strict --no-interactive` | 通过；完整保留原 Requirement 的两个 Scenario 并补充原生窗口 Scenario |
| Current Spec | 同一 CLI：`validate error-reporting --type spec --strict --no-interactive` | 通过；Current 未修改 |
| Scenario coverage | `loadCatalog`、`validateDefinitions`、`validateCatalog`、`buildCoverageMatrix` | 结构诊断为空；1622 个 Current Scenario、49 个 Definition、2 个 Test Set；两个受影响 Current Scenario 均有既有绑定；新增 Proposed Scenario 的逐项映射在 `coverage.md` |
| 共享复制边界 | `node --test apps/desktop/src/lib/clipboard.test.ts` | 3/3 通过：完整长文本、等待 Promise 完成、失败原样传播与报告一次、显式重试、浏览器 fixture IPC 不误路由到原生 |
| 诊断消费者 | 从仓库根执行 `node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/global-error-notifications.spec.ts --grep 'native diagnostic copying\|history stays local' --workers 1`，复用本机已安装 Playwright 浏览器 | 2/2 通过：受控原生 IPC 失败后原诊断完整可选，显式重试完成后才提示成功；浏览器既有恢复路径保留。此证据不是实际操作系统写入 |
| 既有主题消费者 | 从 `apps/desktop` 执行 `node ../../quality/node_modules/@playwright/test/cli.js test --config ../../quality/playwright.config.ts appearance.spec.ts --grep 'storage read recovery, clipboard failure' --workers 1`，复用本机已安装 Playwright 浏览器 | 1/1 通过；浏览器复制失败与恢复保持原行为 |
| 类型与前端构建 | `pnpm check frontend-build --no-report` | Catalog 1/1 通过；其中类型检查覆盖 13 个项目、806 个维护源码；前端产物边界与 chunk 检查通过 |
| 运行资源与 Host 编译 | `node tooling/build/src/application-build-context.ts --env test sequence node apps/desktop/scripts/build-app-runtime.ts --then cargo check --locked --manifest-path apps/desktop/host/Cargo.toml` | 通过；官方插件与主窗口 capability 可编译，Tauri 仍为 2.11.5、runtime-wry 为 2.11.4、Wry 为 0.55.1；第三方声明生成 801 项，缺失文本和运行资源缺口均为 0 |

前端构建的完整本地 Run 证据位于 `.test-results/runs/2026-10-13T05-32-59-248Z-bd1cc52e/`；其冻结源码、依赖、执行日志和汇总独立于正式产物。其他定向检查的结果来自本轮实际执行回执。构建后仅同步 Tauri 生成 schema 与本 Change 的证据记录，没有再修改行为代码。

## 观察到的非阻塞状态

- 主题测试首次从仓库根启动，fixture 因相对路径无法解析而未进入测试；按既有入口改为桌面目录后通过，未改动测试断言或消费者实现。
- Catalog 显示 40 项 `needsMaintenance`；对基线 Catalog 执行同一检查也为 40，本次未扩展调查或修改这些既有维护项。
- Host 编译在未修改源码中报告 Core 1 条、Host 32 条未使用项等警告，编译退出码为 0；本次不处理无关告警。

## 未验证边界

没有重新打包、安装或启动这次修改后的原生 App，因此没有真实主窗口点击、系统剪贴板回读或原生失败恢复证据；受控 IPC 与 Host 编译不能替代该层验证。此次不新增 Agent 工具或 Agent 执行模型，未运行真实 Agent 路径。保留 delta，尚不推广 Current。

此前复制成功、这次 WebView 拒绝的具体触发原因仍未确认。此修改只落实本次授权的原生 `writeText` 通道切换，不宣称已证明那次拒绝的历史根因。

## init 集成验证

2026-10-13，将剪贴板修复提交 `5836279983a7a9108e19dce213dc7789f7a569f0` 集成到目标 `init` 基线 `e19d701b7b9e5c583471edc0f6893d57926e763c`，先在既有隔离工作区的 `codex/merge-native-clipboard-into-init` 分支验证。

- 共有三个重叠文件：主窗口 capability、生成的 capability schema、测试 Catalog。前两者冲突按目标分支窗口行为解决：保留 `allow-set-position`、`allow-set-fullscreen`、`allow-unmaximize` 及其余目标权限，只加入 `clipboard-manager:allow-write-text`；目标已删除的 `allow-center` 不恢复。Catalog 保留双方入口。
- 两侧 36 个非冲突文件与各自原提交字节一致。Host 编译重新生成的 capability schema 与上述权限配置一致，没有引入额外权限。
- `node --test apps/desktop/src/lib/clipboard.test.ts apps/desktop/src/features/projects/projectWindowLayout.test.ts`：27/27 通过。
- 复用上述诊断消费者 Playwright 命令：2/2 通过。
- `pnpm check frontend-build --no-report`：Catalog 1/1 通过，其中类型检查覆盖 13 个项目、812 个维护源码。完整证据：`.test-results/runs/2026-10-13T05-50-34-236Z-17a9e306/`。
- `node tooling/build/src/application-build-context.ts --env test run cargo check --locked --manifest-path apps/desktop/host/Cargo.toml`：通过，日志为 `.test-results/native-clipboard-merge-host.log`；未修改源码中的编译警告保留。
- `fix-native-clipboard` delta、`error-reporting` 与 `project-management` Current 的 strict OpenSpec 校验通过。Catalog 结构诊断为空，1632 个 Current Scenario、50 个 Definition、2 个 Test Set；50 项维护提示与目标 `init` 基线完全一致。

集成验证仍不包含重新安装 App、真实原生剪贴板写入、Human Accept 或发布，也不据此推广剪贴板 delta。

### 目标分支并发前进后的补充验证

最终快进前，`init` 前进到 `fdce45c6cec519147f8b72e9f3e82b84bf139add`，纳入已有的 `fix-batch-context-schema` 修复。隔离集成分支继续合入该目标，9 个新增或修改文件与目标提交字节一致，无冲突。

前端、窗口实现、相关测试、依赖和 Catalog 与上述已验证集成树完全相同，复用 27 项单元测试、2 项诊断交互及 Catalog 前端构建结果；对新增 Host 组合重新执行上述 `cargo check`，退出码为 0，日志为 `.test-results/native-clipboard-merge-latest-init-host.log`。两个 active delta 的 strict 校验和 Catalog 结构校验再次通过。此前记录的原生验收边界仍然成立。
