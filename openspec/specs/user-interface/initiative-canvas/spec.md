# user-interface/initiative-canvas Specification

## Purpose

TBD - created by archiving change 5-36c6046003aa. Update Purpose after archive.

## Requirements

### Requirement: 画布编辑经显式保存生效

专项视图 SHALL 在标题、描述下提供带左右端口的成员依赖画布；候选图的调整在用户保存时提交。

#### Scenario: 编辑和保存

- **WHEN** Human 移出 B 并使 D 改为依赖 E
- **THEN** 呈现受影响前序，经一次保存生效；并发编辑有冲突时指出变化并保留可恢复的编辑内容。

### Requirement: 画布检查当前候选图并呈现结果依据

界面 SHALL 支持单独检查当前候选图，通过原操作进度、节点颜色和文字说明结果。

#### Scenario: 检查未保存的连线

- **WHEN** Human 请求检查并收起后重开弹窗
- **THEN** 按原操作恢复进度；可定位冲突、未执行原因和匹配的成功；检查完成保留候选编辑，发布仍由保存触发。

### Requirement: 放弃专项显式选择清理范围

专项弹窗 SHALL 提供仅放弃、按已展示候选删除未开工 Change 和取消三种操作。

#### Scenario: 确认期间成员已开工

- **WHEN** Human 确认放弃及清理
- **THEN** 展示确切候选及逐项结果，已开工成员按实际回执标明保留。
