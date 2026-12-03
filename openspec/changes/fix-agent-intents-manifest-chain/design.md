# 问题归集与修复边界

| 现象 | 触发与证据 | 根因与 owner | 修复及验证 |
| --- | --- | --- | --- |
| 打包提示 `managed:3` 缺迁移步骤 | 原命令稳定复现；实际二进制导出支持 `managed:3`，步骤却为 `3→4` | Host `storage_maintenance::manifest` 混用 JSON 检查标签与正式数字版本 | 来源列表与步骤起点共同取自同一个适配器的 `managed_source.version` |
| 新版本未显式支持上一发布版本 | 发布锁当前版本为 3；校验器要求新版 `supportedSources` 包含 3 | 同一投影错误遗漏数字版本 3 | 对真实编译清单执行原校验器，保留原发布锁 |
| 邻近测试未发现断链 | 原测试只比较标签、步骤数与 fixture 数 | 该生产者的契约测试没有证明可达性 | 验证每个声明来源到 Current 的唯一完整链，含缺步、歧义和循环的断言 |

JSON 适配器继续以 `managed:3` 识别旧文件；发布图使用其明确登记的数字版本 3。该修复只调整发布图的表示，不引入别名规则、额外迁移或第二执行器。旧 `raw:1` 和 `managed:2` 导入仍到版本 3，再接既有 `3→4`；SQLite row 的相邻升级继续使用现有 `StorageUpgradePackage`。

复用范围包括 `storage_maintenance/agent_intents.rs` 的适配器、`application_storage/agent_intents.rs` 的 SQLite 转换、`application_storage/sources.rs` 的历史导入，以及构建工具的清单校验。无需新增运行时机制，也不扩张到 Project 迁移链或其他 active Change。
