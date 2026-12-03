# 验证记录

## 实施前诊断

- 既有 `dist` 的 chunk 检查实际失败：`desktop-DiiqDvJW.js` 为 510,398 字节，门禁 500,000 字节。
- 当前源码通过 Vite 8.2.0 / Rolldown 1.2.2 的不落盘生产构建输出 `desktop-RVcpfpQ_.js`，510,438 字节、221 个模块。
- 仅增加全局 `maxSize: 400_000` 无效；独立语言包最大 359,804 字节；按仓库根覆盖全部第一方源码最大 216,533 字节、47 个 JS 分包，五个必需分组均存在，未归组第一方模块为零。
- 上述结果仅为构建方案证据；正式实现验证如下。

## 正式实现验证

| 检查 | 实际结果 |
| --- | --- |
| OpenSpec `validate complete-frontend-chunk-coverage --strict --no-interactive` | 通过；工程 Change 使用 `skip_specs: true`，无产品 delta |
| 既有 `control-plane-matrix.test.ts` | 1 passed / 0 failed；四个领域与浅 Project Registry 契约保留 |
| Catalog `frontend-build --workers 1 --no-report` | Run `2026-10-07T07-53-35-002Z-28a1f57b`：1/1 check、3/3 steps passed，exit 0；类型检查为 13 projects / 743 maintained sources，正式产物隔离与原有 chunk 门禁均通过 |
| 真实构建模块图 | 47 个 JS 分包，最大 216,533 字节，总计 2,277,646 字节；355 个第一方模块全部归组，五个必需分组全部存在；不落盘重建 JS 与上述 Catalog 的正式产物逐字节相同 |
| 正式产物空项目启动 | `library-empty` 页面显示 No projects yet；无未捕获异常、无资源加载失败 |
| 正式产物独立导航 smoke | 详情启动、定义/运行切换三轮、1000px 窄窗口、受控读取失败、重试后继续导航全部通过；无未捕获异常、无资源加载失败、无未回答的 fixture 命令 |
| 本次文件 diff 检查 | 通过；只检查本次拥有的配置与工程记录 |

首轮 Catalog 冻结 revision 为 `482c11e8f447fad1bef64f97a039d1f7784ac6fc`，workingTreeDirty=true；材料摘要为 `33c0fb8774bd6dcf00af740c4b095b2063aeb8db3bf82a299f11d6e4b236e6cc`。Run 的 planId=full 是单项选择的容器，不代表执行完整 full 矩阵。完整构建输出与步骤状态保存在 `.test-results/runs/2026-10-07T07-53-35-002Z-28a1f57b/`。

并发提交后在最新材料上重跑相同 Catalog：Run `2026-10-07T08-09-36-774Z-d8aaafba`，冻结 revision `3c7924b3911df9df38983ebd497b9a6b54d95f53`，材料摘要 `8ccbebc0e4922d18b2c1831f2b7b46f7efb7243696412cfb1f3aafebb180fe67`，再次 1/1 check、3/3 steps passed，exit 0。最终产物仍为 47 个 JS 分包、总计 2,277,646 字节，最大 `app-D-DSnSP3.js` 为 216,533 字节；本次两份配置与冻结材料逐字节相同。完整结果位于该 Run 的 `summary.json` 和 `stdout/frontend-build-*.log`。

浏览器与模块图证据位于 `.runtime/frontend-chunk-verification-28a1f57b/`：`module-coverage.json`、`empty-library.json`、`production-navigation.json` 及截图。导航 smoke 复用正式产物和原场景数据，仅在独立浏览器上下文提供七项缺失读取的明确测试值，完整输入保存在 `navigation-fixture-responses.json`，未修改产品或既有 fixture。失败/恢复通过临时拒绝 `get_change_projection` 后恢复读取验证。

同一导航 smoke 在最终 Run 产物上再次全部通过，结果和截图位于 `.runtime/frontend-chunk-verification-d8aaafba/`。可复现脚本为 `.runtime/frontend-chunk-coverage/verify-navigation.mjs`，从仓库根传入 Run ID 执行；使用已有 Playwright Chromium 缓存。本次没有为配置文本新增重复断言或永久测试入口。

## 保留的问题与验证限制

- 全局 Scenario coverage 检查实际返回失败：1,559 个 Current Scenario 中 33 个没有 Test Definition 绑定，分布为 application-settings 5、application-visual-system 16、behavior-catalog 7、principle-management 4、project-management 1。Current Spec 与 Catalog 没有本次改动，本次复用的两个工作区 Scenario 均有既有绑定；不把 scoped 验证写成全局 coverage 已完整。
- 内置 `evidence-long` fixture 的原始页面启动失败，显示 undefined.map、undefined.execution 和不可迭代错误。相同冻结源码上恢复旧分包配置后出现完全相同的三类错误，原基线最大包仍为 510,438 字节；对照保存在 `scenario-baseline-comparison.json`。原 fixture 缺少七个当前读取的响应，原失败没有修复或改写，独立 smoke 的通过不代表原 fixture 已通过。
- 首次浏览器探测分别等待 Board 按钮和空项目页面 heading 超时；前者被上述原 fixture 错误遮挡，后者的空项目页面本来没有 heading。随后读取实际页面并使用对应可见内容进行检查；这些探测不计为通过的测试用例。
- 施工期间全仓 `git diff --check` 报告并发文件 `openspec/changes/bind-codex-connector-to-sdable-release/specs/agent-connection/spec.md:190` 的尾部空行。本次文件检查通过，未修复或纳入该并发改动。
- 分包总量和静态加载关系未减少，未验证启动性能改善。浏览器仅证明前端装配、导航和读取失败恢复，不能替代原生 App 或真实 Agent 证据。

## 边界

原工作区的运行配置可见性、Host task、Connector 与应用配置等并发改动不属于本次提交。历史验证失败不改写。本次不执行原生 App / 真实 Agent 验收、Current 推广、合并或发布。
