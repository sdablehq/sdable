# Tasks

## Spec 与权威

- [x] 修改相关 Appearance 与 Typography delta，明确 14px 默认 UI 与语义角色
- [x] 建立宿主全局基础值、组件类型规则及场景 coverage

## 实现

- [x] 收敛全局 token、Appearance 默认值和共用组件样式
- [x] 清理宿主界面的孤立圆角、字号、阴影、动效与重复间距
- [x] 扩大样式合约至所有宿主样式，并定义可解释的几何例外

## 验证与收口

- [x] 运行 OpenSpec strict、Scenario coverage、样式合约和相关测试
- [x] 检查浅色、深色、字号上下限及窄窗口真实渲染
- [x] 审查 staged diff 并以单一任务 commit 收束；不推断 Human Accept

## 2026-09-24 操作焦点与位置扩展

- [x] 补充容器操作语义、退出去重及对应 Scenario/coverage
- [x] 复用既有按钮与容器，收敛弹窗、确认区和新建 Change 表单的重复入口
- [x] 验证 OpenSpec、Scenario coverage、样式、受影响浏览器场景和构建
- [x] 审查仅含本次修改的 staged diff 并独立 commit

## 2026-09-25 语义表面统一

- [x] 统一表面职责、投影等级与相关 Detail delta
- [x] 收敛共享 token/mixin 并删除旧投影入口
- [x] 完成 Detail、Board、Chat、Settings 与宿主浮层应用
- [x] 完成 Spec、coverage、实现及明暗/窄窗口渲染验证
- [x] 审查独立补丁并以本任务 commit 收束

## 2026-09-26 明暗主题完整方案

以下方案、实现与验证勾选分别对应各自已记录的工作；此前完成项与测试对应此前实现。剩余人工矩阵及 Current 推广仍独立处理。

- [x] 审查 Codex 截图、现有角色与成熟设计系统，建立明暗主题方案及候选色板
- [x] 修改 visual-system / appearance delta，并同步 Detail / Discussion 的主题表面表述及 Current 导航 Requirement 的完整 delta
- [x] 建立文字、焦点、相邻表面、自定义颜色、失败恢复和原生 / Agent 路径的待执行矩阵
- [x] 完成方案的 strict / coverage 映射 / 内部链接 / 候选色对检查及交互样例浏览器检查
- [x] 在 Appearance 边界收敛默认值与完整语义投影，接入原子校验与可恢复设置
- [x] 删除 dark 装饰性阴影和 accent→focus 耦合，迁移共用表面及所有宿主消费者
- [x] 补齐默认 / 自定义的配色合约、失败恢复测试和生产 CSS 双主题浏览器场景
- [x] 完成隔离 Tauri 开发实例与真实 Agent 路径检查，记录证据和剩余限制
- [ ] 完成已安装发布应用的全页面、多窗口及系统辅助偏好人工观察
- [ ] 所有新门槛通过后审查工程收束；根据明确生命周期决定另行推广 Current，不推断 Human Accept

本轮工程收束与完整视觉验收分开记录。实现、自动检查和原生开发实例证据见 [verification.md](verification.md)；保留安装版验证及 Current 推广任务，不用 commit 代替生命周期决定。

## 2026-09-28 主导航页面内容间距

- [x] 在共享视觉规则中补充 Board、Specs 与 Principles 的内容侧向留白 Scenario 与 coverage
- [x] 删除列表局部居中及不同最大宽度，复用公共页面内容容器与既有间距 token
- [x] 完成 OpenSpec、Scenario coverage、样式合约、受影响展示检查及浏览器几何验证
- [x] 审查本次 staged diff 并独立 commit；不推断 Human Accept

导航 Requirement 已于 2026-10-09 单独纳入 Current，见推广记录。其余未完成任务继续保留，不将部分推广视为本 Change 全部归档。
