# 验证记录

本 Change 经外部工具及手工验收，不代表 Core Ready、Human Accept、Current 推广、合并或发布。显式 retry 沿用原有路径；在途 owner 可能被重复请求，35 秒超时后的 Human 决定和 force 分支未做真实原生验证。

## 真实数据、原生和 Agent

真实 Project 的 v30→31 升级完成，维护请求 completed，9 个 Definition legacy owner 全部 retired、ignoreUpdated=true；SQLite integrity_check 为 ok、foreign_key_check 为 0。升级时核对的 17 项原有业务数据均保留，包括 61 Changes、445 Sessions、1210 Turns、3533 Session commands、687 Authority commands、209 effects、5380 anchors、60 preparations、78 proposals、53 reviews、51 saves、2791 delegated facts、2226 pending delegated messages 与 445 queues；pending Actions 和 followups 均为 0。60 个新 Definition plans 覆盖原有 60 Session，identity digest 为 `d5e3b2c4fd8142dbd8eff0563e4c420fd256e7b628498b4872e17cd32fa3f520`。真实来源没有 Prepared receipt，不能证明 v30 + Prepared 的 Host 组合。

升级后首次载入出现 20513。经 Human 明确授权追加修复后，父验收沿用主 App 现有 test 构建配置（package `--env test`）重建 package，exit 0；source/artifact quality 与 bundlecheck 均通过（6 种 storage format），二进制 SHA-256 为 `0e117b23d8d640926f62c41a40ba05e64200bdcfbc1b822b5451ec99e217be6f`。2026-10-27 21:30:10（Asia/Shanghai，UTC+08:00） 正式 App 启动后 Project 正常进入看板，无 20513。与重启恢复前 v31 快照逐行比较，10 张 Definition 表均相同：60 plans、36 plan preparations、34 bindings、0 reservations、0 material generations、60 legacy preparations、53 proposal materials、78 proposals、53 reviews、51 saves。恢复按既有规则为 4 个无 Turn child 记录当前重启失败，原 445 Session 中其余 441 不变，其他原业务表均保留；真实数据没有非空 reservation。

父验收通过原生界面新建一条明确命名的验收讨论，真实 Codex 回复“原生验收连接已就绪”，随后执行 `sleep 30`，两次 Turn 均 completed。21:33:25.035（Asia/Shanghai） 发起原生 CmdQ，21:33:27.507127（Asia/Shanghai） 观察到 App 退出，预先捕获的 23 个进程（含 Provider）全部退出。此时等待已结束，是空闲已连接退出；退出后原 445 Session 字段均未改变，原业务事实保留。

21:34:59（Asia/Shanghai） 再次启动并正常打开 Project，恢复同一 Agent 历史。发送 `sleep 120` 后，界面显示会话运行中且观察到 sleep 进程；21:36:47.806（Asia/Shanghai） 发起 CmdQ 时等待仍在运行，21:36:50.547421（Asia/Shanghai） 观察到 App 和捕获的 16 个进程全部退出。2.741 秒是工具请求到观察的时间，不是精确本机事件延迟。该 Turn 已保存为 interrupted/terminal，Session disconnected，未完成 Turn 为 0；原 445 Session 字段及 4 个 child 失败保持不变。

21:38:29.595（Asia/Shanghai） 再次启动并正常打开 Project，App 留在可用看板。与活动 Agent 退出后对比，全部 446 Session 字段、17 项核对表与 60 plan identity 一致；10 张 Definition 表仍逐行等于 v31 修复前快照。本次真实 Agent 只新增验收讨论一条及 3 个 Turn（2 completed、1 interrupted），予以保留。未验证真实 Preview 窗口释放、child Agent 委派或非空 reservation。期间出现ResizeObserver loop 通知，未阻塞；早期失败阶段出现 90506 通知，均未扩展处理。

## 定向检查与复核

- Core `v30_git_recovery_reads_original_business_fences_without_opening_old_data` 与 Host `prepared_core_receipt_readback_restricts_shared_repository_and_missing_workspace` 各 1 passed，分别证明 v30 + BackedUp 恢复投影与 Current fixture 的真实 Git Prepared fence；不是同一 Host 组合。
- Core `project_stop_candidates_preserve_unfinished_facts_without_selecting_history` 1 passed；Host `project_stop_preserves_finished_child_queue_while_stopping_pending_sibling`、`project_stop_racing_creation_closes_admission_and_stops_every_accepted_child`、`project_stop_settles_durable_children_before_closing_session_owner` 各 1 passed；竞态测试执行 12 次交错。`idle_reclamation::tests` 12 passed。
- Core `disconnected_observation_preserves_child_start_failure` 与 Host `failed_initial_then_finished_followup_rejects_late_initial_after_reopen`、`repeated_exact_initial_stop_preserves_child_queue_and_result` 各 1 passed。初始 Turn 防重保护已收束 child 不被迟到原派发复活，合法 follow-up 仍可接纳。
- Core `restart_load_preserves_plan_and_reservation_while_reconciling_session` 修改前复现原 Definition plan 工作集错误，修后 1 passed，覆盖非空 preparation、reservation 与二次读取；既有 `plan_scope_and_generation_settlement_survive_reopen` 1 passed，保留 stale 工作集拒绝。
- Host `control_plane::exit::coordinator::tests` 19 passed；源码检查确认自动 watcher、专属 Preview 重扫及 watcher 私有 API 零残留。`node quality/run-test-plan.ts coverage` 仅生成 Current Scenario 映射，不执行测试。未运行完整 Core、Host 或前端测试套件。
- 收窄后的实现与 20513 修复分别经独立只读 CR，均无新增阻塞 finding；复核者未重复执行测试。

## 失败与收窄历史

Host 原迟到 initial 准入测试曾两次失败，保留断言后修复；裸 Host cargo check 因缺少构建配置被拒，改用 test build-context。终态展示 receipt 的测试期望经 Current 检查修正；idle fixture 移动曾产生 E0424；收窄后测试调用曾产生 E0061，均修正并复测。20513 回归增强 fixture 曾将 preparation 写在 reservation 之前，触发原准入拒绝，调整顺序后通过。

先前原 owner 轮次与共享关闭扩展按 Human 最小范围决定撤销，其测试和探针不作为当前方案证据；相关私有备份不纳入提交。旧方案打包曾由父验收主动中断（exit 130）。随后首次 package 链接报 arm64 Undefined symbols（exit 1）；父验收仅清理 dry-run 确认的 sdable-core release 产物后重建成功，未证明链接失败的根因。早期 20513 状态下两次原生退出亦成功，但不能代替上述修复后的验收。
