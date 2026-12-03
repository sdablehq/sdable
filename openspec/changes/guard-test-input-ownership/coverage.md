# 覆盖与验证责任

| 现有依据 | 本轮验证 |
| --- | --- |
| release-verification / Release 验证将行为绑定到执行 / 工程检查没有产品 Scenario | 复用 catalog-integrity、core-authority 工程策略；无新产品 Requirement |
| build-test-workbench / 测试工程和正式产物有明确边界 / 迁移与产物检查、源码错误在昂贵构建前发现 | 入口存在性正反例、Rust include 编译、测试边界检查 |
| build-test-workbench / 执行冻结材料并保留真实原子结果 / 运行期间继续编辑 | 现有 Catalog Run 冻结与回执；旧材料保持 |
| storage-compatibility / 独立存储对象通过 Host 统一接口逐版本升级 / 从任一支持版本逐步到达目标、单步失败停在最近完整版本、提交完成但调用响应丢失 | 既有 Core/Host 迁移测试，固定相邻版本与真实恢复路径 |
| storage-compatibility / Completed SQLite history is independent of the current executable / Supported predecessor histories remain verifiable | 历史 fixtures/provenance 保留，当前目标取 owner 声明 |
| refine-change-history-projection / 历史格式验证不随目标版本漂移 | 历史 v6/runtime10 与当前读取分开，物化基线清理与业务事实保留分别断言 |
| 当前 Change history Action 类型与失败身份 | Core producer、Host persistence/response 原有行为断言 |

关联不等于执行，具体命令、材料、结果和剩余缺口在 verification.md 中逐项记录。原生 App 和真实 Agent 路径独立记录。

独立审查修正补充：Catalog 参数正反例仍归属 catalog-integrity 工程策略；真实命令退出、校验和保存分别检查，不用成功退出代替入口存在性。layout-v7 的重放断言对齐实际 current 副本，直接覆盖 refine-change-history-projection 的“基线之前的已完成删除重放”及相关重新打开路径。无新增 Requirement、Scenario 或 Current 推广。
