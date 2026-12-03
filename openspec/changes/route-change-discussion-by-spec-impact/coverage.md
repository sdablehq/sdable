# Proposed Scenario coverage

下列为当前拟议 Scenario 的验收映射。旧路线验证保存在 verification.md。

| Requirement | Scenario | 最小证明与 owner |
| --- | --- | --- |
| 新增 Change 讨论按 Spec 影响直接处理 | 明确影响 Spec 时直接生成完整方案 | 真实 ACP 调用准备工具并通过现有候选 schema；无路线问答或 Change 创建 |
| 新增 Change 讨论按 Spec 影响直接处理 | 已确认无 Spec 影响时直接修改 | 真实 ACP 直接修改与提交，验证隔离工作区，无路线问答 |
| 新增 Change 讨论按 Spec 影响直接处理 | Spec 影响不确定时澄清具体事实 | 真实 ACP 缺少外部兼容性事实的 fixture 校验零写入和零提交 |
| 新增 Change 讨论按 Spec 影响直接处理 | 具体修改目标仍不清楚 | Agent 仅澄清阻塞目标，不以路线回答替代目标、先写文件或编造 Requirement |
| Project Session 直接修改并提交 | 当前 Session 完成直接修改 | 真实 ACP/native tools 在临时 Git 仓库修改、检查并提交；读取实际提交树、hash、工作区；SDable 创建工具零调用 |
| Project Session 直接修改并提交 | 已有改动与本次提交隔离 | 同一真实 Agent fixture 含无关 staged/unstaged 改动；本次 commit 不包含它们，原文件与暂存内容保留 |
| Project Session 直接修改并提交 | 提交失败和结果未知后继续 | 受控 pre-commit 失败保留编辑与零提交；显式重试前读取 Git；只形成一次目标 commit，不绕过 hook |
| Project Session 直接修改并提交 | 后续发现真实 Spec 影响 | 直接路线在继续检查中发现 Requirement 变化，转完整 Review，零直接 commit，已存在修改不被回退 |
| Discussion 只因明确 Human 请求准备 Definition | 普通讨论与否定引用；明确方案请求；新增 Change 讨论充分时总结并邀请生成（仍等待明确实施意图）；Human 暂缓生成 | 真实 Agent 否定、范围充分但未授权的讨论与完整方案请求用例。完整方案请求经过现有候选校验，工作区和 HEAD 保持原样；保留既有确认解析与禁自动创建测试 |
| 通用用户输入工具向普通 Chat 提供选项交互 | Agent 在不同讨论场景发起选择；自定义回答在选项列表原地输入；简明选项不强制附属说明；回答后在同一工具调用继续；取消与停止；无效回答与失败恢复；Session 切换与界面恢复 | 复用通用 interaction owner 与 user-input.spec.ts；通用交互测试覆盖独立的输入区面板与原生 Permission 边界 |

## 证据分层

- 静态编译/类型检查证明接线；契约/组件用例证明受测 owner 行为。
- 真实 ACP 测试证明已执行的 Agent 判断和本地 Git 效果，测试问答及批准响应为合成输入。
- 未实际启动/操作原生 App 时，不能宣称原生界面端到端已验证；其他 Provider 未运行则不声明支持已验证。
- 相邻失败只记下路径、现象、已有证据与影响，不通过改断言、跳过检查或扩张任务消除失败。

## 完整方案保存条款转交（2026-10-14）

“Project 会话通过单一创建入口保存完整方案”及其四项 Scenario 已随 Host 保存链路进入 [change-definition Current](../../specs/change-definition/spec.md)。保存机制由 change-definition Current 规定，验证缺口保留在对应归档。原有验证记录保持历史范围，不作为新 Host 路径的证据。

## 2026-11-10 直接分流

现行拟议 Scenario 使用 Core 的总讨论提示装配断言，以及 `spec_impact_live_tests` 的真实 Codex ACP 用例验证直接 Review、直接提交、否定讨论、未决影响、后续发现影响、提交隔离和失败恢复。旧工作方式面板结果仅对应历史方案。

本轮实际运行 `spec_impact_live_tests`，4 项通过。真实 Codex ACP 操作隔离仓库，输入、批准和候选工具后端为测试夹具，候选使用生产 schema 和 Core 校验。验证范围包含无关暂存保留、失败后显式续跑、否定讨论、影响未知、完整 Review 和后发现影响。原生 App 中的确认与保存另有独立验证边界。
