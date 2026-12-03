## MODIFIED Requirements

### Requirement: 公共弹窗独立于主展示区域布局

系统 SHALL 通过公共 Dialog 将模态蒙层统一挂到 App 内容根之外的 document.body，SHALL NOT 原地挂载在主展示区域的卡片或滚动容器内。弹窗 SHALL 受窗口可用尺寸约束，并保留调用方的状态、上下文、关闭条件及卸载生命周期。

#### Scenario: Detail Git 检查在受限容器内打开

- **WHEN** Human 从含 perspective 或 transform 及滚动裁剪的 Detail 内容中打开 Git 提交关系
- **THEN** 蒙层 SHALL 覆盖窗口且独立于内容容器定位
- **AND** 长提交列表 SHALL 独立滚动，关闭按钮 SHALL 保持可见可点击

#### Scenario: 弹窗关闭并重新打开

- **WHEN** Human 关闭弹窗后再次打开
- **THEN** 系统 SHALL 移除旧蒙层并只呈现一个新蒙层
- **AND** 关闭 SHALL NOT 触发业务确认

#### Scenario: 调用方卸载或禁止关闭

- **WHEN** 调用方卸载或其操作状态禁止关闭
- **THEN** 卸载 SHALL 移除对应外部蒙层
- **AND** 禁止关闭状态 SHALL 保留既有关闭限制，公共挂载 SHALL NOT 绕过限制

#### Scenario: 从项目打开失败进入诊断

- **WHEN** Human 从原生打开进度弹窗进入数据维护诊断
- **THEN** 诊断 SHALL 复用公共 Dialog 的模态边界，内容及关闭操作 SHALL 不被原进度遮挡
- **AND** 忙态 SHALL 保留原关闭限制，关闭诊断 SHALL 返回原失败上下文且不触发恢复或重试
