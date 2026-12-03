# Verification

日期：2026-10-09。基线 init `62f9328b7b7dc06432480ff7d60c8f9c2f9a62bc`；施工位于独立 `codex/service-selection-snapshots` worktree。记录只覆盖本次工程交付，不代表 Current 推广、Native/真实 Agent 验证、Human Accept 或发布。Spec 与实现由外部开发流程完成，未声明自托管。

## 已执行的检查

| 命令或入口 | 实际结果 |
| --- | --- |
| OpenSpec `validate <change> --strict` | 新 Change 与 retain-runtime-configuration-visibility、clarify-preview-runtime-configuration、align-evidence-review-contract 四项均通过；使用已准备的 runtime，未新安装 |
| Catalog `validateCatalog({catalog:loadCatalog().catalog})` | 1565 Current Scenarios、44 definitions、2 sets；结构通过，needsMaintenance 36；原 init 同一检查完全相同 |
| `cargo test -p sdable-core runtime::preview_configuration --lib` | 最终 CR 后 6 passed；编译约 57.6s，覆盖新快照切换及 selection revision 回归 |
| `cargo test -p sdable-core change_runtime_state:: --lib` | 3 passed，约 0.55s；覆盖新增权限与既有 cleanup 拒绝 |
| `node quality/typecheck.ts` | 最终通过：13 projects、779 maintained sources；两个受影响 fixture 补齐 editRuntimeSelection 后重跑 |
| `node --test quality/cases/contracts/change-detail-presentation.test.ts quality/cases/contracts/chat-capability-views.test.ts` | 21 passed |
| `PLAYWRIGHT_BROWSERS_PATH=<existing-cache> node quality/node_modules/@playwright/test/cli.js test quality/cases/preview/runtime-configuration.spec.ts --workers=1` | 13 passed，约 7.5s；真实组件浏览器 fixture |
| `node quality/checks/check-source-size.ts` | 通过；默认 1000 行门禁、3 项既有声明式例外；CR 最终生产代码冻结后再次通过 |
| `node --test quality/cases/contracts/source-size-policy.test.ts` | 5 passed |
| `git diff --check` | 通过 |
| `node tooling/build/src/application-build-context.ts run cargo check -p sdable-desktop --lib --no-default-features` | 最终检查受环境阻塞，退出 101：Tauri build.rs 缺少 `../.runtime/notices`；尚未进入 Host 源码编译 |

Core 最终检查复用现有 target；没有运行完整 Core/Host 套件。Host 新增 H1/H2 回归未编译、未执行；本次也未取得 Host lib 编译通过证据。定义、编译发现与执行结果分别记录。

## 保留的失败与环境边界

1. 早期 `cargo test -p sdable-core runtime:: --lib` 为 59 passed、1 ignored，发生在新增回归和 CR 收束之前；不能替代上述最终定向结果。
2. 初次 Host 默认特性 `cargo check -p sdable-desktop --lib` 在依赖 parking_lot_core/dom_query 编译阶段因 `No space left on device` 失败，未到 Host 源码。随后 Core 定向重跑也因磁盘耗尽失败；当时后续 capability 检查尚未执行。只在确认本任务新生成的隔离 target 无 tracked 文件、被忽略且无占用后，删除了该任务自己的临时编译缓存；未清理共享 target 或其他 worktree。后续磁盘容量变化不全部归因于此次小范围清理。
3. Catalog `typecheck`、`source-size` 首次请求在加载阶段缺少 `@sdable/node-operations`，尚未执行检查。接入既有依赖后，Catalog `typecheck` 的冻结阶段又被 `Frozen artifact link escapes selected material: @assistant-ui/react` 拒绝，运行 `2026-10-09T07-26-57-986Z-1067b87b` 为 incomplete，0/1 completed。未放宽 artifact 隔离规则。上述源码级 TypeScript/size 通过只证明对应检查，不能记成 Catalog 产物通过；完整 frontend-build 因同一冻结阻塞未再运行。
4. Playwright 首次缺少默认浏览器可执行文件；使用本机已有缓存后可执行。一次中间结果为 11 passed、1 failed：冲突回退后 checkbox 按既有错误语义保持勾选，`uncheck` 操作自身要求变成未选；改用 click 触发并保留错误与回退断言，最终 13 项通过。
5. 当前会话工具目录没有 SDable 实机连接器。Native App 与真实 Agent 路径未执行，不以源码、fixture 或浏览器结果替代。清理故障、Store 发布故障、真实进程退出与 App 重启等保留为未验证范围，遵循用户有限验证要求。
6. 最终有限 Host 检查先因直接 Cargo 缺少 `SDABLE_APPLICATION_CONFIGURATION_FILE` 在 build.rs 退出；改用仓库现有 build-context 后正确注入 test 配置，但继续因 Tauri 资源 `../.runtime/notices` 不存在退出 101（约一分钟）。两次都没有到 Host 源码检查。遵循有限验证要求，未继续铺设完整运行时材料，也未追加 tests 编译、冷链接或完整 Host 套件。
7. Core 编译保留 storage_compatibility 中两项既有 warning，未扩张修复。

