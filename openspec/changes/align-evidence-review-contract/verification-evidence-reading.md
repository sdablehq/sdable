# Evidence 阅读契约的规范验证

日期：2026-10-13。范围：仅 Proposed Spec、设计、tasks 与 coverage；不修改产品源码、Current 或真实数据。

## 工程边界

- 基线：init 的 `d58d9a5af293c048d72289fbe2126bdd1a715563`。
- 隔离分支：`codex/evidence-reading-spec`；本次提交不包含其他工作区的并发改动。
- 修改现有 align-evidence-review-contract，并在 unify-domain-content-rendering 同步共享摘要语义，没有新建第二行为来源。
- 提交是外部 manual-governed 工程收束，不是 SDable Definition 确认、Ready、Human Accept、Current 推广或发布；没有执行物理材料清理。

## 已执行的规范校验

CLI 来自主 checkout 已准备的 `apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js`；运行 cwd 为本隔离 worktree。执行参数：

```text
validate align-evidence-review-contract --type change --strict --json --no-interactive
validate unify-domain-content-rendering --type change --strict --json --no-interactive
```

两个 Change 均 exit 0、valid=true、issues=[]。agent-activity-presentation 的 Current 完整条款同步后，已再次对 align-evidence-review-contract 执行同样严格校验并通过；另一 Change 的 spec 在其通过后未再修改。

本轮 inline 只读检查按 Git HEAD 与本轮 delta 的完整 Requirement 对比，并解析逐 Scenario 地址，与 coverage-evidence-reading.md 逐行核对：

| 检查 | 结果与范围 |
| --- | --- |
| 本轮 Requirement 与覆盖地址 | 22 个新增/修改 Requirement，107 个唯一 Scenario 地址，精确覆盖且无多余映射；其中 103 个属于主 Change，4 个属于共享内容同步 |
| Active 原场景保留 | 旧 active delta 的 Requirement 和 Scenario 名称均保留，修改语义在同一条款中表达 |
| Current 完整修改 | 新纳入 MODIFIED 的 Current Requirement 保留所有原 Scenario，没有以摘抄替代完整条款 |
| Active 同名归属 | 本轮 22 个 Requirement 与其他 active delta 同 capability/Requirement 重叠数为 0；不含 archive 历史快照 |
| 变更范围 | 仅 openspec/changes 下文件；Current、产品源码和真实数据未修改 |
| 文档链接与最终 diff | 14 个本轮 Markdown 文件，本轮新增相对链接均可解析；文件结尾与 git diff --check 通过。既有本地产物缺失边界见下文 |

这 107 行是计划覆盖，不是 107 个已运行测试。旧任务勾选和旧测试结果只属于此前契约；本轮所有产品层验证保持未执行。

检查过程曾受只读 shell 的 here-document 临时文件限制；改在获授权验证范围执行。首次临时脚本的标题正则跨行导致误报，修正为单行标题解析后重新检查通过；未为消除误报改动任何产品场景或降低校验条件。

## 产品验证边界

本轮没有实现 summary、删除 admission、材料投影或 UI 变更，也没有执行 Core、Host、组件、Catalog、原生 App、真实 Agent 或迁移测试。没有修改数据版本登记或运行转换。上述路径按 [coverage](coverage-evidence-reading.md) 和 [tasks](tasks.md) 待施工、执行与记录；严格 Spec 校验不代表这些路径已通过。

旧历史事实需要保存在哪里、实际相邻转换版本及生产 Schema 的接线，以施工时实际 owner 和登记链核对为准；不能用本轮计划证明旧数据已转换或恢复已经验证。

## 既有本地产物链接的边界

全量检查遇到主 coverage 中 10 处历史 `.test-results/` 或 `.runtime/` 产物链接，在本隔离 worktree 内没有对应文件；逐项与 HEAD 对比确认全部为本轮前已有链接。它们涉及此前日志、截图和诊断结果，不是本轮新增文档。本轮没有复制、重建、删除或改写这些历史证据，也不据此宣称已重新核实旧测试。新增文档链接全部通过，这一非阻塞限制不影响本次 Spec 结构与计划检查。
