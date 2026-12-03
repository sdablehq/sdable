# 方案验证记录

本记录对应首版方案提交 fca784c3，保留当时的校验范围。用户反馈后的资源边界与升级资格修订见 [revision-verification.md](revision-verification.md)，当前产品验收计划以 [coverage.md](coverage.md) 为准。

执行日期：2026-10-02。范围为 Preview 独立回收与单版本 Bundle 交付的 Proposed 文档；本轮未施工产品代码，未操作真实 Preview、Bundle 或项目数据。

## 实际检查与结果

| 检查 | 实际结果 | 证据边界 |
| --- | --- | --- |
| `OPENSPEC_TELEMETRY=0 openspec validate guard-preview-bundle-uninstall --strict --no-interactive` | 通过 | 主 Change 差量结构合法，不证明实现 |
| 同一命令检查 `clarify-preview-runtime-configuration` | 通过 | 配置差量与本方案协调 |
| 同一命令检查 `encapsulate-tilt-supervision` | 通过 | 监督设计衔接；未实现新增回收 |
| 同一命令检查 `unify-managed-process-execution` | 通过 | 保持退出策略及进程 owner 边界 |
| 一次性只读检查 Proposed Requirement / Scenario 与 coverage 行 | 67 / 67，缺失、额外与重复均为 0 | 主 Change 57，协调配置 10；是计划完整性，全部产品验收待执行 |
| MODIFIED Requirement 对照 Current | 8 个 Requirement 的 30 个原 Scenario 身份全部保留 | 主 Change 28，协调配置 2；目标行为变化已在 delta 表达，未删除未受影响场景 |
| 对照本轮修改前 active delta | 原卸载保护 4 个、冻结配置 9 个 Scenario 身份全部保留 | 保留历史映射与测试结果，不将其冒充新语义证据 |
| 受影响 Current SHA-256 与 Git diff 核对 | Current 未改，原三份 Current 摘要一致，Current Catalog 未改 | 没有推广、归档或建立第二行为规范 |
| 内部相对链接及改动文件范围 | 通过；全部改动位于四个相关 `openspec/changes/` 目录的 Markdown 文件 | 无行为源码、运行数据、安装材料或测试实现改动 |
| Current Catalog `validateDefinitions` / `validateCatalog` | 结构错误 0；1548 Scenarios / 39 Definitions / 2 Sets；36 needsMaintenance | 与本轮开始时一致；不能宣称 Current coverage 全部通过 |
| `git diff --check` 及提交前 staged diff 审查 | 通过 | 仅方案及关联文档，历史验证记录未重写为本轮结果 |

只读完整性检查按能力、Requirement、Scenario 三段身份解析四份 delta 与 coverage，比较 MODIFIED 对应 Current 及修改前 active Scenario，逐一核对相对链接、Current 摘要和 Git 路径范围。它是本次文档验证，未新增运行时门禁或冻结源码清单。

Catalog 实际调用：

```js
const { loadCatalog, validateDefinitions } = await import("./quality/catalog/repository.ts");
const { validateCatalog } = await import("./quality/catalog-preflight.ts");
const { catalog } = loadCatalog();
validateDefinitions(catalog);
validateCatalog({ catalog });
```

## 已知基线与未验证范围

- Current Catalog 的 36 项 needsMaintenance 在本轮开始时已经存在，数量未变化；它们不阻止方案文档交付，本轮未进一步调查或修改。
- 本轮不运行 Rust、前端或 Provider 产品测试：没有产品实现变更。历史卸载保护的实际执行结果继续保存在 [verification.md](verification.md)。
- 缺包原生回收、真实 Agent、容器实例回收、数据转换、并发升级和故障恢复均尚未验证，必须按 [coverage.md](coverage.md) 和 [tasks.md](tasks.md) 取得实际证据。
- 未向 Current 推广，也未产生 SDable 生命周期迁移、Human Definition 确认、Ready、Accept、合并或发布。方案 commit 仅收束本轮文档。
