## 实施与验收
- [ ] 从共享协商、providers/native_boundary、session_message_steering 和 ACP bridge 追踪每项私有判断至 owner；清除公共路径对 nativeHook、boundary_id、hostCommit 的要求及跨家私有调用。保留原生 wire 契约。
- [ ] 在现有质量入口接入 Rust/TS 依赖检查。用合法装配、共享协议、跨家直接依赖与间接重导出验证规则。
- [ ] 以无原生等待对象的适配器证明公共结算能处理已消费位置和未知结果。真实 Codex、Claude 分别验证安全时序、取消或断连、重复或迟到回执、实时位置和冷回放；原输入最多结算一次。
- [ ] 校验差量与 Scenario coverage，保留实际执行记录。