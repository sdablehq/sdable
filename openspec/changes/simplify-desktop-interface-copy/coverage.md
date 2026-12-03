# 展示差量验证

| Scenario | 已执行验证 |
| --- | --- |
| 浏览入口和表单 | 使用生产模式的浏览器夹具打开新建 Change、常规和外观，确认抽屉只保留表单标签，常规和外观无重复文案，切换英文后仍可操作。 |
| 查看常用 Agent 与工作区准备 | Settings 浏览器用例验证短说明、0 / 3 到 3 / 3 的选择、上限和键盘操作。现有准备编辑器夹具验证可选、工作目录及执行时机说明、保存失败、重试保存和清空。 |
| 在桌面对话输入消息 | 中英文输入名与品牌占位由同一文案结构检查，定向确认操作顺序及刷新测试通过。 |
| 在看板拖动可托付 Change | OrchestrationAdoption 浏览器用例验证允许、拒绝、键盘入口和实际命令回读。 |
| 查看和操作 Change 顶栏 | WorkRoundHeaderControls 浏览器用例验证三枚图标的颜色、尺寸、底色、按钮调用和停止原因隐藏，并覆盖投影异常和过期结果。生产模式浏览器夹具同时确认 16px 实心红色方块与普通色控件的透明底色一致。 |
| 阅读轮次结果或未复核需求 | WorkRoundProgress 浏览器用例保留真实阶段、结论和暂停原因；readable-evidence-review 四条通过，保留未复核结论与独立证据。 |
| 阅读一个或多个来源的运行日志 | 日志浏览器用例验证只有多个来源时出现排序提示，保留 stdout/stderr 分组、暂停续读和读取器错误恢复。 |
| 阅读或调整 Draft 方案 | `change-description-openspec.spec.ts` 检查中英文标题、分支影响与失效提示。 |
| 确认方案或查看方案校验 | 既有方案确认、修订与验收浏览器用例及产品文案契约。 |
| 准备项目配置或查看工具版本 | `project-opening.spec.ts` 核对管理确认中的方案配置；`settings-startup.vitest.test.ts` 核对设置显示品牌和版本、引导仅显示方案工具。 |

最终定向 Vitest 51 条与产品文案契约 2 条通过，TypeScript 检查 12 个项目通过。OpenSpec strict、Current Scenario coverage 矩阵生成、源码行数和 Git 差量格式均通过。当前矩阵生成只证明 Current 映射可读取，Proposed 场景由上表记录。

前次验证中，Catalog 预检引用缺失的 connectors/codex/scripts/build-codex-acp.ts，正式构建未执行。Definition 和输入测试的失败可在未应用本次改动的 HEAD 复现。扩展外观与复核套件 22 条通过、15 条失败，失败涉及错误通知、审批标签、历史数据和执行步骤夹具。浏览器证据使用测试数据，原生桌面和真实 Agent 尚未验收。

本轮新增三处文案的定向 Playwright 3 条、工作区准备编辑器浏览器检查及产品文案契约 2 条通过；TypeScript、OpenSpec strict、Current Scenario coverage 和源码行数复核通过。该次正式构建仍受 Catalog 旧脚本绑定阻塞。

刷新沿用 application-visual-system Current 的「刷新区域状态」。定向 Vitest 50 条通过，托管弹窗用例核对每个刷新按钮仅含一个图标、保留可访问名称和动作。扩展 Playwright 23 条通过；四条确认与错误投影失败均在未带界面改动的冻结基线复现。

Catalog 正式前端构建 `2026-11-12T08-51-04-064Z-7459dc4b` 在隔离源码通过。构建、质量边界和分块检查三步均通过，隔离源码仅包含界面改动与独立 Catalog 修复。

## 方案术语验证

- Playwright 定向七项通过，覆盖 Draft 标题、换分支影响、旧方案提示、接入配置和验收校验。Vitest 定向十项通过，覆盖双语文案、设置与引导的品牌和版本、方案确认入口。
- 桌面前端 TypeScript、两项相关 Change 的 OpenSpec strict、Current coverage 矩阵、三条新增 Scenario 的覆盖映射和源码行数检查通过。
- 扩展验证有五项 Playwright 和二十项浏览器 Vitest 失败，均在本次修改前的 HEAD 复现。Playwright 涉及停止验收夹具缺少导出、修订标题定位和 Preview 页签；Vitest 涉及方案状态轨道、修订操作组和历史结果文案。原生桌面和真实 Agent 未纳入本次验证。
