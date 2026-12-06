## 创建与归属

Agent 在可选的 documents.contexts 中提交一级域标识 context 和完整 YAML 原文 content。Host 从固定基线判断该域是新增还是修改，派生 openspec/specs/<context>/context.yaml。Spec 的完整能力键决定其所属域，同一域下的能力共用一份声明。

## 校验、审阅与发布

Host 在隔离区先放入全部声明，再按局部声明模型校验候选材料。新域可单独登记；附有 Spec 时一并试归档并回读。审阅页从精确方案版本展示新增的域、声明原文及其所属的本次能力。确认后按该版本物化；Ready 核对声明，Accept 发布。已有方案省略 contexts 时沿用原指纹。