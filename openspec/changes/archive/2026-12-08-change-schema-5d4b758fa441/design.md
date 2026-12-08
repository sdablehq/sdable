## Context

本方案消费两项 Core 能力：以固定身份解析工作流，以及按能力 ID 或文档 key 读取 Current Spec。SchemaBinding 保存名称、来源、版本、内容摘要和适用的治理模型身份。OpenSpecSchema 表示与该绑定核验相符的具体 schema 修订及其材料契约。

## Decisions

- Host 从目标 Change 取得固定绑定。修订工具按该修订发布入参，提交时按同一身份校验。已有绑定读取失败或身份失配时传递原诊断。历史记录确实缺少绑定时沿用已有的历史材料读法。
- 官方 spec-driven 使用 proposal、design、tasks 和 specs。读取指定 Current Spec 时按完整文档 key 打开目标正文。
- sdable-schema-v1 与固定治理模型匹配时支持 contexts。校验归属和跨域引用时枚举能力 ID，再读 openspec/specs/<context>/context.yaml；需要观察声明变动时对这些文件计算指纹。
- 外部 schema 按固定修订声明的产物路径读取和校验 files。其声明的同名 context.yaml 使用外部产物规则。
- Ready 与 Accept 按各自的检查目标取材。归档中断后读取原操作、固定材料及已提交步骤，从最后完成的步骤继续。