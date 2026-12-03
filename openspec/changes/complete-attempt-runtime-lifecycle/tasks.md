> 2026-10-15 部分推广记录：“Attempt 执行失败补偿保留主错误并可恢复”与“Change 启动采用显式依赖执行计划”两个完整 Requirement（7 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

## 1. Spec 与共同设计

- [x] 1.1 检查 Current 和相关 active delta，建立有边界同因问题清单及 DDD 责任表
- [x] 1.2 建立完整 preview-runtime / workspace-runtime / managed-execution delta，保留统一启停和实时状态的未改 Scenario
- [x] 1.3 协调 Web 共享现场的独立 stop 描述，引用 optional Preview 与缺包 owner 的已有权威
- [x] 1.4 对照成熟方案确认共同 owner 范围、执行 / 补偿 / Capture 接口及关闭策略；回写 design
- [x] 1.5 为独立 Host ManagedJson receipt v1 建立 storage delta，明确无历史来源 / 无虚构迁移 / 既有 Store 不升版
- [x] 1.6 将 receipt 接入 production preparation、StorageUpgradePackage、manifest / inspect，实际验证原子提交和回读

## 2. 共同 owner 与恢复边界

第2/3节勾选表示实现已收束：对应focused owner测试属于CR修正前快照；最终Start/Stop两文件P1/P2只经原独立CR限定只读复审，确认因果已消除、无新actionable，修正后未编译/运行/格式/静态检查。勾选不声明旧测试覆盖最终修正，Native/App与完整业务路径缺证仍在第4节和coverage。

- [x] 2.1 收敛 Project / Attempt / 代次资源范围，包含仅存 owner 和 Tilt 多代目录；修正 Project 根查询
- [x] 2.2 扩展整组停止确认、目录外 receipt、原子退役、retired 删除、Binding 提交与 receipt 收尾，保留中断后显式 retry
- [x] 2.3 同源传播主错误与 handling_failed，快照 / 事件 / response 使用同一封装

## 3. 生命周期和调用方

- [x] 3.1 去除 Preview stop 的 Agent 停止 fence、Session 枚举、静默等待步骤及旧 UI / 测试协议
- [x] 3.2 stop 撤销自身旧控制，静态 lease 不拒绝，真实在途 operation 有界互斥；不扩大 start 准入
- [x] 3.3 适配 Human / MCP Preview stop 与 Change / Project / App 显式组合，保持 takeover 精确 Turn 语义；后台 ImplementChange / Provider 失败只收尾原业务和 transport，去除整 Attempt Preview 自动关闭
- [x] 3.4 运行失败复用统一回收；完善已有 Run / Resume / ApproveRun 补偿和预存 Workspace 保护
- [x] 3.5 Capture 未接纳文件回收、显式删除失败与中断恢复，保持 Capture / Evidence 历史边界
- [x] 3.6 Running Agent / reviewer / status 复用一个环境工厂，删除等价私有工厂与调用方推断

## 4. 验证与收口

本节所有已执行运行/静态检查均发生在最终生命周期P1/P2修正前；修正后只有限定只读CR，不以先前结果覆盖最终两个文件。

- [x] 4.1 三相关 Change OpenSpec strict exit 0、42 Proposed Scenario coverage mapping missing[]；完整 MODIFIED 原7+3+3 Scenario保留，Current未推广
- [x] 4.2 邻近 focused Host 90/90、Core defaults 8/8：成功、失败、正式事实 reopen retry、多 Attempt / 多代隔离及 scoped 旧入口零残留；完整业务/native缺证见 coverage
- [ ] 4.3 完整 Catalog 已按用户要求取消并改独立CR：exit130/outcome cancelled；Core695 passed/2 ignored，Host eligible824中355 passed/1 SIGTERM取消/468未执行，另53 ignored；后续Node/frontend-build/Host binary build未启动，不记完整通过；原生 App / Provider其余缺证保留
- [x] 4.4a 真实 Codex ACP 同 Turn 正常 stop 后持续、两次状态工具调用与完成；后续 Turn 仅登记，1/1实际通过
- [ ] 4.4b 第二ProviderTurn完成、Agent disconnect、真实 Capture / Evidence/native历史读取及显式组合闭环
- [x] 4.5 文档与独立CR已收束：资源CR无新增可确认actionable，生命周期两项有限修正经原独立CR限定复审确认因果消除、无新actionable；全部既有运行/静态结果标为修正前，最终修正未运行补证；commit由Root按显式清单执行，不记录未发生SHA/合并/Current推广
- [ ] 4.6 满足成立标准后协调 Current 推广及相关 delta 归档；不以 commit 或 tests 推断 Human Accept
