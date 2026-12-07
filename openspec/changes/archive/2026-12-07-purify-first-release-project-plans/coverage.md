| Scenario | 执行证据 |
| --- | --- |
| 空环境直接建当前格式 | 通过 Core 的 `ProjectDatabase::create` 新建隔离 Project，运行空项目校验并只读重开。实测 73 张非 SQLite 内部表，退役的 9 张均不存在，外键检查无违例。 |
| 非当前格式拒绝并保留原件 | 对包含这 9 张表和实际旧记录的开发库调用 `ProjectDatabase::open_read`，返回布局不符诊断。Core `project_storage::` 的 39 项测试通过，覆盖正常重开、非当前格式拒绝和原件保留。 |
| 已保存方案的新版本分别确认 | Core `session::definition_` 的 26 项测试通过，覆盖项目方案持久化、确认、回执重读、修订准备和材料恢复。 |
| 强制退出后仅回收已证明归属的空闲残留；清理与下一次进入并发 | Host `commands::definition_materials::temporary::` 的 44 项测试通过。现行方案提交与材料恢复 2 项、ACP 进程所有权 8 项通过。 |

两个相关 active Change 均通过 OpenSpec 严格校验。Scenario coverage 矩阵将正式格式的三个场景映射到 Core。矩阵对上述方案确认与临时材料场景只列出 full 计划，具体执行证据取自本次定向测试。

原生 Host 退出探针首次因缺少 `SDABLE_TEST_RESOURCES` 在初始化阶段退出。提供仓库已构建的桌面资源及 Node 后，`--plan-material-exit` 与 `--plan-material-exit-retry` 都通过。两次均观察到 Project 进入 Inactive 并清除材料。重试用例另验证首次因未知材料受阻、原代次和退出请求保留、障碍移除后用同一请求完成。两项探针都没有创建窗口或调用真实 Agent。

用本次编译的 Host 导出存储发布清单并与仓库发布基线比对，13 种格式通过；`project.layout` 为正式 v1，开发期导入来源和迁移步骤均为空。本次未运行安装包 GUI 或真实 Provider 端到端验证。
