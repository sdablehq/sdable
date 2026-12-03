# 覆盖依据

本次为工程依赖准备，不迁移或新增测试用例，不新增 Catalog Definition，不修改 Scenario 关联。

| 现有依据 | 本次检查 |
| --- | --- |
| [release-verification Current](../../specs/release-verification/spec.md) / Release 验证将行为绑定到执行 / 工程检查没有产品 Scenario | 采用 `skip_specs: true`；仅验证框架配置与工程边界，不虚构产品 Scenario |
| `source-maintainability` 工程策略 | 新配置纳入既有 `quality/tsconfig.node.json` 并通过检查；全仓旧类型错误如实保留 |
| `catalog-integrity` 工程策略 | Current、Catalog、Runner 与既有测试内容不变；复用既有 Scenario 投影核对原有缺口 |

关联不等于测试执行。框架入口的空集合检查只证明当前未收集测试，不证明任何产品 Scenario 已通过。实际命令和限制见 [verification.md](verification.md)。
