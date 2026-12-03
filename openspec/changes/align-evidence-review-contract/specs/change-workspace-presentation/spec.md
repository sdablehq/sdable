## MODIFIED Requirements

### Requirement: Change 使用稳定的详情讨论预览工作空间
系统 SHALL 提供固定顺序的详情、讨论、预览。预览 SHALL 只包含现有 Preview 及其控制，无 Service 时以中性说明呈现，不制造 Service 或 Preview Binding。用户切换同一 Change SHALL 保留已挂载的讨论、预览及详情现场，后台阶段更新 SHALL NOT 自动切换视图或二级导航。同一Change的R/E切换 SHALL 保留各自仍适用的选择、阅读位置、每R及整体审阅草稿，不因只渲染当前R丢失编辑owner。离开Change后MAY释放非持久现场；已保存的精确Candidate审阅草稿仍按原规则恢复。

#### Scenario: 切换后回到预览
- **WHEN** 用户从预览切到详情或讨论再返回
- **THEN** 同一 Preview 实例 SHALL 保留导航和页面状态，不因 Tab 切换重载

#### Scenario: 草稿与后台阶段变化
- **WHEN** 草稿尚无 Attempt 或后台进入 Running、Ready
- **THEN** 一级Tab SHALL 保持原位且当前选择保留；Draft的R平铺进入Running/Ready的R Tabs时保留同一对象的有效选择及草稿；无预览时明确说明
