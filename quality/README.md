# 测试工程

权威定义由 `catalog/definitions.json` 清单及其引用的不可变分片共同构成，`test-catalog.ts` 只派生 fast/full 和验证依据。`runner/execution.ts` 是 CLI、工作台与外部 Agent/CI 共用的执行入口；`run-store.ts` 持久化事实。Vitest 和 nextest 产生真实叶子结果，构建与工程命令保持步骤粒度。Allure 是可重建投影。

```sh
pnpm quality:setup
pnpm quality:workbench
pnpm test:fast
pnpm test:full --workers 4
pnpm check -- report latest --open
```

`test:fast` 和 `test:full` 是稳定命令入口，分别执行当前可编辑的同名测试集。真实 Host Clippy 检查留在 full，不进入普通 Node project；不另编译人工调用方来重复验证语言规则和私有结构。真实 Agent 场景保留 `agent` 能力、显式环境条件和 Provider 预算，复用原生 Host 入口。`pnpm check` 保留列表、定向选择、coverage 与报告操作。

JS/TS 用例统一使用 `*.vitest.test.ts` / `*.browser.vitest.test.tsx` 与 Vitest 原生 `test`、hooks、`test.extend`。常规项目为源码 owner 的 Node projects、组件 Browser Mode projects 和 `quality-ui` 页面驱动 project；OpenSpec 产品材料和真实 Agent 使用各自明确的 project 输入边界。Playwright 只提供页面驱动和定位器断言，独立 Playwright Test 入口已删除。文件、名称和 project 筛选交给 Vitest，Catalog 不再预收集、合并多个选择或重新调度 test ID。

```sh
pnpm test:vitest --project quality-browser related-change-selection
pnpm test:vitest --project quality-openspec
```

公共浏览器、应用构建和静态服务器由 `globalSetup` 准备与回收，经 `provide/inject` 交付；文件专属构建在 `beforeAll` 准备。用例通过 fixture 消费公共资源，独立 context 和临时数据仍按用例隔离。被测启动、停止、失败和恢复动作保留在用例中，不能作为初始化去重掉。截图写入当前 Run 的资源目录，直接运行时写入 `.test-results/`。旧 Playwright 自动 trace 不再由独立 runner 维护；现有显式截图与 Vitest 结果保留。

在 `quality-browser` 中，用例通过 `vitest-browser-react/pure` 挂载真实组件，在挂载前准备 Host 响应。需要 Application 或 Workspace 状态时使用公共组件 fixture。夹具输入与返回值沿用生产类型。[公共清理](setup/browser-cleanup.ts)先卸载 React，再清理 Tauri mock；[导入规则](eslint.config.mjs)检查绕过公共入口的导入。独立页面由 fixture 为每例创建和关闭 BrowserContext。

审查用例时，核对对应 Scenario、触发条件和用户能观察到的结果。例如验证取消读取时，从界面取消，再让 Host 的旧请求返回，观察界面最终状态。验证退订或换页时，在用例内卸载对应组件。持久写入、原生窗口和真实 Agent 的结论由各自的原生入口验证。

只保留证明当前支持功能的最小用例。历史事故、源码字节、私有结构或语言规则本身不构成保留测试的理由。Rust/libtest、macOS 主线程 Host 和它拥有的外部 Agent/桌面驱动保留原生执行边界；编译、类型检查和构建验证器仍是工程命令。这些边界不授权普通 JS/TS 测试另建运行器。

首版暂缓的 Service / Preview 场景统一登记在 [首版停用范围](deferred/service-preview.ts)。保留的暂缓能力由框架原生排除；旧施工记录与已退役夹具不作为测试库发布输入。暂缓场景不进入 CLI 或工作台运行，也不计入首版覆盖；专属定义在列表标记为 `deferred`，混合套件仍运行其他场景。浏览器夹具目录名不代表产品 Preview 能力。直接运行裸 `cargo test` 会按 Rust 原生规则发现并运行测试；首版执行以 Catalog 驱动的 Nextest 为准。恢复时集中更新停用范围，并以当时的 Current Scenario 和实际运行结果确认覆盖。

工程职责：单元测试默认靠近被测源码；`cases/` 集中集成与端到端用例。Rust 独立测试文件首行使用 `#![cfg(test)]`，owner 的 `#[cfg(test)] mod tests` 声明保留。`fixtures/` 保存测试夹具，`checks/` 保留可复用检查与原生驱动，`config/` 管有限边界与工具策略，`tools/` 安装锁定执行器，`workbench/` 是本地编辑界面，`reporters/` 只读投影结果。正式构建检查与原生测试入口归各自业务或构建 owner；测试专用入口由显式测试 feature 隔离。

操作、前置条件和证明边界见[测试工作台](../docs/public/testing-workbench.md)。本工程不代表 Sdable 已自托管开发或获得 Human Accept。

测试编译发现、执行命令、结果证据和正式产物隔离是四件不同的事：语言约定和 `cfg(test)` 模块声明让单测进入测试构建；Catalog/Runner 绑定并运行具体命令；真实运行回执证明用例结果；生产构建检查确认测试实现与运行时没有进入正式产物。目录位置、编译成功或 Catalog 关联均不等于测试已执行或通过。历史审计字段保持原样，迁移身份不得冻结 owner 源码或测试装配；正常重构不刷新已发布摘要。

Catalog 保存先发布内容摘要命名的分片，再通过一次 CAS 替换清单；保存过程中保留旧分片，保护持有旧清单的读取。首次发布的源码仓库只保留当前清单引用的分片，历史版本由 Git 保存，不将旧分片或失败发布留下的孤立分片作为发布输入，也不另建自动清理机制。Run 自身的冻结定义与执行证据、当前测试实际消费的历史格式样本属于独立数据，不按 Catalog 分片清理。旧整份 JSON 格式不再读取。
