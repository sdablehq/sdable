# 任务

- [x] 核对 Current、相关 active Change、统一问题清单与最小行为方案。
- [x] 建立 Proposed delta，完整保留被修改 Requirement 的未修改 Scenario。
- [x] 收敛 Host 运行期初始化投影及生产接口，记录实际字段与 owner。
- [x] 将模型目录查询期限调整为 30 秒，保留短探测期限；错误保留来源并区分超时与清理失败。
- [x] 共享 Composer 接通初始化中、失败终态与重新初始化；修正页面空 intent gate。
- [x] 验证同 Agent 在途去重、配置 generation 淘汰、多 Agent 独立性及既有 Session 历史/草稿/绑定。
- [x] 补齐 coverage 的实际测试身份与执行结果；运行 OpenSpec strict、Scenario coverage、聚焦实现测试和必要基础检查。
- [x] 单独记录真实 Agent 与原生 App 验证及未验证范围。
- [x] 审查本任务 staged diff，以独立 commit 收束；不推断 Ready、Accept、Current 或发布。

状态仍 Proposed。用户明确采用一轮独立上下文 CR、发现问题的修复与既有及必要聚焦证据，替代继续长程完整 Catalog。本轮 CR 的唯一 P2 根因组已修复并经独立复核无新增问题；最终专项 UI 10/10 passed，应用与 quality 类型检查通过。正式 frontend-build 在最终三处草稿入口修复前通过，不能声称最终完整构建通过；完整 core 保留 failed/incomplete/cancelled 回执，未整体通过。原生 App 与真实 Provider 失败恢复未验证，不推断 Human Accept 或 Current 推广。详细结果与失败历史见 verification.md（内部记录未随公开源码发布）。
