# execution-workspace/command-execution Specification

## Purpose

定义有限同步工作的受托执行、结果接收及其与异步调用方的收尾责任。调用者据此区分等待结束、命令已返回和实际资源已关闭，并把执行结果交还原业务操作。

## Requirements

### Requirement: 有限受托工作由所属入口接收实际结果

Host SHALL 将有限同步工作及其 owned 输入、必要租约和结算放在既有受监督 worker 中，异步业务入口等待实际结果。保持同步 Core 算法、同步 SDK 与有限事务的阻塞边界；长期 Session、Turn、协议、资源与人工等待沿原异步生命周期执行。普通锁不得跨异步等待。

#### Scenario: 有限材料与探测

- **WHEN** 异步入口请求完整 Git、OpenSpec、Node 材料操作、组件探测或解包
- **THEN** 所属入口 SHALL 一次交付完整有限操作，按原执行器策略保留身份、互斥、期限、取消、结构化错误及结算责任。调用者无需安排线程，GitSession 不提供通用执行器。需要探测已选 Node 的显式入口先取配置再交 worker；业务 OpenSpec 直接使用已配置 Node 运行 CLI。

#### Scenario: 同步协议进入异步执行

- **WHEN** 显式同步协议、独立线程或资源 owner 需要命令结果
- **THEN** 同步适配 SHALL 明确阻塞并委托既有 Child、进程组和 reader，保留原身份、原结果与失败；不创建 runtime，不按调用线程切换模式、不另立执行状态或自动重试，也不自行取得停止权限。

#### Scenario: 响应等待结束与实际工作结算

- **WHEN** 调用者离开、Future 被丢弃、停止与有限 worker 交错
- **THEN** 已接纳 operation SHALL 持有结果接收与必要租约直到实际工作完成。资源 owner 负责期限、停止和回收；不能以 abort 等待为退出证明。成功、失败和中断按原回执与 expected revision 保存。处理失败保留已提交事实与主错，不重放外部效果。

#### Scenario: 有限操作与准入的交接

- **WHEN** 需要 Git 观察完成首次或接续准入，或原生 Definition 确认需要同步校验和保存
- **THEN** Host SHALL 在独立有限 worker 取得材料后再进入短准入检查，不能在退出准入临界区桥接同步进程。有限 Definition 保存的原业务校验、命令接纳、保存、失败结算和回读由同一 worker 完成，响应在结果返回后投影。worker 意外退出沿 hostBlockingTaskFailed 返回，不由 Drop 另写结果。

#### Scenario: 异步阶段更新和有限批次

- **WHEN** 真正异步操作进入进度、失败、终态或中断阶段
- **THEN** 原 operation SHALL 通过有限批次在原身份及 expected revision 写入回执；连续的有限工作在同一 worker 内开始、执行和结算。批次返回最后提交的 revision 与终态事实，原 owner 解释。意外退出交原未完成工作恢复，不承诺 panic 后自动结算。
