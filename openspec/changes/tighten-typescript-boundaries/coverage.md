# Engineering coverage

本 Change 没有新增产品 Scenario；`skip_specs: true` 表示纯工程迁移的空产品差量，不代表关闭验证。Current Scenario 及相关 Proposed 条款仍提供行为不变依据。

| 来源 | Requirement / Scenario 或工程策略 | 执行与证据 |
| --- | --- | --- |
| Current release-verification | Release 验证将行为绑定到执行 / 工程检查没有产品 Scenario | Catalog 的 typecheck 绑定 source-maintainability，不创建类型检查产品 Scenario |
| active build-test-workbench | 测试工程和正式产物有明确边界 / 迁移与产物检查、测试装配保留已发布迁移步骤身份、新增普通单元测试无需登记文件清单 | 保留原用例断言，源码/产物边界检查、冻结源哈希和原生测试发现 |
| source-maintainability | 全量严格检查、生成类型及维护源码覆盖 | pnpm typecheck；quality/cases/typescript/typecheck.test.ts 的成功、隐式 any、遗漏文件、普通 JS 拒绝及嵌套受管 worktree 扫描边界用例 |
| release-artifact | 源码转译与既有分发契约 | quality/cases/typescript/staging.test.ts；现有打包/运行时契约；正式前端与运行资源构建和产物隔离 |
| release-framework；Current managed-component-delivery | Preview Bundle 独立版本与发布／单独发布一个 Preview；active migrate-cua-native-sdk 的 SDK 分发范围 | 既有发布框架检查与测试、SDK 暂存脚本的实际影响分类；静态登记验证不代表发布执行 |
| Current/Proposed 原有行为 | 调用方语义、错误及恢复路径 | 应用、工作台、Runner、runtime、contracts、preview 中既有用例，按实际执行结果记录 |

实际命令、结果及限制见[最终验证记录](verification.md)。Catalog 关联不是执行结果，fixture 与构建不证明真实 Provider、原生桌面或 Human Accept。旁路失败保留在 [发现记录](../../../docs/refactor/typescript-migration-follow-ups.md)，不伪造通过。
