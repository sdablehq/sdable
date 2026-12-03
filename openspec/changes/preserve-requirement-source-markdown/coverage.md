# 需求 Markdown 验证

| Scenario | 实际验证 |
| --- | --- |
| 按原文阅读规范与多个具名场景 | 打包协议用例 `show retains Requirement and named Scenario Markdown while strict validation uses normative prose` 比较真实 show JSON 与源正文和两个场景。Chromium 用例 `Requirement Content renders source Markdown and groups steps under each Scenario` 在实际 Content 中检查硬换行、嵌套列表、跨场景引用、代码块、场景标题及列表归属，也检查仅存正文的历史场景按顺序分组。 |
| 示例中的场景标题不拆分需求 | 同一组协议及 Chromium 用例检查围栏中的伪标题仍是字面代码；将唯一的 SHALL 移入围栏后，真实 strict 校验拒绝变更。 |

## 运行结果

- `npm_config_offline=true node apps/desktop/scripts/stage-openspec.ts` 从锁定依赖生成桌面运行时。用该运行时读取实际的 show-project-plan-tabs 变更，Requirement 正文与 26 个场景可按序拼回源文件的连续原文。将此次 CLI 输出注入既有 Change 工作区夹具后，Chromium 观察到 6 个正文段落、全部 26 个一致的场景标题，首个标题下为 WHEN、THEN、AND 三个列表项。
- 定向 Vitest 实行打包 CLI 合约 2 项、Chromium 验收页 2 项，全部通过。首次 CLI 多进程用例超出默认 5 秒，采用同文件既有的 30 秒超时后完整复跑通过。
- 现有 Core 测试二进制实际执行了 `official_change_json_projects_requirements_from_multiple_specs`、`definition_command_receipt_preserves_exact_revision_and_requirements`、`draft_partial_revision_preserves_existing_definition_and_requirements_after_reopen`，3 项通过。各自覆盖 JSON 投影、回执序列化、SQLite 重开；样本来自各自测试。
- 本 Change 的 OpenSpec strict 校验通过。`node quality/run-test-plan.ts coverage` 成功生成 Current Catalog，以上表格单独映射本 delta 的两个 Scenario。桌面应用和打包脚本 TypeScript 检查通过。
- 附带的 `tsc -b quality/tsconfig.tests.json` 在其他测试中报告 8 个 TS2353，涉及 DefinitionPlanAnchor 的 slotId 及 ProjectSessionRail、SessionViews、sessionNavigation、unbound-review-history 的 plans 字段，均在本次改动范围外。
- 真实来源的 CLI 到浏览器检查使用夹具传入 Host 响应。未运行原生安装包或启动新的 Agent 会话。已存记录使用其实际保存的内容；本次未对历史证据或数据执行迁移。
