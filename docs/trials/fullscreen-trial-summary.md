# 原生全屏试走：公开工程摘要

日期：2026-09-07 至 2026-09-08。本文是历史工程观察的公开摘要，
不是产品行为权威、当前运行状态、完整 Evidence 或验收证明。
内部逐步操作记录、机器路径、会话身份、原始提示词和输出不随源快照分发。

## 目标与权限边界

试走先验证新启动时的原生全屏目标，随后 Human 明确改为进入 Board
自动全屏、返回 Projects 恢复普通窗口。新目标经过独立 Definition 确认；
旧目标的实现或截图不能证明修订后的目标。其他未完成 Change 不属于试走范围。

工程前置修复由外部工具完成。实际产品路径包含原生创建、完整方案确认、
Agent/MCP 保存与回读 Definition，以及受管运行；未实际由产品承载的修复、
材料同步或环境准备不被描述为自托管。

## 可追溯工程观察

| 工程材料 | 验证事实 | 限制 |
| --- | --- | --- |
| `87b0647f7`：可选 proofStandard | Core 324 passed / 1 ignored；Host Definition 12 passed；真实 Agent 保存并回读一个 Requirement 的四项证明标准 | 不代表该 Requirement 已满足 |
| `99d96965d`：流式 Definition 类型检查 | 前端 12 tests passed；避免部分 JSON 的空 token 被投影成数字 | 仅覆盖解析与投影 |
| `c97bcd202`、`381873a5c`：当前 Turn 工具绑定及确认后恢复 | 当前 handler/恢复测试通过；后续原生 Definition 重试保存成功 | 第一笔修复本身未解决 Provider 保留旧工具的问题 |
| `454fea681`：Preview 初始化幂等 | integration 12 passed；实际仓库检查返回 ready 且无纯格式 mutation | 配置检查不等于 Preview 已启动 |
| 后续 Preview 生命周期修复 | 36 Host Preview tests、12 进程/原生窗口 tests、33 Service/catalog contracts 通过；真实资格检查越过旧启动期限，失败后进程与工作区得到清理且原始错误保留 | 工程检查不替代后续实际运行 |
| 原生初始化恢复 | 真实 ACP 下载、测试及连接通过；隔离 Preview 经正常项目入口到达 Board | 登录路径没有单独回放 |
| 原生输入修复 | 复现快捷键修饰状态泄漏；回归验证普通点击不继承修饰键，保留 Unicode 输入和 Human 中断语义 | 新构建仍需对应的新运行观察 |
| Capture 原件提交边界 | 7 项 Host Capture 回归、11 项 Scenario catalog 与严格校验通过；按当前 Attempt、采集基础和摘要校验原件引用 | 旧 Capture 不被追认为当前材料；真实 Agent 回放当时待完成 |

初期启动失败来自 Host/provider 预算不一致、启动进程身份持久化过晚和
失败清理次序；后续还发现隔离应用数据目录缺失及准备期嵌套运行时调用。
这些原因分别在所属 Host/Provider/命令边界处理。局部成功不代表所有
启动、取消或恢复路径已经成立。

## 原生观察与最终限制

受管 Agent 曾观察 Projects 普通窗口、Board 原生全屏、返回 Projects
以及手动退出后的状态，并取得 Capture。后续材料基础变化产生了新的
Provider 进程，因此早先观察没有直接作为新基础的证明。

Ready 请求曾完成查询但返回 continue：图片和原生状态原件没有进入
审查输入，部分新进程场景也缺少证明。该结果不等于 Ready。停止 Service
后 Agent Turn 仍继续的入口差异亦被记录，当时没有宣称已修复。

本记录结束时未形成可交付的完整 Evidence、Candidate、Ready 或 Human
Accept。后来的工程修复、分支集成和通过测试不回溯改变该结论。当前能力
以 Current Spec 为准，未收口目标以 active delta 为准；实际运行状态需
从当次 Core/Host 重新读取。
