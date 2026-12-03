# Scenario coverage

Proposed delta 的交互验证位于 `quality/cases/preview/session-draft-binding.spec.ts`。保留的 Current Scenario 继续使用 Catalog 中原有绑定，由 `quality/cases/contracts/test-catalog.test.ts` 校验其未漂移；绑定登记不等于对应的完整套件已执行。

| Requirement / Scenario | 验证 |
| --- | --- |
| Chat Draft 与 Agent Session 相互独立 / 打开并关闭空白 Chat | 保留 Current Catalog 绑定；本次交互测试补证拖放后未发送没有创建调用，不声称重跑了全部关闭路径 |
| Chat Draft 与 Agent Session 相互独立 / 首条 Human 消息被接纳 | 提交请求的 Subject 与界面一致，接纳后同一 Change 分组 |
| Chat Draft 与 Agent Session 相互独立 / Human 从 Change 内开始新讨论 | 保留 Current Catalog 绑定；chat-governance 的既有入口检查，本次拖放复用同一入口并验证展示和请求 |
| Chat Draft 与 Agent Session 相互独立 / Human 从 Changes 总体入口开始新讨论 | 普通点击不继承 Change 和关联上下文 |
| Chat Draft 与 Agent Session 相互独立 / Human 将 New Session 拖到 Change | 真实指针拖放、空白标题及首次请求的 Subject / trigger / contextChangeIds；the click derived from a drag 覆盖派生 click 延后到达 |
| Chat Draft 与 Agent Session 相互独立 / 已绑定 Draft 首次提交失败后重试 | 拒绝后文字与绑定保留，第二次请求仍为同一 Change |
| Chat Draft 与 Agent Session 相互独立 / 拖放后独立点击 New Session | independent pointer / Enter / Space：展示与请求同步清空绑定 |
| Chat Draft 与 Agent Session 相互独立 / 拖放没有 Change 目标 | dropping outside a Change：没有 Draft/Session，下一次点击正常 |

浏览器运行生产 React 界面与前端 IPC wrapper；Host/Provider 为显式 fixture，不宣称原生或真实 Agent 已验证。结果记录在 verification.md。
