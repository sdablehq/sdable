# 关闭与目录发现的结果边界

## 有边界问题清单

| 同因组 | 现象与触发 | 证据 | 最早责任与修法 |
| --- | --- | --- | --- |
| 有限探测被关闭 | 退出时 Cursor/OpenCode models 子进程仍在执行，信号退出被解释成目录失败；已接纳探测的后续 spawn 也可能遇到关闭门禁 | 本机同次运行日志与 process ownership → output → adapter → discovery 调用链 | 进程 owner 保留自身发出的关闭信号事实；准入拒绝和由该信号产生的终态用明确类型传递 |
| ACP 发现被关闭 | 退出时临时发现 Session 尚在请求模型配置，连接 owner 拒绝后续请求或正常 EOF | 同次运行的 agentSessionConfigFailed 及 ACP admission/readers 链路 | ACP owner 的实际关闭事实产生同一中断类型；RPC 错误及 reader 故障优先保留 |
| 目录结算误报 | discovery 对所有 Err 统一置 Failed 并上报全局诊断 | agent_model_discovery 的结果消费者 | 仅消费类型明确且没有附带处理失败的关闭中断；使用原 generation 结算为 Pending，并在返回应用时从现有入口补充只读发现 |

较早运行记录另有网络失败、空目录和模型 JSON 解析失败，未证明与本次退出同因，不扩展调查或修复。

## 成熟模式与复用

参考 [Tokio Graceful Shutdown](https://tokio.rs/tokio/topics/shutdown)：通知停止与等待完成是不同职责。已有 ExitCoordinator 负责准入，进程/ACP owner 负责关闭，TaskSupervisor 负责接收结果；因此不增加 CancellationToken、任务注册表、进程清单或退出状态机。中断类型只是已有 Result 链中的瞬时 owner 观察，复用 OperationRejection 对 handling failure 的保护。

不采用退出期间统一屏蔽错误，因为真实故障可以与退出并发。不把已接纳工作改写为 notAdmitted，也不将中断当作清理成功。不延长退出时间去等待无用的完整模型查询。

## 有限实施顺序与所有权

1. 增加无状态的资源关闭结果，接入有限进程和 ACP 的原生产边界；保留实际信号/关闭事实与原清理。
2. 目录结果消费者按类型结算，原 generation 拒绝迟到结果；退出或更新共用关闭后返回应用，只恢复 Pending 目录读取。启动连接的同类中断不制造后台故障。
3. 邻近契约测试覆盖真实子进程、ACP fixture、结果消费及失败/恢复；单独记录真实 Provider 与原生 App 范围。

本次文件均由当前执行者修改，不并行派发。
