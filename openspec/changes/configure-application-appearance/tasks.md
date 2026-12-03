## Implementation
- [x] 新增外观偏好校验、投影、存储及恢复
- [x] 增加 Appearance 页面并移除 General 重复入口
- [x] 绑定主题、UI、聊天与代码消费范围
## Verification
- [x] 外观行为测试及作用范围浏览器验证
- [x] OpenSpec strict validation、Scenario coverage、相关测试与 TypeScript / Sass 构建
- [x] 审查仅本次 staged diff 并 commit；不推断 Human Accept

## App / Assistant 场景拓展
- [x] 扩展 delta 与 typography 作用域语义，保持 Current 不变
- [x] 分离配置、持久化与 token 投影，复用现有编辑器及校验
- [x] 浏览器验证双向隔离、刷新、主题切换、导入拒绝、恢复与存储错误重试
- [x] 运行 Spec、coverage、样式和实现检查，审查并独立 commit

## 输入与内容展示归属调整
- [x] 修改 delta：聊天仅拥有内容展示，输入与编辑归 App；设置名称改为聊天 / Chat
- [x] 复用既有 token 与偏好投影，删除 thread 级聊天投影及输入内容字体入口
- [x] 真实聊天输入、消息编辑和预览外观隔离；明暗、reload、reset、导入失败与恢复验证
- [x] 5 个浏览器场景、21 个合约测试、TypeScript、OpenSpec strict 与 Scenario coverage 通过

## 主题仅区分颜色
- [x] 字体、字重、字号按 App / 聊天共享，侧栏偏好不随主题切换；删除旧 theme 字段和 v2 读取
- [x] 主题导入、复制、恢复仅操作颜色，旧字段原子拒绝
- [x] 7 个外观浏览器场景、21 个外观及聊天合约测试、TypeScript、源文件大小、两个相关 Change 的 OpenSpec strict 与 Scenario coverage 通过
- [x] 检查浏览器截图与动画位置；真实 Provider 和原生应用视觉验收未执行

验证限制：全局 style policy 在 HEAD 已因 app.scss 既有底部遮罩使用裸 #000 失败；about-settings 合约在 HEAD 的 PreviewRuntimePanel 已无 services 标题处失败。本次未修改这些既有行为或放宽检查。

## 统一配置替换
- [x] 删除 App/聊天配置范围、assistant 持久化字段、独立样式节点及聊天 token 重声明
- [x] 新 v4 共享偏好拒绝旧 v3，更新失败恢复与共享渲染验证
- [x] 主题无外框、增高示意及紧凑预览

## 聊天视觉节奏与根字号
- [x] 将根 `rem` 基准与 UI 字号分离，并把依赖旧 4px 根字号的固定布局值改为显式尺寸
- [x] Regular 聊天内容视觉字重微调；“用时”与正文同字号且和分隔线拉开距离
- [x] 移除 composer 聚焦时的边框高亮，更新 delta、design、coverage 和浏览器验证
- [x] TypeScript、样式合约、OpenSpec strict、Scenario coverage、浏览器用例、Board 用例与前端生产构建通过

## 2026-09-26 完整主题投影（方案）

- [x] 明确完整语义投影、可读性拒绝、原始配置保留与恢复 Scenario
- [x] 收敛默认值目录与 Settings 色板，扩展既有投影 并保持 v4 字段
- [x] 实现完整候选校验、可修正输入和低对比度存储的显式恢复
- [x] 验证 contrast 边界、JSON 导入、未选中主题、reload、多窗口、系统配色、透明度和失败重试
- [x] 完成隔离原生开发实例及真实 Agent 定向场景；旧测试不作为本扩展通过依据
- [ ] 完成已安装发布应用及完整人工视觉矩阵；范围见 [验证记录](../unify-application-visual-system/verification.md)
