## 1. 规范与覆盖迁移
- [x] 对照所附 delta 按原 Requirement 和 Scenario 迁移 coverage，保留原来可单独失败的条件：首发前目录、部分配置失败、认领后原轮结束、同文不同输入、审批过期、原生范围读取和结算后的收尾错误。原生身份或档位的含义由所属 Provider Spec 承载。
- [x] 与 deliver-steering-at-native-boundaries、freeze-agent-initialized-capabilities、restore-shared-turn-feedback、unify-agent-history-read-contract 的对应承诺核对。Current 是实施基线，未推广的差量单列。实施时若 Current 已变化，沿同一语义重新定位覆盖。
## 2. 接口审查
- [x] 分别从页面、Host、适配器和 ACP 调用处走读输入、结果、错误。目录查询不传 modelId；参数查询传 modelId；首发以正式会话验证配置。逐条标明原生凭据与业务结算之间的交接点。
- [x] 固定候选版本后独立做 Antigravity 替换检查。每个发现写出具体公共条款、已有专用假设及所属适配器，或单列新产品能力。检查厂商名称、Hook、原生模式、私有扩展与隐含的强制时序。保留验收场景和新旧归属对照。
- [x] 运行 OpenSpec 校验与 Scenario coverage，核对公共规则和四家 Provider 条款各有唯一权威，原始拒绝与恢复条件可追溯。
- [x] 按前一回复结束、只读选项、回读值不符、已交接后页面卸载四个 Scenario 核对证据生产者、业务决定者与真实消费者。Antigravity 替换审视聚焦公共条款中的私有假设；后续新产品承诺按独立能力评审。