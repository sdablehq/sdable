## 0. Proposal

- [x] 0.1 只读审计重复内容、共同控制器、Current 与相关 active Change。
- [x] 0.2 核对历史真实 payload，区分完整执行对象、事件快照与结算摘要。
- [x] 0.3 写出本 delta、设计、分批替换方案与逐 Scenario 验证计划。
- [x] 0.4 完成并记录 OpenSpec、链接、Scenario 计划完整性与 Current coverage 的方案检查。
- [x] 0.5 审查只含本目录的 staged diff，以独立文档 commit 收束。

以上勾选只表示方案工作；不表示精确 Definition 确认、产品施工或 Human Accept。

## 1. Implementation admission

- [x] 1.1 在获得后续实施指令后，重查源码、并发改动和本 delta 的精确范围。
- [x] 1.2 在所属 Change 中收口“环境所属弹窗”与“记录页启动诊断”的定位措辞，保持单一目标陈述；同步既有 coverage。
- [x] 1.3 更新消费者清单、成功/失败/恢复验收落点，确保不会改写领域权威或历史。

## 2. Execution content

- [x] 2.1 先删除被替换的旧正文及其可达渲染分支，再在 actions 边界收敛依赖图、步骤、状态、错误与输出展示，迁移 ProgressDialog、记录详情与聊天执行卡。
- [x] 2.2 统一执行归属与 revision 合并，区分入口选中 ID 和当前执行选择，保留合法删除与快照恢复。
- [x] 2.3 记录纳入四种启停相关执行，更新中英文名称；保留原聊天卡资格与工作空间导航。
- [x] 2.4 明确步骤详情与持续运行日志的来源，处理快速失败、图异常、终态计时与重开。
- [x] 2.5 检查旧线性伪连线、独立记录绘图及等价步骤正文/CSS 零残留；验证原调用方和新路径。

## 3. Definition content

- [x] 3.1 提炼目录、Specs 内容、本地化结构关键字与缺失/完整/中断呈现。
- [x] 3.2 迁移聊天 Review、ChangeOpenSpec、ProjectEntry Specs 正文和修订比较，保留既有导航与精确确认控制器。
- [x] 3.3 删除被替换的独立文档遍历、正文分支与等价样式；验证流式乱序、中断、空 Specs、输入拒绝及恢复。

## 4. Evidence content

- [x] 4.1 提炼受控当前原件读取，按归属与内容身份拒绝晚到结果；保留按需读取与重试。
- [x] 4.2 统一 text/code/terminal/image 的摘要、完整阅读与原始内容，明确截取、空内容和图片失败。
- [x] 4.3 迁移 Requirement 预览和完整弹窗，删除重复读取/类型分支；验证准入、返工和证明结论未改变。

## 5. History content

- [x] 5.1 按现有 Rust HistoryData 合约校验首轮事件适配，保持 historyVersion、分页、关联与适用性。
- [x] 5.2 Definition、Evidence 与 Blocker 历史使用事件自身正文；适配已记录决定，不提供写入控件。
- [x] 5.3 Action 部分事件只显示真实步骤变化或摘要；打开执行对象时明确来源切换，缺少字段不补造。
- [x] 5.4 删除已适配事件的旧 FieldValue 正文路径；保留其他受支持事件信息，未知结构/版本明确报错。

## 6. Verification and closeout

- [ ] 6.1 为 coverage 中全部 Proposed Scenario 补入可执行验证及实际结果，不能用本轮方案检查替代。
- [x] 6.2 运行受影响 contract / browser / 必要 Core 合约、TypeScript、source-size、OpenSpec strict 与 Current coverage。
- [x] 6.3 检查每个内容族的全部消费者、旧入口/映射/CSS 零残留与依赖方向；无双轨或仅转发碎片。
- [x] 6.4 在生产样式下检查中英文、浅深主题、窄窗口、字号与减少动态效果，保留阅读状态及错误。
- [ ] 6.5 真实 Provider 经原受治理路径产生适用材料并跨入口回读；安装版 Tauri 单独观察，缺口如实记录。
- [x] 6.6 审查实施 staged diff 并做边界清晰的工程 commit；不将其视为 Human Accept 或发布。
- [ ] 6.7 只有满足既定收口条件后合并完整 Requirement 至 Current，保留既有 Scenario，清理关联 delta 冲突。

## Deferred

Capture 正文、其他流程阶段部件、配置图/执行图共用布局列为第二轮候选；本轮不创建其空模块或实施任务。后续需以真实消费者和单独验收范围重新评估。


## Implementation evidence

首轮代码与读取边界已迁移。执行新 ID 由快照接纳，失效缓存不向新订阅者发布，历史依据变化拒绝旧详情；图片缩放、错误、原文与阅读选择保留。实际命令和结果见 [verification.md](verification.md)，逐 Scenario 状态见 [coverage.md](coverage.md)。

6.1 的真实 Provider 场景、6.5 的原生观察和 6.7 的 Current 推广继续保持未完成；不得用工程 commit 或浏览器夹具替代这些证据。

## 7. init 基线整合

- [x] 7.1 在原独立 worktree 以 init 最新基线整合，保留已归档快照，通过本 Change 的 MODIFIED delta 承接记录入口。
- [x] 7.2 复验共享正文、服务配置和输入焦点；保留原断言语义并修正旧 CSS 静态断言与跨帧坐标采样。
- [x] 7.3 检查新 Current coverage、Proposed Scenario 绑定及相对链接，分别记录首轮与合并态证据。

工程合并不改变 6.1、6.5、6.7 的未完成状态。

## 8. 简化共享执行进度（2026-09-29）

- [x] 8.1 移除共享步骤 SVG 和不可达样式，仅保留一份步骤列表、步骤依赖详情与损坏诊断。
- [x] 8.2 完成态以绿色确认图标和可访问状态表达，移除步骤及聊天卡额外完成文案，保留失败、等待、恢复和输出。
- [x] 8.3 复验进度、聊天和执行记录消费者，以及主题、窄窗口、依赖失败和重开路径。

## Evidence 作者摘要衔接（2026-10-13）

- [x] 同步 Evidence 共享内容 delta，区分领域 summary 与展开后的原文截取，归属与待验映射见 [本轮 coverage](../align-evidence-review-contract/coverage-evidence-reading.md)。
- [x] 随 align-evidence-review-contract 的新提交/投影契约完成共享渲染适配，四个 Scenario 的生产组件浏览器路径已执行；准确命令与基线失败见 [本轮实施验证](../align-evidence-review-contract/implementation-evidence-reading.md)。真实 Agent/原生保持 6.5 待验，未宣称完整产品验收或 Current 推广。

## 阅读条款 Current 移交（2026-10-15）

- [x] 按用户“合并并推广”授权移交本轮选定的完整条款，撤下对应 active 块；其余任务和历史验证保持原状态。
- [x] 记录同一阅读职责的依赖闭包、43 个 Current 场景的精确关联及两项缺映射，不把结构关联当作执行结果。

范围、集成状态和未验证层级见统一推广记录。
