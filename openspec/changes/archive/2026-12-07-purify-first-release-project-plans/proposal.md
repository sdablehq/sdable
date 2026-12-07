## Why

正式版新建 Project 仍包含开发期方案关系、执行以及两个子域格式历史表。当前提交入口不会产生旧执行，Host 却在打开、关闭时访问这些表。

## What Changes

首发 Project 直接建立正式布局，删除开发期记录的生产、回读、恢复和迁移要求。现行方案提交、确认命令重放、修订准备、临时材料的中断恢复继续由各自的 owner 执行。已有开发库按非当前布局拒绝。

退役范围按原职责分组。

| 原职责 | 退役的 Project SQLite 表 |
| --- | --- |
| 子域格式历史 | `authority_storage_format_history`、`session_storage_format_history` |
| 会话起草的方案、请求、提案归属及准备 | `definition_plans`、`definition_plan_requests`、`definition_plan_proposal_owners`、`definition_plan_preparations` |
| 旧方案版本绑定 | `definition_plan_version_bindings` |
| 独立起草执行与提交 | `definition_plan_executions`、`definition_plan_execution_submissions` |

`definition_preparation_reservations` 仍由当前 Change 修订准备写入和读取，只删除旧方案专用列。当前 Project 方案、版本、确认、回执和材料代次仍在所属 Project 库中保存。

## Impact

影响 Core Project 建库与 Session 存储、Host 项目恢复、退出探针。此首发决策取代旧方案变更中的开发期转换与恢复安排。
