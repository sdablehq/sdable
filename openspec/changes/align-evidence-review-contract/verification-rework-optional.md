# 返工意见可选一致性验证

日期：2026-10-12。范围仅为 Ready 返工弹窗的空意见提交；Current 未推广。

## 问题与责任边界

用户观察到整体意见标为“可选”，但没有填写时无法提交。归并为一个原因：`ChangeReviewEditor` 将 `hasComments` 同时用于未提交意见提示和返工按钮资格，额外引入 Core 没有要求的非空意见门槛。

已沿 UI 草稿、Host `rework_change_inner`、Core `commit_rework` / `transition` / `submit_review_for_rework` 核对：Core 支持空草稿并记录空意见返工。最小修法是在 UI 将提交按钮的非空意见条件换为草稿读取完成条件，保留 busy、Ready / Candidate 匹配，以及非空草稿对 Accept 的既有约束。无需修改 Host、Core、持久结构或新增状态。

Spec 复用 `ready-acceptance` 的“Ready 支持精确 Candidate 的批量返工意见”，在 active delta 增加“未填写意见仍可返工”，保留 Current 的 4 个 Scenario。

## 执行与结果

| 检查 | 结果 |
| --- | --- |
| 修复前返工组件回归 | 5 项中 3 项失败、2 项通过。空意见、纯空白、读取失败重试后的空意见均明确失败于提交按钮仍禁用；既有失败恢复与仅逐项意见通过。证据：`.test-results/rework-optional-red-confirmed/` |
| 修复后返工组件回归 | 5/5 PASS。空意见不产生额外保存，纯空白走既有保存链，逐项意见保留；打开弹窗不会提交，点击后只调用一次 Rework；加载与读取失败仍禁用，重试读取成功后可提交；既有取消、后台刷新、保存失败与返工失败重试继续通过。证据：`.test-results/rework-optional-green/` |
| Core 意见契约 | `cargo test --locked -p sdable-core --lib authority::review::tests`：2/2 PASS，包含草稿恢复、提交幂等、过期 Candidate / revision 拒绝 |
| Core 无意见返工 | `cargo test --locked -p sdable-core --lib forming_ready_binds_candidate_basis_and_rework_clears_it`：1/1 PASS |
| 标准类型检查 | `node quality/typecheck.ts`：13 projects / 799 maintained sources PASS |
| OpenSpec | `OPENSPEC_TELEMETRY=0 node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-evidence-review-contract --strict --no-interactive`：valid，exit 0 |
| Scenario coverage | active Change 169 个唯一 Scenario，coverage 缺失 0；本 Requirement 的 4 个 Current Scenario 均保留，Current Catalog 对应 4 行均有既有绑定 |

组件测试命令：

```sh
PLAYWRIGHT_BROWSERS_PATH="$HOME/Library/Caches/ms-playwright" node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts --output .test-results/rework-optional-green --reporter line quality/cases/preview/ready-rework-dialog.spec.ts
```

首次执行未能启动浏览器：配置的本地目录没有对应可执行文件，4 项均未进入组件；保留在 `.test-results/rework-optional-before/`。改用已安装的同版本浏览器后，返工旧夹具因订阅接口缺失而构建失败，4 项仍未进入组件；保留在 `.test-results/rework-optional-red/`。本次只将该夹具的源码解析目录及订阅 mock 对齐当前生产导入，删除过时 props，保留生产 `ChangeLifecycleActions` 和 `ChangeReviewEditor`。上述失败未算作产品复现或通过证据。

## 未验证范围

本次为外部开发工具完成的源码修复、浏览器组件 fixture 与 Core 定向验证。未执行完整 Catalog、完整构建、原生 App 或真实 Agent 空意见返工，不代表已安装应用更新、Human Accept、Current 推广或发布。Core 测试输出的两项既有 unused 警告不影响本次结果，未修改无关存储迁移代码。
