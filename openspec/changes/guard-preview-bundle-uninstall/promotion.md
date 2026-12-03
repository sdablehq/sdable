# 运行占用 Requirement 有界推广（2026-10-15）

## 授权与范围

用户在已披露三组29条 Host 测试编译诊断、既有 source-size `include!` 失败以及原生/真实 Agent 未执行后，明确要求“合并init并推广current”。本次据此进行带记录的工程收束；保留失败和未验证层，不修基线、不重跑已知失败，不将授权解释为测试通过或 Human Accept。

隔离工作树基线已由主 Agent fast-forward 至 `e8ec57bed78107733dd905914a67858a7fc2b9f2`，本任务原修复保留，无冲突。本记录编写时实现者未执行 commit/merge；提交与 init 集成由主 Agent 收束。

仅推广 `managed-component-delivery / Bundle 卸载资格由 Host 运行占用投影` 完整 Requirement，共7条 Scenario：

1. 并行占用查询不争用资源写租约。
2. 跨记录观察变化和真实读取失败。
3. 使用中的 Preview 禁用所有卸载入口。
4. 停止完成后释放占用。
5. 旧全局运行目录不参与 Bundle 占用。
6. 项目资源和失败恢复保留所需版本。
7. 旧页面请求和并发启动不能绕过保护。

完整正文从 active delta 移至 [Current](../../specs/managed-component-delivery/spec.md)，不改其内容；Current 原有 Requirement/Scenario 字节保持，仅更新 Purpose 并插入本 Requirement。推广前完整块保存在忽略目录 `.runtime/preview-query-lock-validation/promoted-requirement-before.md`，用于字节比对，本次2条新 Scenario 不依赖 HEAD 历史重建。

[剩余 delta](specs/managed-component-delivery/spec.md) 继续 active，不整体归档。无占用升级、安装活动版本、材料退役恢复和其他尚未闭合的生命周期继续 Proposed。Current 既有“清理失败恢复原安装”讲的是安装材料清理；此次“运行清理完成才释放占用”讲的是运行资源清理与管理资格，两者责任不同，本次不扩展推广安装/卸载提交恢复语义。剩余升级条款复用已 Current 的统一占用规则，不复制第二规则。

## Catalog 的最小维护

现有 Catalog 没有这7条 Scenario 的精确绑定。只为本次2条新增 Scenario 追加既有 `core` 定义的 binding，使用 `reviewScenarioBasis` 仅维护这2条，再由 `saveCatalog` 以原 revision compare-and-swap 发布。未替换全局 scenarioBasis、增加 runner 或改动其他定义/绑定。

- 并行查询：`settlement::tests::parallel_queries_read_committed_state_while_resource_writer_is_held` 与 `service_bundle::recovery_tests::concurrent_bundle_occupancy_queries_do_not_acquire_resource_writer`。
- 跨记录变化/读取失败：`settlement::tests` 中的其余3项邻近契约用例。

这仅登记真实存在的测试设计及 Catalog 原生发现路径；Host 编译仍被基线阻塞，不能当作执行证据。另5条 Scenario 有历史验证记录和部分现存 `bundle_usage` 用例线索，但尚未完成本轮完整 Settings/交付路径精确映射，因此保留 Current projection 的缺失绑定/维护项，不用宽泛套件绑定制造全覆盖。

## 验证与证据层

本轮只执行指定 Current 与剩余 Change 的 strict 结构校验、Scenario coverage、受控 Catalog 变化核对、字节/内部链接/内容范围检查及 `git diff --check`。原始日志保存在工作树 `.runtime/preview-query-lock-validation/promotion-*.log`。最终结果追加在本文下方。

原修复生产 Host `cargo check` 已通过；Host 新测试、原 owner/Provider/冻结配置及升级卸载并发回归未实际运行，三组29条基线编译诊断保持。全局 source-size 旧 `lib.rs:658 include!` 失败保持；触及文件规模、格式及 diff 检查的原结果见 query-lock-verification.md（内部记录未随公开源码发布）。不重复运行已知失败，不改断言、装配或规则绕过。

主 Agent 源码核验与独立 CR 已完成原修复范围审查，发现的命令短路及测试 DTO/借用/错误代码接线问题已修复复核，最终无新可操作 P1/P2；本轮推广另行独立 CR。静态审查不替代执行。未运行已安装原生 App、真实 Agent、完整仓库测试、发布检查或 Human Accept；Current 推广和 Git 工程收束不补足这些证据。


## 本轮实际校验结果

- 指定 Current `managed-component-delivery` strict：通过；剩余 active `guard-preview-bundle-uninstall` strict：通过。
- 完整1 Requirement / 7 Scenario 块与迁移前保存字节一致，原 Current 11个 Requirement 条款保持原样，无重复 active Requirement。
- 本能力 Current 现为12个 Requirement / 39个 Scenario；全仓 Current 为1738个 Scenario。
- Catalog 仅2条精确 core binding与对应 scenarioBasis改变，其余字段与维护前完全相等；本轮完整 Requirement 仍有5条精确映射缺口。
- coverage 命令通过并输出矩阵，不代表测试运行或全部维护通过。Catalog projection含历史移除项共1748行：143条 needsMaintenance、111条 missingTests；其中10条为removed，所以该行数不是 Current Scenario总数。
- 7份本次 Markdown的相对文件链接检查通过；完整块、既有Current、Catalog无关字段检查通过；最终 `git diff --check` 通过。原始结果见 `promotion-content.log`、`promotion-counts.log`、`promotion-catalog.log`及strict/coverage日志。

受控维护生成的 `quality/catalog/definitions.json.lock` 是 writer lease 的稳定侧车文件；维护进程退出后 `lsof` 未发现持有者。实现明确要求稳定锁路径在释放/崩溃后保留，该侧车为本次 Catalog 受控维护生成的本地稳定锁，保留且不提交；主 Agent 按明确16个源码/文档文件暂存，不修改 Git exclude。它不代表活动写租约。


最终推广的主 Agent 源码核验与独立 CR 已完成，无新的可操作 P1/P2。本次提交收束实现与 Current 推广；提交与 init 快进身份由 Git 记录，不替代仍未执行的行为验收。
