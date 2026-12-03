> 2026-10-15 部分推广记录：“显式运行采纳选择与资源替换保持一致”完整 Requirement（5 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

## 1. 方案与 Spec
- [x] 1.1 核对 Current、active Change、实现和复用边界。
- [x] 1.2 建立本 delta，并对齐冲突中的 Running 只读及空选择恢复条款。
- [x] 1.3 执行严格 OpenSpec 校验。

## 2. 独立施工
- [x] 2.1 Core/Host：选择能力、准入快照、对称空图切换、资源清理与邻近测试。
- [x] 2.2 UI：Running 下次选择、精简配置说明、读取/保存边界及定向浏览器测试。
- [x] 2.3 集成共享类型与调用方，检查旧限制和重复实现残留。

## 3. 独立审查与验证
- [x] 3.1 独立上下文审查后端、并发、失败与恢复边界。
- [x] 3.2 独立上下文审查界面、Spec 与自动检查覆盖，修复确认的问题。
- [x] 3.3 相称自动检查及一次 Native/Agent 可行性检查；保留缺口。

## 4. 收束
- [x] 4.1 更新 coverage/verification 与手动验证步骤；Current 保持未推广。
- [x] 4.2 审查 staged diff、创建任务 commit，并受控合并进 init。

Host lib/test 编译、完整 Catalog/frontend-build 与 Native/真实 Agent 的未验证范围见 verification.md；完成本有限工程交付不代表这些检查通过或 Current 已成立。commit 与 init 合并以实际 Git 结果核对。
