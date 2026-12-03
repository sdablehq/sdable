## 问题与责任边界

1. 观察函数优先返回持久 waitingReason，忽略已成立的恢复事实。
2. HumanStart 结算后按旧授权保持原等待，Ready 也不能重新纳入验收观察。
3. UI 按 lastOperation 的失败记录直接展示错误，当前等待与历史结果相互脱节。

托管拥有授权、活动归属、容量预留和原请求关联。Change、Coordinator 和验收 owner 拥有业务状态与恢复语义。既有等待字段作为观察结果，当前读写路径统一重新核对其适用性。原失败回执保留。

## 执行模型

采用成熟 controller/reconcile 的提交后观察模型，参考 https://kubernetes.io/docs/concepts/architecture/controller/ 。复用本地项目驱动和按 Change 去重集合，无新增队列服务、定时器、周期全量扫描或事件日志。

通知只标记需要回读的身份。运行期间的新通知留待下一轮。项目激活和重启恢复核对活动项，前端打开与重新可见沿现有读取机制更新。普通读取只访问已提交事实，慢 Git / 验收检查继续在既有 worker 中按相关事件和已有观察依据执行。

启动失败仅在原启动仍适用时阻塞；已 Running / Ready 的 Change 使用当前 Coordinator / 验收事实。验收是否可再执行由原资格、精确依据和原操作结果共同约束，普通 revision 变化只触发重新观察。未知效果沿原 ID 对账，同依据已知失败不能因刷新或 play 重发。

## 复审收敛

- 当前行仅显示领域等待、阶段与处理入口。上次托管失败折叠为历史，原始错误身份和检查结论不改写；不新增“最新错误”数据库状态或排序规则。
- 验收恢复打开 Change 原界面，删除托管 retry 命令与 Core 清等待重试方法。同依据失败不自动重放。
- Ready 选择跳过已观察项，避免最早等待项挡住后续项。Change 提交通知按任务失效资格缓存，包含不改变 revision 的 Human gate 解除；Queue 写回与 worker 结束不失效。
- 慢资格结果写入及最终 Prepare/Accept 受理在既有 writer 边界重读 stage、revision、Human gate 与活动事实。保留原 worker、原操作身份和失败恢复。
- Draft 在途工作使用现有 startup recovery/plan activity；不从历史失败推断启动仍活动。

## 验证与交付

邻近测试覆盖人工恢复、再次失败、旧失败展示、当前同依据拒绝、通知合并与空闲无观察。OpenSpec strict 与 Scenario coverage 和实际执行分别记录。实现后由独立 Agent CR，处理本任务相关发现，再审查 staged diff 并提交。原生 App / 真实 Agent 未执行时明确记录。