## 独立审查

实施与审查使用独立 Agent 上下文。前端 reviewer 未发现有证据的 P1/P2；后端 CR1（当前目标/历史材料/旧 lease 释放）与 CR2（selection revision）已统一修复并复审关闭。Bundle resolver 的既有验证责任随输入捕获一起保留。完整记录见 [review.md](review.md)。

## 实机检查清单

1. 用已有就绪的 A/B Service，在 Draft 选择 A 并 Approve & Run；检查实际 Preview 为 A，配置区仅展示服务选择，不附加下次生效、本轮摘要和依赖自动启动说明。
2. Running 中取消 A、保存空选择；确认 A 当前仍存在、下次为空；单独 Preview 停止/启动仍使用 A。
3. 明确再次运行；确认旧 A 及依赖已收束，Agent 可以无 Service 执行，实际运行没有 Service。
4. Running 选择 B，再次运行；确认从空选择建立 B 的实际 Preview，并检查新 Agent 上下文对应 B。
5. 在仍有 A Viewer 的情况下切换为 B；检查当前默认连接/捕获针对 B，旧 A Capture 仍可读，关闭旧 A Viewer 能释放原租约。
6. 如需检查交错：启动过程中保存另一选择，确认本次运行保持已采纳输入，稍后读取仍保留新选择供下次使用。
7. 关闭重开界面/应用，分别从运行/Preview 与配置区确认本轮事实和下次选择保留；历史 Capture/Evidence 仍有原归属，取消 Service 不自动通过 Requirement。

故障注入的清理失败、启动失败和 Store 发布失败未取得完整 Host 执行证据，不要求通过破坏真实数据来制造故障。

## 工程收束

提交与合并之前复核 init HEAD、工作区、worktree、祖先关系及 staged diff。仅提交本任务文件；Current 保持未推广，未进行 Accept、push 或发布。最终 Git 身份以交付结果与 init ancestry 为准。


## 2026-10-09 配置文案精简

基线为 init `15ed040e7edd4b11f82484b7b1412735c9117b7a`。本轮按 Human 请求删除下次生效说明、本轮选择摘要及依赖自动启动说明，清理对应中英文词条、样式、摘要专用读取与刷新参数。服务目录、资格、选择读取/保存、权限、revision 冲突和迟到响应隔离继续复用原实现；Core/Host 与本轮 Basis 未修改。

| 执行入口 | 本轮结果 |
| --- | --- |
| `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate configure-services-for-next-run --strict` | 通过 |
| `validateCatalog({catalog:loadCatalog().catalog})` | 1568 Current Scenarios、44 definitions、2 sets；结构通过，既有 `needsMaintenance: 36` 保留 |
| `node quality/typecheck.ts` | 13 projects、785 maintained sources，通过 |
| `PLAYWRIGHT_BROWSERS_PATH=<existing-cache> node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/runtime-configuration.spec.ts --workers=1` | 11 passed，8.0s；删除的 2 项只验证已移除摘要，保留服务交互与失败恢复用例 |
| 上述 Playwright 命令追加 `--grep 'Draft and Running edit the next service selection'` | 补齐 Running 标题等待后，最终修改的 1 项用例重跑通过，1.8s |
| `node quality/checks/check-source-size.ts` | 通过；3 项既有声明式例外 |
| `git diff --check` 与删除入口检索 | 通过；被删除词条、描述/摘要元素及专用刷新参数在产品源码中无残留 |

Catalog 首次调用因只读 sandbox 无法创建 shell heredoc 临时文件，未进入检查；改为不写临时文件的 `node -e` 后通过。定向重跑首次使用带起始锚点的筛选表达式，未匹配任何测试并退出 1；修正筛选后实际执行通过，不将空选择当作通过。

本轮为展示精简，未运行完整 Core/Host 套件、完整 frontend-build、原生 App 或真实 Agent。上文初次实施的结果与未验证范围保留为历史证据；本轮检查不代表 Current 推广、Ready、Human Accept 或发布。
