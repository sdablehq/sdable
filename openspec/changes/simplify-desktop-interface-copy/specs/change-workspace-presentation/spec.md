## ADDED Requirements

### Requirement: 工作轮次默认展示实际进度和操作

Change 顶栏 SHALL 以播放、暂停和停止控件表达工作轮次的可用动作，运行状态 SHALL 由权威投影决定。轮次详情 SHALL 保留实际结果、暂停与停止原因和处理信息。

#### Scenario: 查看和操作 Change 顶栏

- **WHEN** Human 查看运行或已暂停的 Change
- **THEN** 顶栏 SHALL 以当前可用的播放或暂停动作表达自动推进状态，省略暂停与停止原因的常驻文字
- **AND** 自动推进切换 SHALL 使用普通色的播放三角和停止双竖条；独立的 Change 暂停控件 SHALL 使用实心红色圆角方块，和播放控件使用相同底色及图标尺寸；危险提示由方块着色承担，应用到独立控件的表面和焦点规则与切换控件一致
- **AND** 控件 SHALL 保留可访问名称、原作用范围与真实错误反馈

#### Scenario: 阅读轮次结果或未复核需求

- **WHEN** Human 查看工作轮次轨道或所选 Requirement 的复核结论
- **THEN** 轨道 SHALL 展示真实阶段和结果，省略待提交协议提示和重复的结束标签
- **AND** 未复核结论小节 SHALL 只显示既有的“尚未形成复核结论”说明，Requirement 页签的状态与独立的相关证据 SHALL 保留

#### Scenario: 阅读一个或多个来源的运行日志

- **WHEN** Human 查看带运行日志的 Change
- **THEN** 日志 SHALL 按真实来源分组，完整日志视图 SHALL 仅在展示多个日志来源时提示各来源独立排序
- **AND** 日志读取错误 SHALL 保留在所属范围，读取器级错误 SHALL NOT 计为日志来源

### Requirement: 桌面方案文案使用用户任务术语

桌面应用 SHALL 按任务说明方案内容、当前适用性、项目配置及校验结果。界面自有文案 SHALL 仅在设置中展示 OpenSpec 品牌和版本。原始文档、文件路径和技术诊断 SHALL 保留来源内容。

#### Scenario: 阅读或调整 Draft 方案

- **WHEN** Human 查看 Draft 定义或确认切换目标分支
- **THEN** 文档区 SHALL 标为「完整方案」；旧方案的提示 SHALL 说明它与当前输入不一致
- **AND** 分支确认 SHALL 说明保留描述和旧方案、从旧方案提取的需求会清空，以及可以基于新分支调整方案

#### Scenario: 确认方案或查看方案校验

- **WHEN** Human 确认方案、查看修订、启动检查或验收检查
- **THEN** 界面 SHALL 使用方案、规范变更和方案校验等任务术语，并明确区分校验未通过与未取得校验结果
- **AND** 文案 SHALL 保持既有确认和诊断边界

#### Scenario: 准备项目配置或查看工具版本

- **WHEN** Human 查看项目接入或设置的依赖页
- **THEN** 接入和引导 SHALL 说明方案配置或方案工具的状态；设置 SHALL 展示 OpenSpec 名称与版本
