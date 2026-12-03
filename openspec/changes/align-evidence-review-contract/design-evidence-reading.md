# Evidence 与复核的摘要阅读契约

状态：2026-10-13，Proposed，仅规范设计。行为权威是本 Change 的 delta；本文解释字段、责任与施工顺序。

## 问题与已核对的责任边界

| 归组 | 现象与触发条件 | 已核对证据 | 本轮所属边界 |
| --- | --- | --- | --- |
| 缺少作者摘要 | 用户打开一个 Evidence 时同时面对原文截取、限制与长反馈 | Core evidence.rs 的 content_summary 取原文前 160 字符；Host 的 EvidenceInput 只有 kind/content；ChangeVerification 与 RequirementEvidenceTabs 平铺预览与反馈 | 提交契约保存 summary；Core 校验与持久化，Host 同源投影，UI 直接读取 |
| 当前资格冗余 | 当前 R 已由正式 verdict 决定，UI 仍展示“Agent 提议”等 admission | Core finish_review 保存 R 结果；binding_is_trusted 无当前调用方；Binding 仍有旧 admission 及 reset 路径 | 删除当前模型和可达旧逻辑，历史值只保留实际历史含义 |
| 当前与历史混列 | 当前 ReviewInput 不选旧 basis Binding，R 界面却再次列出其余材料 | evidence/review.rs 依 Attempt/材料基础/R 筛选；ChangeVerification 将其余 Binding 列入历史区域 | 当前读投影复用同一适用规则，历史由既有记录承担 |
| 正式结果入口重复 | 代码结论、R 状态与理由已表达结果，R 下还列整轮复核 | ChangeCodeReviewSummary、ReviewerReviewPopover、EvidenceReviewContent 与 Change History 已承载记录 | 删除 R 下列表及其专用接线，保留既有同源查看入口 |

这些是代码和契约检查所得，不是原生 App 或真实 Agent 验证。本轮不继续调查无关异常。

## Spec 归属

修改既有 align-evidence-review-contract，覆盖 trusted-evidence-candidate-gate 中的提交、Capture 重试、原件、完整复核、证明阅读与当前集合；覆盖 change-workspace-presentation 中的缺口、R/E 阅读、历史、不利事实、代码摘要及枚举呈现；storage-compatibility 增加后续显式转换要求。agent-activity-presentation 的两条完整 Requirement 同步以代码摘要查看入口承接原 R 下整轮复核入口，保留其所有既有 Scenario。

Current 中被修改的完整 Requirement 与原有 Scenario 保留在 delta，不直接改 Current。此前删除独立确认 Evidence、完整代码/R 复核、三态、Ready 及 Human Accept 的边界继续成立于各自 Proposed 归属。本轮没有接管 simplify-acceptance-controls 或 allow-accept-after-basis-change 的生命周期条款。

unify-domain-content-rendering 仍拥有共享内容渲染，只同步其“摘要为原文截取”表述：作者 summary 与展开后的原文预览分开。flatten-reading-surfaces 的折叠箭头、统一主题和可访问性规则直接复用，不另造折叠系统。

## 最小提交对象

内联 Evidence 的示意对象：

```json
{
  "requestKey": "validation-01",
  "evidence": {
    "kind": "terminal",
    "summary": "定向测试已通过，原生界面与真实 Agent 路径仍待验证。",
    "content": "完整命令、输出与原始观察"
  },
  "bindings": [{
    "requirementKey": "requirement:example",
    "applicabilityRationale": "完整的承诺、方法、观察与支持关系",
    "limitations": ["尚未进行原生 App 验证"]
  }]
}
```

Capture 输入将 evidence 替换为 `{"captureId":"capture:example","summary":"当前 Preview 截图显示目标布局，未证明重启恢复。"}`。Host 继续派生同一 Capture 与绑定用途的重试身份；图片和采集事实材料复用该次观察 summary，保留各自 kind 和原始引用。相同身份改变 summary 是冲突，不覆盖既有观察。

