# 与最新 init 的整合审查

日期：2026-10-08。输入为当前分支 16f40ecd8c645bd1d41278bd4d07d3c4cc5e3c57 与 init 7120f087f624eee48250640fda3654be37cf9c2e，共同基线 77e22b08587291fc5375d129c320cf7592225636。用户授权在当前隔离分支整合并检查语义冲突，未授权将结果合回 init。

## 有边界的问题清单与语义判断

| 路径与触发 | 两侧语义 | 处理与证明 |
| --- | --- | --- |
| quality/catalog/repository.ts 同一校验段发生文本冲突 | init 允许 Node 直接调用已声明的 Playwright CLI；本分支要求可识别源码输入真实存在 | 两者正交。保留 directPlaywright 和 validateStepInputs；不保留被替换的单独 source exists 检查。验证有效绑定、缺失 CLI 拒绝、恢复与错误执行器拒绝 |
| quality/catalog/definitions.json 自动合并 | init 增加应用配置 Definition 和当前 App update 关联；本分支修正 Python 源入口 | 两者应同时保留；检查真实 Catalog 与 Current 的关联、入口存在性和执行 |
| quality/runner/execution.ts 自动合并 | init 通过原 Runner 冻结构建配置和生成 npm sidecar；本分支将 nodeFiles 提到 Catalog owner 共享 | 保留构建上下文和共享参数识别；检查实际选择、冻结、执行与回执，没有另建调度入口 |
| fixture 与新配置 owner 的交集 | 本分支按 Catalog 复制源码输入；init 增加位于 workspace 依赖中的 Playwright CLI | 存在测试材料装配不兼容：fixture 丢失依赖的 workspace 与 Git 归属。复制真实 owner 元数据后，原有 HTTP roundtrip 与冻结执行恢复；不修改生产规则 |
| 既有 Runner connector 失败 | init 已在冻结单文件前建立目标父目录；旧失败仍属于旧材料 | 复验现有用例，不重标旧失败，也不据源码判断相邻依赖已经通过 |

目前未发现需要改变产品 Requirement 的互斥语义。Current 和两个 active Change 的权威保持；新的整合结果必须使用当前材料验证，旧分支通过记录不能代替它。

## 验证

初始实际 merge 仅 repository.ts 一处文本冲突。组合规则不互斥；实际执行发现并修正一处测试 fixture 装配不兼容。最终复验如下，既有范围外问题保留。

## 首轮执行发现与收敛

- 组合 Catalog/配置定向测试 21/21、类型 13 projects / 776 sources、两项 Change strict、source-size 和 quality boundary 通过。
- 工作台 Run 2026-10-08T11-26-59-823Z-e428b54e 为 137 passed / 4 failed。三个新失败同属 fixture 缺少依赖归属：冻结后 application-configuration 的两个 Playwright CLI 输入不存在。直接探针复现 /definitions/5/steps/1/args 与 /steps/2/args 的缺失诊断。
- 临时 fixture 原先没有 workspace 声明与 Git 忽略规则。补 workspace 元数据可以使 Runner 枚举 quality/node_modules，但若 CLI 已错误进入历史 Git 源清单，还会触发 Frozen Git index differs from the copied source manifest。统一修法是在 fixture 初次 Git 建立前复制真实 .gitignore、根 package.json、pnpm-workspace.yaml 和 quality/package.json；生产冻结规则和入口准入均保持。
- 第四个失败是既有 internal connector 相邻依赖用例。init 的 mkdir 修正使它越过旧 ENOENT，但冻结仍只带 index.js、不含 dep.txt，执行结果仍 failed。本次整合不扩展修改该生产机制。
- 应用配置首次 Run 2026-10-08T11-27-03-170Z-c87274fc 未执行：与另一个 Run 争用现有单协调者锁超过 60 秒。原 incomplete 保留。顺序重试 Run 2026-10-08T11-31-07-034Z-4055d938 为 48/48 passed，材料 7d00b4e100f24f2c50a15f72f711f7434f08b7e8b609a8bca36c8399f43d5f08。后续同工作区 Catalog Run 串行执行。


## 最终复验与收束

- 最终测试工作台 Run 2026-10-08T11-35-33-094Z-3510192f：140 passed / 1 failed，材料 e0bea2772baef83e8d35e62a37c1f78520150c73cc6a222bf7917a12202ab1de。先前三个工作台失败已通过原用例；唯一失败仍是 internal connector keeps adjacent runtime dependencies frozen and remaps the child binding，实际子执行 exitCode 1 / Expected stdout fragment missing。原始失败 Run 未修改，未跳过或放宽断言。
- fixture 修正后定向工作台测试 29/29 通过；最终类型检查再次通过 13 projects / 776 maintained sources。完整工作台统计已包含该路径，不与定向统计相加。
- 应用配置 48/48 包含 Node 和浏览器路径；其后仅变更工作台 fixture 与本整合记录，未改动应用配置实现。组合 Catalog/Runner 配置测试 21/21、OpenSpec 两项 Change strict、Scenario coverage、source-size、quality boundary 和 Git diff 检查通过。
- 自动合并的 definitions.json 同时保留 Python 新入口、应用配置 Definition 和 App update Scenario；execution.ts 同时保留构建上下文、npm sidecar 冻结及共享 Node 输入识别。没有未解决的 Git 冲突。
- 沿用用户对已记录范围外失败的保留处理授权，在当前分支收束整合；这不是所有检查通过的声明。此前 Host 路径规范化失败本轮没有重跑，不能据旧结果断言最新 init 仍失败或已修复。
- 本轮没有重新执行完整 Core/Host、完整前端构建、发布、原生 App 或真实 Agent 验证。Node/浏览器结果只证明其实际执行范围；merge commit 不表示 Ready、Accept 或发布。
- 本整合在 codex/test-fact-ownership 保存双亲历史，不将结果合回 init，不推送。
