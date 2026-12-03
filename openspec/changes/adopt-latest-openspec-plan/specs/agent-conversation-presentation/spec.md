## REMOVED Requirements

### Requirement: Definition 修订按精确比较基础展示区域差异

**Reason**: 方案按 latest 完整结果审阅。
**Migration**: 删除逐行差异、比较基础、单双栏及对应资格门禁，改用「新建与修订共享 latest 完整阅读」。

### Requirement: 修订对比按阅读选择与可用宽度排布

**Reason**: 方案按 latest 完整结果审阅。
**Migration**: 删除逐行差异、比较基础、单双栏及对应资格门禁，改用「新建与修订共享 latest 完整阅读」。

### Requirement: Definition 文档使用稳定页签
**Reason**: 固定六页签及修订专用差量展示与原生产物可选性冲突。
**Migration**: 按实际产物身份/路径生成统一阅读 Tab，并保留完整正文与目录。

### Requirement: 方案弹窗只呈现最新方案与必要操作
**Reason**: 旧条款仍强制修订保留比较基础与概览/变更视图。
**Migration**: 同一方案入口使用完整 latest，沿新规则绑定确认。

## ADDED Requirements

### Requirement: 新建与修订共享 latest 完整阅读

新建方案和 Draft/Running/Ready 修订 SHALL 使用同一完整版本阅读组件，正文、Spec 清单和操作 SHALL 绑定同一 latest 版本。Tab SHALL 依据 OpenSpec 产物身份或相对路径区分，总览提供当前标题与意图，各实际产物可完整阅读；Spec 按 capability 定位，正文标题仅用于目录。可选 Design 缺省时 SHALL 省略该 Tab，无 Spec 时 SHALL 展示真实空清单。

修订 SHALL 标明待确认版本并允许阅读用户修订意见，正式方案 SHALL 始终来自版本原文。界面 SHALL 删除逐行对比、增删标记、比较基础和历史版本选择；原有特殊交互面、Blocker、固定方案入口中的修订阅读 SHALL 同样使用本规则，SHALL NOT 因缺少旧版比较基础而阻止阅读或确认。

最新版本替换 SHALL 使用简短提示并保持仍适用的阅读位置。旧版本意见与操作 SHALL 保持原归属，过期操作 SHALL 提示查看最新版本。阅读、Tab 切换、关闭或登记 SHALL NOT 自动确认、启动或 Accept。独立方案的选择 SHALL 保持各自身份；终态方案沿既有只读与新建规则处理。

#### Scenario: 新建与修订读取相同结构
- **WHEN** Human 分别打开新建和修订的 latest，其中不存在 Design
- **THEN** 两者 SHALL 显示同一完整材料结构并省略 Design Tab，修订标明待确认版本；正文出现 design 等字样 SHALL 不影响 Tab 分类

#### Scenario: 修订没有比较基础
- **WHEN** 最新完整修订已可读但没有旧版本对照材料
- **THEN** 界面 SHALL 展示当前完整版本及适用确认操作，不显示缺少比较基础的错误或变更视图

#### Scenario: 阅读刷新与旧操作
- **WHEN** 阅读期间新版登记，或 Human 切换另一个方案
- **THEN** 界面 SHALL 切换到所选方案 latest 并保留适用位置，旧意见不自动发送给新版本，确认仍绑定实际读取版本
