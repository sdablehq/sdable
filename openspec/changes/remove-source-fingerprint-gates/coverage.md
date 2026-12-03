# 本次验证边界

行为权威是本 Change 的三个 delta：`storage-compatibility`、`managed-json-persistence` 和 `release-verification`。Current Requirement 的未修改 Scenario 已完整继承；当前未推广 Current，也未声称原生 App、真实 Provider 或 Human Accept 已完成。

| 变化或继承责任 | 实际可执行证明 |
|---|---|
| 稳定迁移契约：源码或审计变化可接受，身份、owner、来源/目标及链变化仍拒绝 | `quality/cases/scripts/storage-compatibility.test.mjs`；Core `project_plan_rejects_incomplete_or_reordered_session_chains` 与 `old_audit_checksums_can_resume_pending_plans_with_the_same_step_contract`。 |
| 清单随实际发布物交付 | `quality/cases/scripts/storage-distribution.test.mjs` 执行导出器与 Bundle staging，检查步骤契约、实际 fixture、路径映射和只发布一次；`check-storage-compatibility.mjs --executable` 另核新编译 Host 的真实清单。 |
| 完成态正常打开保留旧审计值 | Core `historical_audit_variants_do_not_block_versioned_preparation_or_rewrite_rows`、`old_producer_outputs_prepare_read_and_reopen_without_rewriting_history`；Host application_storage 测试；Bundle storage-maintenance 测试。 |
| 未完成请求跨源码变化续做 | Core `old_audit_checksums_can_resume_pending_plans_with_the_same_step_contract`、`project_layout_accepts_a_resigned_request_with_an_old_audit_checksum`、App JSON managed tests；Host `completed_data_reopens_and_pending_resumes_with_old_audit_checksum`；Bundle pending receipt 契约拒绝与重试。 |
| 显式恢复及原数据身份 | Core `completed_backup_restore_uses_receipt_and_snapshot_not_historical_executor_bytes`、App JSON 的原请求恢复/篡改备份拒绝；Host `old_audit_checksum_does_not_block_verified_restore`。来源、备份、候选与目标的实际字节身份仍由维护发布边界核验。 |
| 不兼容旧请求中止、相邻升级与失败重试 | 保留 Core `storage_compatibility` 下 abort_upgrade、registered_upgrade_steps、runtime_v10、project_layout_v3、governance_history 与 publication_metadata 测试；不更改历史数据或原失败记录。 |
| 可变 JSON 冲突与提交恢复 | Rust managed_storage 和 Node managed-json 测试实际执行 revision/CAS、lease、完整解码、提交前失败、提交后不确定与重新协调；外部程序保留 revision 改写内容不再由重复 hash 检出。 |
| JSON owner | 使用既有 owner/lease 接口及编译检查。写入表达式 scanner、注册清单及其测试已删除，不引入新的源码扫描规则。审查声明 owner 的责任不冒充运行证据。 |
| 工程隔离与产物 | quality-boundary 测试含真实 rustc 生产编译；前端类型/构建及 bundle-chunks 检查实际 dist。source-size 与 native command contract 保持。 |
| Tilt notice 产物来源 | tilt-notices 测试读取真实二进制、build info、vendor 和 notice 内容完整性；清单格式变化不拒绝。没有新增依赖解析器或完整性扫描器。 |
| 测试目录与 Scenario | test-catalog 实际加载/校验目录、作用域选择和缺失场景投影。删除失去实际支撑的组绑定；新增无绑定地址由本次 coverage 对照明确列出，不补造广泛映射。 |

保留的前端单测提供它们实际调用/渲染范围内的部分证据。导航、完整界面交互及真实 Agent 行为须依赖对应浏览器、原生或 Provider 路径，不能由 helper 或组级通过替代。执行命令、结果、基线失败和未验证范围见 [verification.md](verification.md)。Current 1548 个 Scenario 中，可执行绑定缺口从 3 增至 36；本次新增的 33 个缺口逐项记录，不用更宽泛的绑定掩盖。
