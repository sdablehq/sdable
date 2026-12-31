## 依据与选择

Orca 9cd2691 的 memory/collector 和状态栏由同一清单分组；T3 b050b3b 的 HostResources、Model 和 ResourceTelemetryHistory 将系统压力、进程增量、时间窗口分别计算。借用行为，不引入 Electron 或 sidecar，不复制第三方源码。优先复用现有 ps 采集器、Service 组验证、Tilt 会话、ACP 实例和 Workspace 读取。其单 Attempt 曲线不覆盖跨实例比较；在 Host 批量读取，保留原入口。沿用 C 桥的编译路径，Darwin 公共系统接口提供主机及身份计量，避免引入第二个进程生命周期。独立 WebView PID 无可靠来源时说明限制。

## 约束

进程归属需要采样前后的稳定 owner。跨工作冲突只入共享一份，应用子树排除已归属资源。展示名称限进程名，不用命令或路径识别运行。可用内存为估计，RSS 不是物理独占量。压力是线索。工作区统计由用户启动，取消后不再排下一项。历史按本机窗口、身份和大小限界，关窗不持续采集进程。回退时移除本视图、读取接线和计量，无数据迁移。
