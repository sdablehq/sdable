# 本地测试工作台

在仓库根目录运行 `pnpm quality:workbench`，打开 `http://127.0.0.1:4174`。服务只监听 loopback 并校验 Host、Origin；`SDABLE_WORKBENCH_PORT` 可换端口。前端构建到 `.test-results/workbench/`，不写入产品 `dist/`。

页面以 Current OpenSpec 的 Spec → Requirement → Scenario 为主目录，包含没有可执行用例的场景。每行展示两态准备情况（待维护/已完备），待维护与执行异常沿父级冒泡。待维护视图只保留需要处理的场景与祖先；搜索随输入在本地过滤，刷新位于当前视图工具栏。当前正文、前后差异、关联测试和 Run 证据按需展开。新增、修改、移除及测试缺口是局部维护事实；旧 Run 与多对多 Coverage 关联不能自行证明当前行为。父 Requirement 文本变化由维护器整体处理全部子场景，再更新共享基线。Spec、Requirement 和 Scenario 的快捷执行使用该节点的真实范围与默认选项，经同一 Runner 校验、冻结并创建 Run。目录、Test Set、Run 与维护 API 见 [`quality/contracts/workbench-api.md`](../contracts/workbench-api.md)。

`fast`、`full` 是可编辑预置 Test Set，可添加自定义范围。范围通过 Spec → Requirement → Scenario 级联选择，可以加入独立工程检查；清空选择不会隐式扩大到全部。运行前预览实际成员、缺口与不可用条件。运行选项单独设置能力、worker/CPU/内存/Provider 预算、总时限、重复次数和失败策略；名称不会决定强度或继续策略。CLI 的 `pnpm test:fast` 与 `pnpm test:full` 使用当前同名 Test Set。初始 fast 排除完整 Core/Host 工作空间编译；这类类型边界契约保留在 full。测试集及运行选项不改变 OpenSpec 权威。

用户点击维护后，服务端以全体待维护差集为处理全集，自动分批调用本机已安装的 Codex CLI 执行非交互只读结构化任务；当前筛选不影响范围。可处理部分全部进入计划，其余保留待维护原因。Host 校验候选范围、已有 Definition 责任与新源码，再先发布内容寻址的 `quality/generated/` 文件、后按批用 Catalog CAS 更新引用；后续批次失败或取消保留已更新部分与剩余诊断。自动替换限于本维护器创建的单场景 Node 测试；共享、手写和多步骤用例返回未解决原因。发布前失败保留原定义；发布回执不确定则保留可能被引用的源文件并显示未确认。完成维护只表示待验证，必须运行新测试才能产生执行事实。此入口只属于 quality 工程，不是 Sdable 产品的 Agent 连接。

`quality/catalog/definitions.json` 是一次 CAS 发布的清单，引用不可变 Catalog v1 分片；旧分片暂不自动清理，以保护已解析清单的在途读取；开发期清单、`gates` 配置和同号旧 v1 结构在打开时拒绝。整份 JSON 编辑和校验写入 HTTP 入口已移除，工作台通过 Test Set 表单和维护动作写入。Run v1 把范围、选中的场景和定义、选项及冻结材料写入 `.test-results/runs/`；开发期 Run（含同号旧 v1）按过期处理并保留原件，不补造逐场景证据。“用当前定义重跑”产生新 Run，Allure 仅从指定本地 Run 重建报告。

聚焦检查位于 `quality/cases/catalog/`、`quality/cases/runner/`、`quality/cases/maintenance/` 和 `quality/cases/workbench/`。浏览器夹具与代码测试不能替代新工作台的原生 App、真实 Provider 或 Human 验收；各 Run 的实际执行范围和限制以其摘要、事件及原始输出为准。

结果按 Run 的冻结 Spec/Requirement/Scenario、测试组和实际用例级联浏览，异常汇总到父级与运行入口。工程检查单独呈现；共享测试只保留一个真实执行身份。
