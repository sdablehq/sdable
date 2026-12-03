# Proposed Scenario coverage

状态：设计映射。下列模块接口尚未实现；“既有基础”仅说明可复用的测试，不能代表新合约已经通过。

| Scenario | 拟执行核查 | 既有基础 |
| --- | --- | --- |
| 首次启动只提交业务输入 | 公共 StartRequest → fresh root → owner/material/gate 回归；编译期不接受 directory | 相邻修复新增 startup_tests 已执行 |
| 不同调用方使用同一技术闭环 | Preview/Run/退出/删除/补偿调用契约与旧入口零残留 | Current Preview 生命周期测试 |
| 整组停止核查各资源完成 | 依赖逆序、部分清理失败、进程组残留、停止后重试 | owner/cleanup 回归；相邻真实 Tilt 启停 smoke |
| Host 重启后仍通过同一停止入口 | Prepared/Spawned 中断、live Host/PID 拒绝接管、恢复失败保留回执 | ownership 邻近测试 |
| 运行观察不制造运行状态 | 记录外部副作用调用次数；无 Session/迟到观察/进程存活但服务未就绪 | observe/progress 当前测试及 Preview 状态契约 |
| 项目绑定隔离运行身份 | 两 Project 相同文本 Attempt id、不同 runtime 根、同根 lease 争用 | 多 Attempt live 测试仅覆盖部分基础，本轮未执行 |
| 调用方断开后仍有监督拥有者 | 丢弃等待后 query/stop、正常退出资源收束 | 现有 Host 拥有者与退出契约 |
| 停止投影仍有未释放 owner | per-Project owner inventory、无效 owner 读取、退出及删除门禁 | control_plane/exit/preview_tests |

单元测试使用原生 Rust 发现；集成与真实 Tilt、原生和 Agent 验证在 quality 的现有 Catalog 按场景登记。执行前必须使用生产同一入口与完整 Bundle 装配，并隔离正式产物。
