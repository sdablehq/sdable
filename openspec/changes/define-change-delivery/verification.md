# 历史验证记录

以下结果对应引入定稿引用重构之前的版本。新变更按 Definition 确认引用，本文的独立输入和开工取样用例仅作为历史记录。

验证按交付责任组织。一次变更可以从普通文档开始，也可以带入空间的定稿。两种输入都由同一套变更、启动和验收记录承载。

## 本轮结果

在新版分支的开发工作区执行。核心库运行完整单元测试，桌面端和界面按本轮影响范围筛选。

| 范围 | 结果 |
| --- | --- |
| 核心库 | 1,226 项通过，1 项大规模历史数据库性能测量按原设置忽略。覆盖升级、回滚、重启、原稿持有、方案确认、开工取样、角色隔离、托管和验收。 |
| 桌面命令 | 串行复验 140 项通过。覆盖方案提交、启动、复审、托管、验收准备与恢复等。 |
| 界面与契约 | 41 个文件、285 项通过。包含两条入口的同一创建命令、专项阅读、英文与中文投影、草稿授权、对照切换、并发更新与反馈。 |
| 静态检查 | 前端类型、依赖方向、质量源码边界、当前规范版本检查、变更严格校验、关系图引用和差异空白检查通过。 |

桌面命令以四个线程并发测试时，四项验收用例在测试环境注册配置时返回 `Busy`。改用两个线程后两项返回相同错误。串行复验通过。保留原运行时限和断言，仍需单独排查并发下的失败原因。

## 验证范围

- 项目库升级保留旧数据。重开项目后再次提交确认请求返回原变更。修改内容、错用原稿或缺少范围时拒绝错误输入。
- 同一原稿由两项变更分别负责。后续定稿、重新排序、编辑范围和重启不把已有引用切到另一份内容。
- 来源讨论需用户单独授权。按当前变更、实施尝试和角色读取开工时的节选。复核者不能沿用这份授权。
- 预览反馈区区分本候选与上一候选。同一需求的两处偏差可分别记录，统一提交返工。
- 托管在重启后仍遵守人工确认选项。

## 复验示例

在仓库根目录使用项目的测试构建环境。浏览器测试需具备可用的 Chromium。

```sh
cargo test -p sdable-core --lib --locked --offline --quiet -- --test-threads=5
node tooling/build/src/application-build-context.ts --env test run cargo test --locked --offline -p sdable-desktop --lib --quiet -- project_plan_submission change_review rework_review definition_materialization orchestration:: change_execution:: draft_start definition_documents:: evidence_review:: agent_context:: acceptance_preparation acceptance_preflight change_draft:: definition_confirmation:: --test-threads=1
node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --maxWorkers=1 definition orchestrati ReworkReview ready-rework-dialog Experiments.browser Delivery.browser startupChecks.vitest changeCreationDraft.vitest useProjectEntryProjectActions.browser
pnpm typecheck
pnpm check:architecture
node quality/checks/check-quality-boundary.ts
node quality/check-spec-version-free.ts
OPENSPEC_TELEMETRY=0 node apps/desktop/.runtime/openspec/package/bin/openspec.js validate define-change-delivery --strict --no-interactive
git diff --check
```

## 还需要真实联调

真实桌面、Agent 与可运行项目的完整往返需要另行验收。重点观察两项交付采用相同原稿，在第一次就绪后从预览指出两处偏差，第二次就绪后复看原场景。再分别验证修改既有约定和另开方向。

1. 在探索页的尝试中打开定稿，选择「基于定稿新建变更」。给同一原稿分别建立布局和切换两项变更。保存前检查每项需求各自的还原范围。
2. 在普通项目从「新建变更」直接录入描述并用作交付方案。准备一个有已提交文档的项目，读取原文再修改修订建议。核对原文件没有被修改。
3. 从会话提出一份方案。确认后在草稿中允许实施者参考讨论。再讨论一句新的想法，启动实施。核对实施者可以读取这句话，复核者不能读取这段背景，原有需求也没有随之扩大。
4. 选择「合入前等我确认」，打开就绪候选的「对照与反馈」。记录同一需求下的两处问题，保存意见后重开，再统一发回。下一版核对原场景，两处旧意见都不应变成新结论。
5. 「讨论本次约定」和「另开探索」分别打开变更会话草稿与独立会话草稿。两个动作都不应直接发起返工或自动发送消息。

当前的来源讨论是启动时最近可见文字的有限节选，最多 12 条、合计 16 KiB，排除图片、工具数据和推理片段。独立复核使用有界的显式材料，原稿正文合计最多 64 KiB，超出时标明未完整提供。大文件、交互动效和无法重放的场景仍需人工核对。项目文档本轮只读本地 Git 已提交的 Markdown，未接入远程文档写回。
