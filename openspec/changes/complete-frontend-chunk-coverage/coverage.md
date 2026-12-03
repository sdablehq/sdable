# 验证范围

本 Change 不新增产品 Scenario；工程检查继续绑定 Catalog 的 `release-artifact` 策略。Current 与 active delta 的产品含义不变。

| 权威 / 不变量 | 验证 |
| --- | --- |
| release-verification：Release 验证将行为绑定到执行 / 工程检查没有产品 Scenario | 既有 `control-plane`、`frontend-build` 工程绑定；OpenSpec 校验与 Scenario coverage |
| 领域分组保留，全部 JS 不超过 500,000 字节 | Catalog `frontend-build` 的真实生产构建、产物隔离及原有 chunk 检查 |
| 未归组第一方模块也受分组体积目标约束 | 读取真实构建模块图，核对第一方模块所属分包；不以配置文本或文件名代替产物证明 |
| change-workspace-presentation：详情固定四个职责页签并保留历史决定 / 定义和运行逐项查看 | 实际生产分包的详情导航回归 |
| change-workspace-presentation：工作空间共用内容边界与只读阶段层级 / 切换和窄窗口阅读 | 实际生产分包的页面启动、导航及窄窗口检查 |

实际执行结果记录于 [verification.md](verification.md)。浏览器 fixture 只能证明前端装配和交互，不证明原生 App、真实 Agent 或 Host 生命周期；本次不改变它们。
