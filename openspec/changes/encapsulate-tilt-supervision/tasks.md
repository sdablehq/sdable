# Tasks

- [x] 沿启动、停止、观察、退出、删除、失败补偿和日志消费完成有边界的责任盘点。
- [x] 通过 Context7 与官方文档核对 Tilt local_resource、resource_deps、disable、manual trigger 与 UIResource 语义。
- [x] 明确模块责任、五个外部入口、输入输出、内部材料边界、错误与恢复规则。
- [x] 建立 Proposed delta、分层验证矩阵与有限迁移批次。
- [ ] 按设计收紧启动请求和内部完整 RunSpec。
- [ ] 迁移 Host 监督实例与 Project 绑定上下文，替换静态 Session 表。
- [ ] 统一完整停止与只读观察，适配全部调用方并删除旧跨模块顺序接口。
- [ ] 收敛日志/指标与 Capture 投影依赖方向。
- [ ] 执行普通、模块集成、真实 Tilt、原生 Host 与真实 Agent 验证。
- [ ] 经治理流程完成 Current 推广与本 Change 收口。

当前交付为设计；未将接口施工或未执行验证标记完成。
