## 运行与接纳
当前激活实例是托管开关的唯一来源。界面与自动认领读取同一实例状态。激活时在内存初始化为暂停。Play 成功提交授权后，开启发起请求的激活实例。Pause 和自动认领在该实例的同一准入边界排序。Pause 先完成，停止新认领；认领先完成，原操作继续结算。关闭时生命周期收回准入。迟到回调按原激活身份结算，只能更新所属实例。

暂停期间，队列按已提交的 Change 事件更新。每次认领重新读取 Change 阶段、资格、授权与容量。因此，人工推进后立即 Play，即使队列事件晚到，也不会重复推进。

## 写入位置
| 入口 | 实现 |
| --- | --- |
| 初始化 initial | 从 ProjectOrchestration 删除两个字段及默认值。 |
| Play | 保存授权，删除清空 pauseReason 的赋值。 |
| 手动 Pause | 将暂停分支移出 write_owned，直接更新本实例开关。 |
| 调度故障 failure | 关闭本实例开关并发布原结构化错误，删除异步补写。 |
| 项目关闭 projectClosed | 从 close_owned 删除整段暂停写入，继续 close_storage 和原关闭流程。 |
| 重启 restart | 删除暂停赋值，按原规则恢复 Advance、Continue 操作关联。 |

删除 pause_orchestration(project, reason) 及其调用。save_changes 和 HumanStart 结算统一通过 save_config 序列化持久配置。桌面按钮读取本实例开关，故障详情读取结构化错误。

## 数据升级
按 Project 库已确认的支持来源和施工时的库定义登记相邻迁移。复用 Host 维护入口，在同一事务中移除 orchestration_projects.record_json 的两个键并提交库版本。无配置记录时仅提交版本。新库直接创建目标格式。

## 移除收尾
沿原请求核对数据库关闭、排他交接、受管数据删除、Git 清理、注销登记、完成回执、释放排他、清除 removing 标记及终态发布。在 Completed 提交后、释放排他前注入失败，再执行同一请求。验收结果为原排他释放、removing 清除、终态可回读，数据删除和注销各执行一次。若重试提前返回且上述责任仍在，修复位置为原请求的 Completed 分支，只执行剩余收尾。