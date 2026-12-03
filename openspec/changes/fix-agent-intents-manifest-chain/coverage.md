# 既有 Scenario 覆盖

| Current Requirement / Scenario | 验证入口 |
| --- | --- |
| 迁移步骤不可变且随拥有格式的发布物交付 / 发布兼容性能力 | Host 邻近 `agent_intents_manifest_connects_imports_and_published_version_to_current`；实际 App 的 `--sdable-storage-manifest` 经 `check-storage-compatibility.ts` 与 `check-tauri-bundle.ts` 校验 |
| 迁移步骤不可变且随拥有格式的发布物交付 / 已发布步骤被修改或迁移链缺失 | 既有 `quality/cases/scripts/storage-compatibility.test.ts` 的缺步、歧义、已发布合约变化拒绝；真实清单与发布锁比较 |
| 迁移步骤不可变且随拥有格式的发布物交付 / 新执行器取代旧目标转换 | 同一清单保留旧导入来源、步骤身份和数字相邻链；既有历史/可执行步骤分离测试 |
| 持久化数据具有独立版本与明确支持基线 / App 更新未改变数据格式 | 版本保持 4，转换实现与发布锁无改动；清单 diff 仅改变错误来源表示 |

无新增 Scenario 或 Catalog 身份。实际执行结果见 [验证记录](verification.md)；编译清单与打包检查不代表真实数据升级、原生 App 业务操作、真实 Agent 或 Human Accept。
