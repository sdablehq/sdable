# Scenario coverage

状态：2026-10-13 已按用户确认的进程内锁与崩溃后原地恢复接通实现。Core/Host 实际进程、前端及独立 CR 的结果见[恢复实施后的阶段验证](verification-resumed.md)；完整验证保留三项范围外失败和原生/真实 Agent 缺口。逐行映射完整不等于 Scenario 已通过，Current Catalog 与历史验证结果不改写。

## 计划与责任

| 计划 | 生产者、消费者与待取得证据 |
| --- | --- |
| C1 | Core 意见存储、Ready/Accept 接纳与原 Rework：非空意见不拦，保存记录及 Candidate 绑定保留，恢复不要求删除意见 |
| H1 | Host 实际资格与命令边界：同一 Project/Change/Revision，真实目标条件，实际执行占用、基础变化提示与原恢复适用性 |
| L1 | Host 存活期间的进程内执行 owner：成功/失败/超时/停止、结束释放及迟到拒绝；Host 崩溃后旧锁不复活、不自动执行，原地恢复按真实结果处理部分完成、回执缺失、未知结果及 A/B 隔离 |
| E1 | 实际 Git/工作区/OpenSpec/存储错误生产者至 Host command response：原身份与原因链、正常 issues、处理失败附加、未知信息与脱敏 |
| U1 | 生产 Board/详情/审阅编辑/错误详情消费：意见不拦、已保存内容可读、同源原因和重试、停止本次验收、迟到结果隔离及稳定布局 |
| N1 | 原生 App 中真实 Agent 形成 Ready，再由明确 Human 操作验证 Accept、失败、停止、超时、Host 崩溃后中断可见与原地恢复；各层结果独立记录，不用 fixture 替代 |

复用既有 Catalog 和最近 owner 的邻近测试；完整 Core/Host/前端构建仍走 Catalog。Agent 不负责续租、维护锁或补填 Host 可派生参数。同一用例可以证明多个相关 Scenario，不机械地为每行创建测试。

## 逐 Scenario 映射

| Capability | Requirement | Scenario | 计划 | 本轮完整产品路径验证 |
| --- | --- | --- | --- | --- |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 保存和恢复多条意见 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 一次性提交与重试 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | Candidate 变化或草稿未处理 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | Agent 回应返工而不修改承诺 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 返工入口打开整体意见 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 未填写意见仍可返工 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 关闭弹窗保留审阅现场 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 有意见时明确接受当前成果 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | Ready 支持精确 Candidate 的批量返工意见 | 失败后恢复验收不要求删除意见 | C1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 同项目多个 Ready 只有实际执行占锁 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 验收成功或普通失败自动释放 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | Human 从验收进度停止执行 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 执行超时停止后释放 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 停止未能确认退出时准确限定影响 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 已停止失败的 Change 不拖住其他验收 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 恢复重新获取锁并保留原进度 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | Host 崩溃后锁消失并保留中断现场 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 写入完成但回执缺失时原地恢复 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 原地恢复无法确认结果时保留现场 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 项目停止不提前撤销活动写入互斥 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 迟到停止不影响新的恢复执行 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收互斥绑定执行生命周期并保持有界 | 停止与最终提交保持确定边界 | L1 + H1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收检查区分已观察的阻断与检查失败 | Git 或工作区检查执行失败 | E1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收检查区分已观察的阻断与检查失败 | OpenSpec 内容不通过与工具失败分开 | E1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收检查区分已观察的阻断与检查失败 | 已观察阻断说明实际问题 | E1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收检查区分已观察的阻断与检查失败 | 检查失败可从当前入口读到详情并重试 | E1 + U1 + N1 | N1 未执行；完整路径未闭环 |
| ready-acceptance | 验收检查区分已观察的阻断与检查失败 | 处理失败保留主错误 | E1 + U1 + N1 | N1 未执行；完整路径未闭环 |

## 返工意见入口收敛（2026-10-14）

