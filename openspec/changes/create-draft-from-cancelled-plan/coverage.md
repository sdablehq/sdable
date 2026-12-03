# Scenario coverage

| Scenario | 已执行的验证 |
| --- | --- |
| 从 Cancelled 方案新建草稿 | Core 测试 `cancelled_plan_creates_independent_drafts_and_replays_after_reopen_and_source_removal` 验证正文与手工要求、新身份、新时间、空验证依据和来源隔离。两次独立命令返回不同草稿。补充验证：Core 对照实际持久 Draft 与启动依据，Host 使用真实 Git 验证首次生成和关系图。 |
| 新草稿的 Git 材料读取失败 | 补充 Host 验证：首次 Git 读取失败不创建草稿，修复 Git 后可用同一请求成功。 |
| 来源失效时不创建 | 两项 Core 测试覆盖阶段不符、revision 过期、已接纳永久移除和来源已移除，核对拒绝后记录数。 |
| 创建回执重放原草稿 | Core 测试验证同一命令在清理已接纳、来源永久移除及数据库重开后重放原草稿，变更 revision 则拒绝。补充 Host 验证：Git 来源不可读时仍重放原目标与观测提交。Desktop 操作测试验证丢失响应后重新挂载保留原命令身份。 |
| 创建事务失败可重试 | Core 测试在写创建历史时注入 SQL 失败，验证草稿、回执和事件一起回滚，原命令可以重试。 |
| 从 Cancelled 详情打开新草稿 | Desktop 操作测试验证重复提交合并、成功导航回调及切换项目后保持导航。Chromium 点击实际详情动作组件，验证等待期间禁用新建与移除。 |

## 验证范围

- OpenSpec 严格校验通过。Current Scenario coverage 报表已执行，新增 Proposed Scenario 的映射和结果见上表。
- Core 创建仓库 13 项通过，Desktop 定向测试 25 项通过，Chromium 详情动作测试 2 项通过。Desktop Host 编译、TypeScript、源码大小及新增命令的注册和参数一致性检查通过。
- 全仓原生命令一致性检查仍报告七个未调用的既有注册。新增命令通过独立核对。原生应用窗口未执行端到端点击。此操作是 Human 专用路径，不派发 Agent，验证未调用真实 Provider。
- 通过外部工程流程完成，不构成 Sdable 内部 Definition 确认、Human Accept 或发布。

本次 Git 初始化修复：Core 创建仓库定向测试 13/13 通过，实际读回启动依据；Host 定向测试 `cancelled_plan_uses_fresh_git_basis_and_replays_without_reading_git` 1/1 通过，使用临时 Git 仓库和项目数据库，覆盖首次读取失败、同命令重试、关系图材料和 Git 不可读时重放。单个 active Change 严格校验、Current Scenario coverage 报表和源码规模检查通过。未运行原生窗口或 Provider。
