## ADDED Requirements

### Requirement: 运行消费者使用安装所有者的事实
Registry SHALL 拥有当前安装身份、可用性与结构化诊断；消费者 SHALL 使用同源结果，不自行解释保存版本或 Catalog 候选。

#### Scenario: 升级候选与当前可用性独立
- **WHEN** 当前安装可用且存在更高候选、Catalog 检测失败或保存版本不同
- **THEN** 消费者 SHALL 不仅凭这些差异阻止新运行；安装和占用保护继续由既有交付边界处理

#### Scenario: 安装诊断跨边界保持身份
- **WHEN** Registry 产生材料不可用错误
- **THEN** 状态与运行命令 SHALL 来自同一 ErrorInput，不通过字符串或诊断 JSON 重分类
