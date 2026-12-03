> 2026-10-12：本 Change 原有“已绑定 Attempt 的语义预检读取其 Workspace”差量已撤下，由 remove-frozen-semantic-preflight 提出退出长期全量指纹门禁。下文相关修复和测试仅保留历史记录，不作为继续保留该门禁的拟议要求；Current 尚未推广；继任实现与实际验证状态见验证记录。Preview 配置与空服务 Basis 范围不变。

# Tasks

前半部分为既有配置差异工作历史；2026-10-04新增范围列于末节，2026-10-05 按实际交付更新。
- [x] 按 Current 与 active Change 归集配置冻结、停止和状态投影的共同边界。
- [x] 实现 Core 停止后重新冻结与 Host 差异投影。
- [x] 实现仅 start 的配置准入、结构化相等与停止后重新发布。
- [x] 接入 TooltipIcon，验证手动停止/启动与提示消失。
- [x] 修复 Principle 合并顺序误报，保留真实语义变化检查。
- [x] 保留配置变化后的历史截图，并复用停止顺序和资源释放边界。
- [x] 修复并行回归发现的 Bundle 锁寿命问题，保留活跃使用者保护。
- [x] 执行 OpenSpec、Scenario coverage 和受影响实现验证。
- [x] 记录原生 App、真实 Agent 与 Human Accept 的独立证据边界。
- [ ] 已安装原生 App 的 Human 操作验收。
- [ ] 真实 Agent 工具路径验收。
- [ ] Human 确认后按治理流程推广 Current。


## 2026-10-04 新增待实施范围（B负责，A拥有共同发布）

以下实现已正式交付并集成到 A；Core/Host/SQLite 证据见本 Change coverage 与主复核实施记录。前文历史勾选不表示本次完成，真实 Agent/原生/Human 范围单列。

- [x] 核对workspace-runtime空Basis和三层事实delta，消费A唯一ReviewPreviewContext契约。
- [x] Host空服务建立/保存/回读Basis，空图Node不适用且恢复稳定，保存失败不发布成功。
- [x] 迁移旧review context至runtime owner/factory，worker/reviewer/status同源，删除旧入口、不新增探测；agent_turn_execution接线由C独占。
- [x] runtime10→11转换和冻结10验证器保留全部历史String、digest和Capture适用性；非空运行仍要求真实Node资格。
- [x] 与A串行集成layout6→7同一原子事务和唯一登记，避免单独再次执行runtime转换。
- [ ] 相邻转换、空图/非空图、动态观察、历史重读、失败恢复和真实Agent最小路径分别验证，结果回送统一coverage。
- [x] 完成必要验证、审staged diff后以独立commit收束；不推广Current，不替代native/Human验收。