独立 reviewer 的示意对象：

```json
{
  "codebase": {
    "approved": true,
    "summary": "当前改动未发现阻断性代码问题。",
    "reason": "完整的代码复核依据与范围"
  },
  "verdicts": [{
    "requirementKey": "requirement:example",
    "approved": false,
    "summary": "测试已有支持，仍缺原生交互与真实 Agent 观察。",
    "reason": "完整 Scenario 对照、证据分析与缺口",
    "evidenceFeedback": [{
      "bindingId": "binding:example",
      "reason": "只针对这一 Binding 的详细反馈"
    }]
  }]
}
```

两类 summary 使用同一结构约束：首尾去空白后 1–160 个 Unicode 字符、单段纯文本、不得含换行；Host 与 Core 在原输入边界校验，超长不自动裁剪。不新增逐 Binding summary、逐 Scenario 通过状态或第二结果 Schema。语义准确性由完整独立复核核对，结构校验不证明内容真实。

新提交必须有 summary；持久化和历史读取允许明确无作者摘要，以容纳真实旧来源。无摘要不是空字符串或自动截取。旧 contentSummary 只保留在真实历史格式中，当前 DTO 不再提供该字段或同义生成回退。

summary 纳入不可变提交和冲突检查。原件 contentHash 仍只覆盖原件；summary 不能代替 content、绑定依据、原生观察或正式 approved。reviewer 一次原子提交 codebase 和权威全部 R，包含无材料 R；无 R 时 verdicts 为空。其提交身份、当前 R 集合、Binding 集合和规则继续由 Host 提供。

## 字段到阅读位置

| 默认阅读内容 | 唯一数据来源 | 展开后内容 |
| --- | --- | --- |
| Evidence 一两句观察与边界 | evidence.summary | 原始 content、当前 Binding applicabilityRationale/limitations、显式 evidenceFeedback.reason |
| Requirement 状态 | Core 当前适用正式 verdict，三态不变 | 正式记录身份与材料依据 |
| Requirement 结论短句 | 当前正式 verdict.summary | verdict.reason 与完整核查材料 |
| 代码结论旁 info 中的复核摘要 | 当前代码摘要所定位 Review 的 codebase.summary；缺失时隐藏 info | codebase.reason、该轮 R 结论与已记录失败 |
| 类型和来源标记 | kind/source 的固定本地化映射 | 真实 Capture/提交来源及必要上下文 |
| 历史无摘要 | 详情代码行隐藏 info；R 保留状态与理由入口；E 为“证据摘要：无”；历史阅读保留中性提示 | 按所属历史版本读取完整材料与结论 |

Requirement Content 与 Scenario 保留原文阅读规则，未增加 Requirement 摘要字段。长证据与复核说明不在主视图自动展开；用户主动打开既有正式复核详情后，可以完整阅读该轮长说明，不要求重复折叠每一段。

类型和 source 是中性枚举标记；source 的既有 agentReport、humanAdmission、hostObservation 字面量只表示对应事实，不由名称推定通过。当前已确认 Human Preview Capture 有生产入口，Agent 提交仍属于实际 Agent；未发现当前 hostObservation 生产路径，本轮不新增或宣称其已接通。若真实采集来源未记录，就保持未知。当前 admission 完整退役；历史 Human 接纳和 reviewer 判断分别留在其既有版本化记录中。

默认短文案必须保留影响判断的主要缺口，尤其是“仅测试/仅浏览器”“缺真实 Agent/原生”“已有反例”。当前正式否定仍可见；复核运行失败独立表达，不把没有结果写成否定，也不清空仍适用的旧正式结果。

## 当前材料、历史与清理

当前 R 仅列权威 ReviewInput 所选的当前适用 Binding；不能把 UI 对全量 Binding 的再次分组当作第二选择规则。旧 Attempt、旧材料基础或失效 Requirement 关联自动退出当前投影，不改写历史关系，不新增解绑命令或 active 字段。时间较早、新提交出现或未通过本身都不是淘汰条件。

