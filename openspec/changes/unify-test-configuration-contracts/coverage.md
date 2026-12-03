# Coverage

本 Change 不改变产品 Scenario，复用 Current release-verification 与相关 active Change 的冻结、实际结果、owner 供给和测试集约束。删除源码形状测试会减少工程检查及部分 Scenario 的关联证据；删除清单和 coverage 差量必须以实际 Catalog 逐项记录，不能将现有 50 missing / 10 stale 刷新为通过。

编译和类型检查仅证明静态接线；fixture 行为、冻结消费、失败与恢复须以实际运行证明。原生 UI、真实 Agent、安装 App 与发布证据独立记录。

第一批实际移除 81 条 Catalog 关联：agent-brand-marks 6、chat-governance 35、markdown-rendering 19、about-settings 21，精确元组与原因见 removed-coverage.json。Catalog 中 3 个删除文件入口已去除，剩余步骤仍有可执行文件；50 个 Definition 身份、testSets 与历史 scenarioBasis 未改变。实际重算 fast 为 20 Definitions / 1002 Scenarios / missing 0 / stale 0；full 为 50 Definitions / 1676 Current Scenarios / missing 59 / stale 10。full missing 从 50 增至 59，按真实缺口保留。广泛的 Definition 关联仍不能逐条证明保留用例执行了每个 Scenario；本批仅清理与被删源码断言直接相关的关联，不重造历史覆盖。

第二批未修改 Catalog，实际重算仍为 fast missing 0/stale 0，full missing 59/stale 10。真实模块编译不会增加 Scenario 执行证明；分组浏览器未通过项与材料缺口见 configuration-verification.md。

第三批及最终 fast：类型和装配修复没有新增或删除 Scenario 关联。fast 20/20 Definitions 实际执行，15 passed / 5 failed，原子用例（case 粒度）342 passed / 5 failed，另有 4 个 step 粒度结果 passed；caseResults 合计 346 passed / 5 failed；这与 coverage 的 missing/stale 是不同事实。full 仍 missing 59/stale 10，未运行全量矩阵。
