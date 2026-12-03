# 功能用例的执行生命周期

| 阶段 | 谁负责，放什么 |
| --- | --- |
| 选择项目 | 由 Vitest 项目的 `include`、`exclude` 和 Catalog 选择 Node、Browser Mode、独立页面或打包 App。用例声明阶段只描述输入和行为。 |
| 项目启动 | Browser Mode 的 `globalSetup` 准备 Chromium。页面项目的 `globalSetup` 启动共享浏览器，打包 App 项目再构建并提供实际 App 的地址。需要这些资源的用例从项目读取。 |
| Worker 与文件初始化 | 页面项目用 worker fixture 连接浏览器并准备可复用的 IPC 注入脚本。`quality-browser` 的 `setupFiles` 在每个测试文件注册选择器和公共清理。 |
| 每个用例开始 | 页面 fixture 为每例创建独立 BrowserContext 和 Page。在导航或挂载前准备该例的 Host 响应。组件需要 Application 或 Workspace 状态时使用公共 browser-component fixture。 |
| 执行行为 | 从用户操作或公开入口触发真实组件、订阅、业务逻辑及 Tauri 客户端。只在所属外部边界控制输入、失败和返回时机。例如取消待批准的读取时，从界面取消，再让 Host 的旧读取返回，由生产代码决定如何处理。涉及持久写入、原生窗口或真实 Agent 的结论由对应原生路径验证。 |
| 每个用例结束 | `quality-browser` 先由 `afterEach` 卸载 React，再由 `aroundEach` 的 `finally` 清理 Tauri mock。行为本身涉及退订、迟到结果或换页时，在用例内卸载该次 render，外层容器由创建方释放。独立页面由 fixture 关闭该例的 BrowserContext。 |
| Worker 与项目结束 | Worker fixture 释放浏览器连接。项目的 teardown 关闭所启动的服务，清理临时 App 构建。 |

## 把约束放到能发现错误的位置

- **编译期**。夹具输入与返回值引用生产类型、函数返回类型或已类型化的种子。用类型标注或 `satisfies` 检查对象形状和状态分支。测试代码与夹具由质量包的 TypeScript 项目一起编译。
- **静态规则**。`quality-browser` 用例通过 `vitest-browser-react/pure` 挂载。公共 React 和 Tauri 收尾由 setup 所有。ESLint 的 `no-restricted-imports` 检查直接绕过这些入口的导入。质量包的 typecheck 运行此规则；单独执行可用 `pnpm --filter @sdable/quality lint`。
- **运行结果**。保留能区分现行契约成败的观察，例如最终可见内容、是否提交写入、取消后迟到结果以及失败后的重试。不用断言重复证明类型、源码拼写、私有调用顺序或测试装配本身。
- **审查**。修改用例时说明对应的现行 Scenario、触发条件，以及用户会看见怎样的失败。若更直接的用例已观察同一失败后果，删除重复验证；产品契约变化时在同一变更更新或移除相关用例。

上述公共 React/Tauri 收尾适用于 `quality-browser`。`apps/desktop-browser` 按自身项目配置管理资源，打包 App 与原生 Host 使用各自的入口。