当前未关联材料在 R 选择区之外、Change 层级提供有内容才显示的轻量入口；判断必须看真实关联，不能用“当前没有被选中”代替“从未绑定”。旧材料不会从 R 列表搬到未关联材料堆中。同一 Evidence 的其他有效用途继续保留，多份 Evidence 可共同证明一个 R。

R 下的“其他与历史材料”“证明复核”区域及其专用状态、props、回调和读取接线删除；不再增加同义按钮或计数。正式代码摘要查看、reviewer 既有结果入口与 Change 记录承担详情和历史，同一 Review 不复制新结果源。历史已保存什么就读取什么，原件不可用时明确失败，不猜补。

退出展示不触发物理删除。本批不增加清理控制面、计划或期限；如既有获授权删除路径触及材料，必须由最近存储 owner 核对当前用途，以及 Review、Accept、历史、回执、其他 Requirement 的保留引用。未确认无引用不得回收。用户当前请求是编写规范，未执行任何真实数据清理。

## 持久化与恢复

施工先核对实际 owner、当前已登记版本、旧来源类型及所有序列化消费者，再决定唯一后续 x→x+1；本文不冻结可能被并发工作推进的数字版本。复用 StorageUpgradePackage 和 Host 既有停写、原子发布、备份/恢复，不重写已登记历史转换身份。

显式处理当前账本、命令回执、ReviewInput/结果、Accept 依据和已登记历史/导入来源。冻结历史 payload、inputDigest/semanticDigest、contentHash 保留原格式含义，不重写旧 hash 假装属于新契约；当前可变对象完成原子版本转换，历史使用稳定历史定义读取。旧 admission 不通过兼容适配重新出现在当前 DTO 或资格逻辑。

新增 summary 只从真实作者输入保存，旧数据明确缺失。旧来源、Human 接纳、reviewer 结果与原关联不能因删除当前字段而丢失；如果既有历史容器不足以保存真实旧事实，施工必须先在所属版本转换中补齐最小历史表达并验证，不能静默丢弃。历史解码仅用于其已登记来源，不是当前写入的后门。

删除 admission 会影响旧序列化输入。实际 owner 必须验证既有 Review/回执的精确身份和恢复契约；无法证明当前适用时明确保持历史，不重新签发通过。新提交摘要变化受原请求冲突检查，已提交但回传丢失可回读原回执；转换失败整体回滚，已提交步骤不因重启重复执行。

## 有限施工批次与验收

1. Core/Host 共同契约与版本 owner 先统一 summary、当前 admission 退役及历史转换；覆盖合法提交、非法拒绝、幂等/冲突、原子失败和重启回读。
2. 当前材料 projection 复用 ReviewInput 适用规则；对多材料、跨 R、失效历史和从未绑定材料分别验证，不新增 lifecycle。
3. UI owner 消费上述稳定投影；复用共享 EvidenceContent、DocumentTabs、正式 Review 内容、原件 controller、现有主题 token。删除专用冗余入口；验证草稿/展开/选择保留、窄屏、键盘和迟到读取。
4. 完成真实 Agent 提交与 reviewer 完整报送，再在原生 App 核对主文案、详情、历史回读与失败重试。真实层缺材料时记录准确前提，不用 fixture 冒充。

本轮仅完成规范和 coverage 计划。实现阶段只做证明这些 Scenario 所需的最小测试；完整 Core、Host、前端 build 走既有 Catalog，原生/真实 Agent 保持独立证据。共同接口串行收敛，不自动委派或扩展无关修复。工程 commit 不替代 Human Definition 确认、Accept 或发布。

## 2026-10-15 阅读布局收敛

需求内采用“复核与证据”视觉区域，复核结论与相关证据为同级小节；摘要标题按真实来源区分，原件一次直接打开完整阅读器。范围、问题归集、Scenario 映射及实际验证见 [本轮记录](verification-review-reading.md)。此处只改变阅读组织，不改变原有提交与正式结果权威。
