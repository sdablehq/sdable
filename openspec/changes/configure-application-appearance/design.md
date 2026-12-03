# 统一外观偏好

useTheme 拥有唯一 Appearance，保存于 sdable.appearance.v4；旧 v3 双配置、v2 和更早配置不读取或迁移。根节点投影共享颜色和字体变量，删除聊天容器 token 重声明和动态 style 节点。主题仍按明暗独立颜色，字体与辅助偏好共享。内容与代码字体按语义消费者应用，输入和编辑使用统一 UI 字体。

主题选择不使用 SettingsGroup 外框；三个示意图增高。实时预览使用真实聊天样式，composer 聚焦时保持当前主题的普通边框与表面层级；文本型 input、textarea、select、contenteditable 及其包裹区域的平面焦点以 [application-visual-system Current](../../specs/application-visual-system/spec.md#requirement-host-input-focus-remains-flat) 为准，checkbox、radio、range、color、按钮与链接保留中性键盘焦点。非法导入、存储及剪贴板失败沿用可见错误和显式重试。

## 2026-09-26 明暗主题投影扩展（实现）

默认值目录、完整角色派生、可读性门槛与失败恢复遵循 [统一视觉方案](../unify-application-visual-system/design.md) 及本 Change 新增的“自定义配色保留完整语义角色与可恢复性” Requirement。保留 v4 字段，扩展既有 appearanceVariables / useTheme 责任；card 与 widget 不再压成同一底色，accent 不再修改焦点，Settings 不再重复默认三色。

候选验证、原值保留、可修正输入和透明度投影已实现。`theme-colors.ts` 统一默认值、完整颜色投影与语义校验，`themeStorage.ts` 只处理既有 v4 存储边界；`useTheme` 保持唯一配置拥有者。CSS 默认角色由样式合约与同一目录逐值比对。

结构非法或读取失败时，未读取值不自动写回；重新读取以存储内容为准，仅明确全部恢复才可替换。写入失败保留待重试修改，storage 事件只合并无冲突字段；主题切换只写模式，不改写原始颜色。单字段编辑基于最新完整候选组装，避免失焦和连续操作覆盖先前更新。

本轮验证与范围见 [统一视觉验证记录](../unify-application-visual-system/verification.md)。
