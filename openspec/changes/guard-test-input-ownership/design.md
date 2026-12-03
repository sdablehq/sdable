# 测试输入治理设计

## 责任边界

| 事实 | 权威 owner | 测试使用方式 |
| --- | --- | --- |
| 当前 Project layout、Runtime identity、Action 字段 | 所属 Core 模块与完整 Rust 类型 | 当前构造直接复用；缺失字段由编译器拒绝 |
| 到当前版本的完整迁移链 | 既有相邻步骤登记与准备入口 | 通过实际 owner 执行；不在测试维护第二个迁移调度器 |
| 历史 SQL、JSON、数字 x→x+1 | 已登记历史格式与冻结来源 | 固定输入和目标版本，不用当前默认值反推 |
| payload、身份、原子失败、重启与幂等 | Spec Scenario 与独立预期 | 不从被测结果生成期望 |
| TS/Python/Rust/Swift 源入口、资源 | 对应包、语言模块及产品构建入口 | 静态 import/include 与显式构建输入；动态资产在执行前校验 |
| 执行选择、材料与结果 | 既有 Catalog、Runner、Run | 冻结材料；保留失败和缺失，不改写旧回执 |

应用构建配置继续只拥有交付输入，不承担测试业务事实。

## 成熟方案比较

- [Django 历史模型](https://docs.djangoproject.com/en/5.2/topics/migrations/#historical-models)：迁移使用历史字段与关系，直接引用当前模型会让旧迁移随演进失效。采用这一约束，不引入 Django。
- [Bazel data/runfiles](https://bazel.build/reference/be/general#filegroup.data)：资源属于实际执行目标的声明依赖。采用声明与执行材料一致的原则，复用 Catalog 的文件条件与完整冻结，不引入 Bazel 或第二个依赖图。
- [Cargo 构建输入](https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed)：语言模块、include 与构建依赖让变更触发重编译。资源引用尽量进入这些边界；不靠目录白名单推断测试已执行。
- [Node 包入口](https://nodejs.org/api/packages.html#package-entry-points)：导出入口使包内部移动由 owner 处理。绝对文件路径仍可绕过封装，因此不宣称任意字符串可由编译器证明。

本会话已读取 Context7 skill，但没有可调用的 Context7 MCP；以上直接查阅官方文档。

## 有限实施批次

1. 修正当前/历史 fixture 边界，复用版本、迁移登记和类型构造；保留固定相邻转换测试及原始历史文件。
2. 修正旧脚本、sidecar、原生 helper 和扫描根引用；在共同资源 owner 处使引用明确。
3. 扩展现有 Catalog 源入口验证并执行正反例；类型、编译引用和真实执行分别记录。
4. 通过 Catalog 执行相称验证，保留范围外失败及原生/Agent 缺口，审查后用任务专属 commit 收束。

## 证明限度

编译器只能证明接入类型/模块/include 的引用；任意 PathBuf、JSON 字段和外部资产仍需要准入或运行验证。历史来源 fixture 不自动成为真实旧生产物证明。编译、Catalog 关联、fixture 执行、原生 App 和真实 Agent 是不同证据，不相互替代。

## 独立审查修正

解释器参数语义由原解释器拥有。依据 [Node CLI synopsis 与 -- 分隔符](https://nodejs.org/api/cli.html#synopsis) 和 [Python interface options](https://docs.python.org/3/using/cmdline.html#interface-options)，选项值、内联代码、模块模式和脚本参数不能用“首个非横线参数”推断。现有 Catalog 不复制完整 CLI 语法：普通脚本只识别无前置选项的入口或首位 -- 后的入口；复杂选项保留显式 source 的准入与真实执行验证。已有 nodeFiles 仍单独处理可识别的 Node test 绑定。已核对当前仓库普通 Node/Python 绑定均为直接入口，此收窄不减少它们的入口检查。

布局测试的历史来源和当前副本继续分离；调用当前 repository 后，只在同一 current 数据库上检查重放结果与历史。重放后重复打开同一数据库，覆盖重新读取后的历史保留；历史 v7 的固定版本、转换失败和旧来源断言保持。
