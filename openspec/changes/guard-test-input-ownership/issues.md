# 有边界的问题清单

基线：init `77e22b08587291fc5375d129c320cf7592225636`，干净隔离 worktree。最初证据引用已结束 Host Change 的 verification.md，旧 Run 计数不是本轮新结果。

| 组 | 现象与触发 | 已确认原因与 owner | 处理边界 |
| --- | --- | --- | --- |
| 当前目标副本 | prepare 后实际 layout 8，对比固定 7；阶段数组少一次转换 | storage_compatibility 测试复制当前版本与链长度 | 当前目标来自声明/登记；历史中间版本继续固定 |
| 历史输入污染 | layout-v7 测试构造 v6 时 FutureVersion(11) | 旧 layout fixture 使用当前 RuntimeStore::default 与 identity | 由冻结旧输入构造 Runtime 10；不改生产读取 |
| 当前读取提前 | v4 测试在 layout 7 调用当前 repository | 测试手写转换链没有覆盖当前终点 | 历史单步断言固定；业务回读通过真实准备入口 |
| 历史事实自相矛盾 | v5 后续转换报 import 与 event 不一致 | 同一事件的两个 fixture 副本使用不同 readyRequestId；历史保留断言越过批准的展示清理边界 | 保留相邻 v4→v5 的历史内容断言；核对真实来源关系和下游基线边界 |
| 当前 DTO 构造 | Core/Host Action fixture 缺 resultSourceTurnId | JSON 重建当前 Action，绕过编译器字段检查 | 使用完整类型构造，保留历史 wire 拒绝测试 |
| 源入口迁移 | converter、ErrorProjection scan、service schema MCP、Swift helper/Cua fixture、native helper 错根 | 测试把旧仓库布局复制到消费者；Catalog 只检查单个 step.source | 复用包/资源 owner、修正调用、补入口准入与负例 |
| 诊断预期 | storage_maintenance 要求 sources 数量至少 2 | 数量不是错误身份/原因保存契约；待当前回执确认具体原因 | 依据原始 parse cause 和现有结构化错误契约判断；不得改数制造通过 |
| 范围外生产缺陷 | cleanup 临时路径 /var 与 /private/var 触发 ManagedPathOutsideRoot | 生产路径身份边界；前项已确认 | 不修改、不放宽断言；本轮新结果另记 |
| 环境/验收缺口 | 原生 staged Cua、权限与真实 Agent 未就绪 | 外部环境与执行证据 | 路径引用可修正；缺少真实环境不能以 fixture 代替 |

不修改旧 Run、历史 provenance、历史来源文件或已发布审计值。新发现按同一原因归组，超出本轮边界的只记录。

## 本轮验证新增的同组证据

- Core 第一轮材料在 fixture 提炼处发现 Value 所有权接线遗漏，已保留编译失败回执；修正 clone 后，相邻迁移 27/28 通过。
- layout-v7 备份测试在后续迁移改变 activation 后才恢复旧 PreparedReplacement，违反既有活动请求身份。应在旧请求有效时取得备份路径，再跨后续升级验证备份，生产校验保持。
- test-workbench 实际 123 pass / 16 fail。共同 fixture 仅复制 step.source，遗漏其他参数入口；受本轮入口准入影响的 4 条 HTTP/选择测试须同步修复完整材料构造。
- 同一 Runner 回归链的旧路径/配置问题：临时 Cargo 材料缺当前 config 输入；Playwright 包已移至 quality；runtime 移至产品根；旧 preview-protocol Definition 已删除。按同组修正 fixture 输入及当前成员关系，不改 Runner 执行/清理语义。
- 复用补充：Runner 已有 nodeFiles 参数解析，入口准入应提炼并引用同一个解析，不能并行维护。

## 范围外阻塞的修正分类

- Runner internal connector failure 并非旧目录造成：runtimeDirectory 明确支持任意内部 .runtime 根；quality/runner/material.ts 选择单文件后在目标父目录不存在时直接 writeFileSync，且相邻依赖要求尚未验证。路径尝试未消除相同 ENOENT，已恢复该 fixture 的原路径；生产冻结机制保持。
- native-cleanup 的 cancellation 用例出现 Unexpected end of JSON input，fixture 在回执文件存在但内容未写完时取消进程；该竞态与配置/目录陈旧无关。本轮记录具体失败，不添加睡眠、重试或放宽断言。
- 最终 Core 746 passed，Host 866 passed / 1 failed / 62 skipped，test-workbench 138 passed / 1 failed。后续 commit 不能把范围外失败写成通过；当前已授权修正及验证已完成；用户已明确选择仅提交本轮修正，保留两项失败。该处置不授权扩展修复范围。

## 交付审查接线

- 原生材料路径被开发态 acceptance 和独立测试共同消费，提炼到同一 native_preview owner 下的 acceptance_resources；仅在 debug 或 test 编译。避免测试依赖只在 debug 存在的 acceptance 入口，正式 release 无此入口。
- service-schema transport 的编译 include 和运行路径共用一个字面量，避免两处路径分别更新。

## 独立审查后的修复范围

基线提交：4920410c5。用户授权修复独立审查确认的两项 P2；此前两项范围外生产失败继续保留。

| 问题 | 因果证据 | 统一修法与验证 |
| --- | --- | --- |
| Catalog 猜测解释器入口 | 第一个非横线参数可能是 --title 的值或 --eval= 后的业务参数；真实 Node 命令成功却被入口准入拒绝。反向情况是源码后出现 --eval/--test 被当作解释器选项，漏检缺失入口 | 只识别直接入口或首位 -- 后的入口；复杂选项由解释器处理，显式 source 仍校验。真实 Node 执行与 Catalog 保存正例，缺失入口和 source 拒绝负例 |
| 重放与断言使用不同数据库 | prepare_current 复制来源到独立 current，finish_cleanup 修改 current，历史断言仍读未修改的 new | 相邻 v6→v7 断言保持；当前重放、关闭、重新打开与历史查询全部绑定 current，验证原结果、删除历史不复活、新历史保留 |

两项修复分别归属 Catalog 源输入识别和迁移测试，无共享产品接口；不修改生产迁移、cleanup 或 Runner 冻结实现。
