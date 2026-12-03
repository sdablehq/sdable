# Spec 与 active Change 的协调

状态：Proposed。此文件只说明差量归属和集成顺序，不作为第二行为规范。完整产品要求见各自 specs 文件；Current 保持未推广。

## Requirement 归属

| 能力 / Requirement | 当前基线 | 本轮唯一差量 owner |
| --- | --- | --- |
| managed-component-delivery / Preview Bundle 由 Human 明确安装并原子发布 | [Current](../../specs/managed-component-delivery/spec.md) | [本 Change delta](specs/managed-component-delivery/spec.md)，区分发布前失败与发布后退役失败，保留全部原 Scenario |
| managed-component-delivery / Bundle 版本不可用是预期配置状态 | 同上 | 本 Change delta，缺材料不拒绝资源回收 |
| managed-component-delivery / Preview 可用版本由签名 Catalog 决定 | 同上 | 本 Change delta，Registry 的唯一活动引用选择已验证 manifest，来源及签名不另建权威 |
| managed-component-delivery / Bundle 卸载资格由 Host 运行占用投影 | 本 Change 原有 ADDED，尚非 Current | 扩展原 delta，保留四个 Scenario 身份和卸载拒绝语义，删除长期保留所有版本的未来承诺 |
| managed-component-delivery / 升级仅在目标 Bundle 无占用时执行；Preview 安装只有一个活动版本且退役可恢复 | Current 未完整表达 | 本 Change ADDED；升级复用既有占用规则与使用锁，材料事务不拥有停止运行的权限 |
| workspace-runtime / Bundle 持有连续执行上下文；Bundle 运行可对账并保护资源；启动项以整体执行验证；Preview 启动与清理遵循同一进程归属 | [Current](../../specs/workspace-runtime/spec.md) | [本 Change delta](specs/workspace-runtime/spec.md)，完整 MODIFIED；不把 Bundle 的配置和 readiness 解释权转给 Host |
| workspace-runtime / Preview 资源由 Host 登记并独立回收 | Current 未表达脱离可删材料的受管进程回收 | 本 Change ADDED；使用既有运行身份和技术 owner，限于已登记进程组及私有目录，内部资源正常级联关闭 |
| managed-component-delivery / Preview 专属运行能力随 Bundle 交付 | Current 未明确 Web Swift 的按需交付范围 | 本 Change ADDED；基础 App 移除 Web 专用 Swift，Web Bundle 包含自己的运行器 |
| preview-runtime / Bundle 缺失不剥夺 Preview 资源管理 | [Current](../../specs/preview-runtime/spec.md) 的统一入口仍适用 | [本 Change ADDED](specs/preview-runtime/spec.md)，补充可用操作及失败投影 |
| service-configuration / Bundle 配置按修订冻结 | [Current](../../specs/service-configuration/spec.md) | [clarify-preview-runtime-configuration delta](../clarify-preview-runtime-configuration/specs/service-configuration/spec.md)，本轮同步改写升级触发条件与资源完成者，保留已有 Scenario；本目录不复制该 Requirement |

## 关联 active Change

| Change | 衔接 | 不扩展的范围 |
| --- | --- | --- |
| clarify-preview-runtime-configuration | 同一 Attempt 内只有整组停止后才重建 Basis；普通编辑只提示，升级只在无占用时允许，用户通过原入口停止；新包拒绝配置时不启动 | Principle 顺序与语义预检的既有修复不动；原验证仅证明原语义 |
| encapsulate-tilt-supervision | Attempt 监督模块聚合 Host 资源 owner；整组停止、generation、Project runtime 根与内部记录封装直接复用 | 不为缺包另写一个 Tilt 管理器，不把完整监督重构宣称已落地 |
| unify-managed-process-execution | 复用真实 Child 所有权、EOF/SIGTERM 和操作关闭策略；同步限定 Preview 第三方后代的正常级联关闭范围 | 不开展全部 Git、Agent、日志调度迁移；正常应用退出不会因缺包自动强杀，也不扩张其他领域的回收豁免 |
| deliver-managed-components | 共用签名、完整性和原子安装责任。通用“被引用不可卸载”仍适用；Preview 升级复用同一占用规则，有占用禁用并拒绝，不代为停止 | 不把 Preview 单版本政策扩大到全部组件；Web 专属 Swift 只随 Web Bundle 交付 |
| render-service-configuration-schemas | 保留 Bundle 的不透明配置 / Schema 权威与 Host 表单渲染，重新启动使用当前包验证 | 不重写编辑器协议、表单或旧格式兼容政策 |
| consolidate-storage-and-unify-upgrades / remove-source-fingerprint-gates | 资源记录及安装记录转换复用所属维护和相邻版本链，依据实际来源与格式恢复 | 不执行版本纯化、删除历史数据或新增源码摘要门禁 |

## Current 推广和执行边界

本轮先修改 Proposed 再施工，Current 暂不推广。实施范围是通用受管进程、运行目录、级联退出及 Web 运行器按需交付；安装事务、配置冻结和其他执行领域不借此扩大范围。完成代码或测试不替代剩余原生与 Agent 验收。

本 Change 原 2026-09-30 卸载保护的验证记录保留历史含义，不能证明新的单版本升级、缺包恢复或存储转换。原 tasks 的完成项不被刷新为新增范围已完成。

实施顺序以主 [tasks.md](tasks.md) 为准。任何相关 Change 先行合并时，后续开工必须重新比较 Current 和 active delta，移除已收口的重叠内容并保留 Scenario 身份，不以源码已合并代替 Current 推广。