“保存和恢复多条意见”“返工入口打开整体意见”“关闭弹窗保留审阅现场”随本次授权更新，历史结果不能证明新增约束。U1 复用 `ready-rework-dialog.spec.ts`，联动 `align-evidence-review-contract` 下的完整阅读用例，验证唯一编辑入口、可选整体意见、旧逐项草稿只读与原样保存/提交、关闭/重开/刷新和失败重试；浏览器已有通过证据，构建受既有类型错误阻断，见 [本轮验证](../align-evidence-review-contract/verification-rework-entry.md)。C1 沿用既有存储与批量提交，不改变持久结构；N1 原生及真实 Agent 单独待验。

## Current 部分推广

2026-10-14 用户明确要求合并 init 并推广 Current。本次把“Ready 按明确触发提供统一验收资格”完整 Requirement（15 Scenario）及其 rename pair 交由 unify-checks-and-status-lists 一并归档；本 Change 其余 3 Requirement / 27 Scenario 保持 active。此归属调整不增加实现或执行证据。 原 15 项映射移交至本次归档的 promotion.md；既有验证及其限制保留。

## 检查清单入口收敛（2026-10-15）

本节仅更新 U1 的本轮消费者验证计划，E1/L1/H1 原生产者与资格、执行和恢复责任不变。既有五项诊断 Scenario 均继续覆盖：Git/工作区失败、OpenSpec issues、真实阻断、失败详情与重试、handling_failed。本轮使用同一生产组件浏览器路径验证它们在新清单的完整呈现，不把这些 fixture 记作真实 Git/Host 生产者或原生证据。

| Capability | Requirement | Scenario | 最小验证 | 当前证据 |
| --- | --- | --- | --- | --- |
| ready-acceptance | 验收检查浮层按入口与作用域提供完整只读清单 | 就近清单替代独立详情入口 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |
| ready-acceptance | 验收检查浮层按入口与作用域提供完整只读清单 | 固定清单支持键盘与持续阅读 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |
| ready-acceptance | 验收检查浮层按入口与作用域提供完整只读清单 | 逐项展开保留完整领域事实 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |
| ready-acceptance | 复制验收检查诊断保留脱敏与结果反馈 | 复制检查诊断沿用脱敏与失败反馈 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |
| ready-acceptance | 验收检查失败可从原清单重试 | 失败重试与恢复在同一清单收束 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |
| ready-acceptance | 验收检查浮层按入口与作用域提供完整只读清单 | 检查清单按作用域隔离阅读状态 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |
| ready-acceptance | 验收检查浮层按入口与作用域提供完整只读清单 | 清单阅读不改变资格或触发验收 | U1 生产组件浏览器回归与旧入口扫描；N1 分层记录 | U1 通过；N1 未执行（见本轮记录） |

验证入口复用 quality/cases/preview/accept-preflight.spec.ts、同责任新场景和共享 CheckList 既有消费者回归；完整前端构建使用 Catalog frontend-build。明确检查 hover/focus/pin/expand/copy 不增加查询，重试只在失败后出现，Accept 点击仍复检。实际命令、结果、独立 CR 以及原生/真实 Agent 缺口由本轮验证记录保存，不覆盖旧阶段结果。

最终实现与实际执行见可固定检查清单验证（内部记录未随公开源码发布）。七项新增 Scenario 的 U1 浏览器检查通过；同一最终 Catalog Run 58 项为 53 passed / 5 既有 failed，前端构建另有四条既有类型错误，均保留失败。独立 CR 已关闭本轮发现；N1、Human Accept 与 Current 未据此成立。


## 诊断条款部分推广（2026-10-15）

用户在工程提交后明确要求“合并并推广”。本次将“验收检查保留来源与可处理诊断”完整 Requirement / 12 Scenario 原文移入 [ready-acceptance Current](../../specs/ready-acceptance/spec.md)，对应 active delta 已移除；本 Change 剩余返工意见及验收互斥 2 Requirement / 22 Scenario 继续 active。上方 2026-10-14 的 3 Requirement / 27 Scenario 是当时快照，后续新增七项并完成本次移交。

本轮只为七项新增清单交互维护精确 Catalog 绑定；原有五项诊断仍保留生产者及完整路径证据缺口。实现阶段失败和未验证层保持原样，详见 [本次推广与集成记录](promotion-pinned-checklist.md)。Current 文档、Git 合并、原生 App、真实 Agent 和 Human Accept 分别记录。
