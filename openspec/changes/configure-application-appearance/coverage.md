# Scenario coverage

| Scenario | 验证 |
| --- | --- |
| Human 配置两个主题 / Human 保存与恢复设置 / Human 配置共享外观 | appearance.spec.ts 验证根 UI、真实聊天、输入/编辑、明暗模式及刷新持久化共享同一配置；theme-storage.test.ts 与 appearance.spec.ts 覆盖读取失败保留原值、显式重读按持久值恢复、写失败保留待重试修改；旧 v3 配置失效。 |
| Human 导入或复制主题 / 主题只导入和恢复颜色 | appearance.test.ts、appearance.spec.ts 验证非法导入、主题复制、颜色原子更新及存储/剪贴板失败恢复。 |
| Human 改变聊天内容字体 / Human 改变字号 | appearance.spec.ts 验证内容、代码字体语义、默认内容字重、共享 UI 基线及独立的根 `rem` 基准；chat-turn-presentation.spec.ts 验证“用时”与正文同字号且和分隔线有可见间距。 |
| Human 调整辅助外观 / Human 预览外观 | appearance.spec.ts 验证系统动态偏好、指针、侧栏、主题无外框、增高示意及 composer 聚焦时保持当前主题的普通边框与表面层级。 |

真实组件与 mock Provider 输入；不声称安装桌面或真实 Provider 验收。

## 2026-09-26 新增场景（实现验证）

| Scenario | 验证 | 状态 |
| --- | --- | --- |
| Human 自定义主题并调整对比度 | appearance.test / appearance.spec；0/50/100、两种 mode、完整角色差异、色板与默认值一致、坏组合原子拒绝与草稿保留 | 本轮合约及浏览器通过 |
| Human 读取不再满足可读性的已保存主题 | 预置低对比度 v4；显式默认投影提示、原值查看 / 复制 / 修正、另一主题和字体保留、重试不覆盖原值 | 本轮合约及浏览器通过 |
| Human 在多窗口和系统配色间恢复设置 | system / storage / reload；跨窗口共享同一值、无冲突字段合并且不丢失本地待重试修改，状态保留，写失败与显式重试，单主题恢复不影响另一主题 | 本轮浏览器通过 |
| Human 使用半透明侧栏 | 黑 / 白端点最坏情况及实际合成背景、系统减少透明度、无可行半透明值时实色与说明、偏好保留和配色修正后恢复、Preview 隔离 | 本轮合约及浏览器通过 |
| Human 恢复默认字号 | 既有默认 14px / 12px 与独立代码字号在双主题中保持 | 本轮浏览器回归通过 |
| 内容接近聊天视口下边界 | 双主题底部 32px 透明度渐隐、末条完全可读、Composer 不受影响 | 本轮浏览器回归通过 |

原有“Human 导入或复制主题”补测语义不合法的完整 JSON，不只检查字段语法。默认 / 自定义文字和表面门槛遵循 [visual-system coverage](../unify-application-visual-system/coverage.md)。上述扩展由本轮新增 / 修改测试验证；原生开发实例与已安装应用的边界见 [验证记录](../unify-application-visual-system/verification.md)，不使用旧结果代替新场景。
