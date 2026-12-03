# Evidence 阅读契约的 Scenario coverage

> 2026-10-15 后续 Current 推广：复核与证据阅读的完整条款已局部移交 Current，准确范围、43 个场景、缺口和集成证据见统一推广记录。下文日期对应原阶段记录，其余差量继续 active，历史失败与未验证层级不改写。

状态：2026-10-13，Proposed Spec 已实施并完成与最新 init 的隔离整合；最终两个独立上下文 CR 均为 0 项新增 finding。首轮 107 行加本次新增 2 行保留完整 Scenario 地址与所需证明路径，不能按行数当作测试通过数。旧 coverage 的通过结果仅证明旧契约；本轮实际命令、版本边界、失败及待验层见 [实施验证](implementation-evidence-reading.md)。未修改 Requirement 继续沿用主 coverage。

## 计划分组

| ID | 最近 owner 与可执行路径 | 最小成功、失败、恢复证明 |
| --- | --- | --- |
| E1 | Core evidence/提交与 Host agent_turn_tools、candidate_gate、capture_evidence、Agent 材料目录 | summary 同源持久化、四类材料、Capture 衍生材料、无效输入原子拒绝、重试冲突及失联回执；来源不借用、admission 当前路径退出 |
| R1 | Core evidence/review、Host evidence_review_submission 与正式结果消费者 | Codebase 与全部 R 的 summary/reason 完整原子保存、零 R/无材料 R、定点归属、summary 冲突、规则适用性、保存失败和回执丢失恢复；执行失败不变成语义否定 |
| P1 | Core change_read_projection 与 ReviewInput owner | 当前 Attempt/basis/R 选择一致、旧关联退出不变未关联、从未绑定材料归 Change、多 E/跨 R 保留、不因时间或否定淘汰 |
| S1 | 实际持久 owner、StorageUpgradePackage、历史/原件/回执与受控读取 | 每个实际登记相邻步骤的来源和目标不变量、summary 缺失、历史 admission 事实/关联/摘要保留、未知拒绝、事务回滚、故障重启、二次启动、已受理恢复、受保护引用不删除；不新建 GC 测试框架 |
| U1 | 生产 ChangeVerification、RequirementEvidenceTabs、ChangeCodeReviewSummary、EvidenceReviewContent 与共享读取组件 | 默认 summary/枚举、长文展开、关键缺口可见、冗余入口删除、历史与未关联层级、状态/来源、草稿/焦点/选择保留、原件失败重试和跨对象迟到拒绝；原有无写入阅读边界 |
| A1/N1 | 真实 Agent/独立 reviewer 与原生 App 两层分别记录 | 真实内联与 Capture 提交→完整复核→R/代码摘要→详情与原件→重开历史；非法摘要修正、失败回读及当前/历史变更；Human 操作只作明确授权行为，测试不自动 Accept |

一条用例可覆盖多个 Scenario，不按表行制造重复测试。复用现有邻近测试与定向浏览器入口；用户后续明确取消本轮完整 Catalog，未执行的完整套件与生产构建不记为通过。真实 Agent 与原生未验证时不宣称最小模型已完成落地。

## 本轮分层结果

| 分组 | 已取得的首轮证据 | 剩余范围 |
| --- | --- | --- |
| E1 / R1 | Core `evidence::` 34 项；Host 提交 1、Capture 5、复核 26、目录 4 项通过，覆盖 summary 正规化、非法拒绝、完整结果与冲突重试 | 新领域 owner 合并证据见下文；真实 worker/reviewer 未执行 |
| P1 | Core `change_read_projection::` 3 项及 Evidence 邻近检查；浏览器当前材料、跨 R 与未关联展示 | 真实基础变化及原生回读待验 |
| S1 | Core 历史 26、旧 layout4/5/8/10/首轮11 分别 5/5/9/2/3、authority decisions/creation/history 分别 3/10/4、import 14 项；Host 历史 2 项通过 | 首轮 118 项不是同一最终源码统一重跑；合并已将 Evidence 转换顺延为 11→12，新链与恢复结果见下文；真实来源及跨存储原生/Agent 待验 |
| U1 | 24 个不同浏览器场景及 14 个 presentation contract 检查通过；实际 R/E 外层与内层滚动、选择/展开恢复有独立用例 | 两个既有整体意见断言失败原样保留，未执行部分不计通过；浏览器 fixture 不替代原生 |
| 基础检查 | TypeScript 13 projects / 812 maintained sources、source-size、所属格式与 diff、两个 Change 严格校验通过；107 个唯一地址与 22 个完整 Requirement 精确匹配 | 类型/编译/映射不证明全部产品行为；合并后的必要检查另记 |
| A1 / N1 | 原生数据生产 fixture 只离线编译通过；原生观察脚本已适配新入口 | 用户明确选择真实 Agent、原生 App 待验；未运行生产器或 App，未宣称 Human Accept |

合并态补充：Core 的 11→12 及关联多步/恢复/import 共 41 项，Host 新领域 owner、摘要/复核/目录/历史与原子提交共 44 项通过；最后纳入 Preview 基线后 Host 重新编译并复验其中 7 项通过。浏览器合并态为 20 个不同用例通过、4 个基线夹具用例失败；TypeScript 两处 Accept 测试入参错误及 source-size 的基线 `include!` 失败也保留。用户明确选择保留这些基线失败、按本次差异 CR 继续合入，没有修改断言或检查规则。上表首轮证据没有被改写成合并态全部通过，A1/N1 仍待验。

各行“见分组记录；真实层待验”只表示可按上面的 owner 和执行记录定位证据，不表示该 Scenario 的所有成功、失败、恢复与真实路径均已完成。版本整合与最终 CR 以 [实施验证](implementation-evidence-reading.md) 的后续记录为准。

## 本轮逐 Scenario 映射

| Capability | Requirement | Scenario | 计划 | 产品验证 |
| --- | --- | --- | --- | --- |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | Agent 报告是唯一 Evidence | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | 可信观察满足 Requirement | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | Agent 提议不能自证满足状态 | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | Binding 不完整、不可信或过时 | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | 当前基础上的可信 Binding 符合条件 | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | 三态与复核运行相互独立 | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 可信 Evidence 控制 Requirement 满足状态 | 证明不足与实现失败分别解释 | R1 + P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Human 接纳与 Human Accept 保持独立 | Human 接纳 Preview Capture | E1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Human 接纳与 Human Accept 保持独立 | Human 为多个选定 Requirement 接纳一个 Evidence | E1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Human 接纳与 Human Accept 保持独立 | Human 接纳不等于接受 Change | E1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Human 接纳与 Human Accept 保持独立 | 读取旧版 Human 接纳 | E1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 无关观察不干扰本轮 | E1 + R1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 相关材料变化拒绝旧结论 | E1 + R1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 重复请求与系统失败 | E1 + R1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 内联观察提交重试 | E1 + R1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 无材料的 Requirement 仍有正式结论 | E1 + R1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Requirement 使用当前选中材料综合复核 | 多 Evidence 共同支持一个 Requirement | E1 + R1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Evidence 与 Requirement 视图呈现 Binding 且不重复内容 | 检查多对多关系 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Evidence 与 Requirement 视图呈现 Binding 且不重复内容 | 一张真实 UI 截图支持多个 UI Requirement | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | Host 接纳观察结果 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | 提交的身份与权威状态冲突 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | 一个 Evidence 支持多个 Requirement | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | 相同内容被独立提交 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | Evidence 单独提交或稍后绑定 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | Evidence 与 Binding 被原子提交 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | 读取旧版绑定到 Requirement 的 Evidence | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | 提交可读的短摘要 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Host 派生权威 Evidence Binding | 摘要不符合提交契约 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 回读图片 Evidence 使用原图附件 | 读取图片材料首段 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 回读图片 Evidence 使用原图附件 | 图片引用过期或不属于会话范围 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Evidence 原件以不可变资源持久保存 | 相同图片来自不同观察 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Evidence 原件以不可变资源持久保存 | 图片升级中断 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Capture 提交重试保持观察与用途身份 | 回执传输不确定后重试 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Capture 提交重试保持观察与用途身份 | 同一 Capture 重试改变摘要 | E1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 按 Capture 引用提交原始证明材料 | 提交当前 Capture 原件 | E1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 按 Capture 引用提交原始证明材料 | 拒绝无效 Capture 引用 | E1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 按 Capture 引用提交原始证明材料 | 采集期间材料变化 | E1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 按 Capture 引用提交原始证明材料 | UI 与 Agent 共享 Capture 注册规则 | E1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | Agent 按 Capture 引用提交原始证明材料 | Agent 发现 UI 及先前会话采集材料 | E1 + P1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 证明先解释结论再展示技术材料 | 阅读一个绑定 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 证明先解释结论再展示技术材料 | 缺口不能被润色消除 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 证明先解释结论再展示技术材料 | 短文案不能替代完整核查 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 过程说明不污染正式结果 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 无效结论不产生部分接纳 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 越权会话无法报送评估 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 同一结果重试与冲突提交 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 结果保存后回执丢失或连接中断 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 没有正式结果的正常结束 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 结果保存失败后恢复 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 结果通道不受支持 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 历史记录保持既有事实 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 独立复核通过受限工具提交正式结果 | 完整提交覆盖零需求与无材料需求 | R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 当前证据集合由已有适用性与关联决定 | 旧基础关联退出当前需求 | P1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 当前证据集合由已有适用性与关联决定 | 未关联材料属于 Change | P1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 当前证据集合由已有适用性与关联决定 | 多材料和跨需求关联继续有效 | P1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| trusted-evidence-candidate-gate | 当前证据集合由已有适用性与关联决定 | 历史与回执引用阻止物理删除 | P1 + S1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情按职责紧凑组织且保留全部信息 | 需求逐步获得证明 | U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情按职责紧凑组织且保留全部信息 | 定义和运行逐项查看 | U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情按职责紧凑组织且保留全部信息 | 定向处理待办 | U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情按职责紧凑组织且保留全部信息 | Done 详情只保留需求与验收材料 | U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 验收缺口去重且保持来源 | 多材料共享限制与旧证据 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 验收缺口去重且保持来源 | 方案与输入的对应提醒 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 阅读和折叠需求 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 切换四类证据 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 保留判断和人工操作 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 按需查看证据理由 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 未复核需求仍保留相关证据 | P1 + U1 | 本轮浏览器组件与完整页面观察通过；见 [阅读层级验证](verification-review-reading.md)；原生与真实 Agent 未执行 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 原件只需一次打开并可恢复阅读 | U1 | 本轮原件与工作区组件验证通过；见 [阅读层级验证](verification-review-reading.md)；原生与真实 Agent 未执行 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 不同意证明结论 | P1 + U1 + A1/N1 | 2026-10-14 入口调整见 [本轮验证](verification-rework-entry.md)；浏览器通过，构建受阻，真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 全部 R 状态在窄屏保持可见 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 切换 R 和 E 保留审阅现场 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 一个 Evidence 在不同 R 下反馈不同 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 验收投影保持原始承诺和不利事实 | 存在过期与失败材料 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 验收投影保持原始承诺和不利事实 | 已解决决策再次查看 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 验收投影保持原始承诺和不利事实 | 单行要求没有额外详情 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 验收投影保持原始承诺和不利事实 | 完整要求仍有额外信息 | P1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | Running 起点与无 Requirement | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 代码结论与需求结论独立 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 历史分页与新一轮活动 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 历史结论与适用性未知 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 活动结束但没有正式结果 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 读取失败重试与跨 Change 响应 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 紧凑摘要与键盘阅读 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 枚举事实使用固定紧凑标记 | 读取类型与来源枚举 | E1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 枚举事实使用固定紧凑标记 | Capture 采集者与提交者不同 | E1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| change-workspace-presentation | 枚举事实使用固定紧凑标记 | 历史材料没有短摘要 | E1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| storage-compatibility | Evidence 短摘要与 admission 退役经过显式版本转换 | 旧 Evidence 和 Review 缺少作者摘要 | E1 + R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| storage-compatibility | Evidence 短摘要与 admission 退役经过显式版本转换 | 快照与回执身份经过版本转换 | E1 + R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| storage-compatibility | Evidence 短摘要与 admission 退役经过显式版本转换 | 转换失败后恢复及二次启动 | E1 + R1 + S1 + A1/N1 | 见分组记录；真实层待验 |
| storage-compatibility | Evidence 短摘要与 admission 退役经过显式版本转换 | 新提交与历史读取分别验证 | E1 + R1 + S1 + A1/N1 | 见分组记录；真实层待验 |

## 复核入口同步

| Capability | Requirement | Scenario | 计划 | 产品验证 |
| --- | --- | --- | --- | --- |
| agent-activity-presentation | 正式复核结论附着对应复核子会话入口 | 父流中的复核子会话与结果为一个入口 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 正式复核结论附着对应复核子会话入口 | 名称导航与正式结论读取各司其职 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 正式复核结论附着对应复核子会话入口 | 运行状态与正式结论分别呈现 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 正式复核结论附着对应复核子会话入口 | 多 worker 与多轮结果保持来源隔离 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 正式复核结论附着对应复核子会话入口 | 历史正文或正式结果暂不可读 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 同一结果跨入口阅读 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 拒绝与系统失败保持可区分 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 旧读取不能覆盖当前选择 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 聊天历史或结果读取不可用 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 只读查看和返回现场 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 复核摘要按已观察调用位置展示 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 历史加载和分页保持复核位置 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 缺少唯一位置时保留独立入口 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 代码 tag 不推导 R 或运行状态 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |
| agent-activity-presentation | 证明复核结果使用共享只读视图 | 归档附近就近展开复核 | R1 + U1 + A1/N1 | 见分组记录；真实层待验 |

## 共享内容 owner 同步

| Change / Capability | Requirement | Scenario | 计划 | 产品验证 |
| --- | --- | --- | --- | --- |
| unify-domain-content-rendering / domain-content-presentation | Evidence 按类型共享内容与明确阅读方式 | 四种类型的摘要与完整阅读 | U1 + A1/N1 | 见分组记录；真实层待验 |
| unify-domain-content-rendering / domain-content-presentation | Evidence 按类型共享内容与明确阅读方式 | 切换材料时旧读取晚到 | U1 + A1/N1 | 见分组记录；真实层待验 |
| unify-domain-content-rendering / domain-content-presentation | Evidence 按类型共享内容与明确阅读方式 | 原件失败与重试恢复 | U1 + A1/N1 | 见分组记录；真实层待验 |
| unify-domain-content-rendering / domain-content-presentation | Evidence 按类型共享内容与明确阅读方式 | 阅读证据不改变证明结论 | U1 + A1/N1 | 见分组记录；真实层待验 |

## 本轮规范检查

首轮严格 OpenSpec、逐 Scenario 地址唯一/完整映射、原 Current/active Scenario 保留、相对链接及 diff 检查见 [规范验证记录](verification-evidence-reading.md)。该记录保留仅规范阶段的事实；后续工程执行见 [实施验证](implementation-evidence-reading.md)。规范检查只证明结构与映射完整性，不是原生或真实 Agent 证据。

## 复核与证据阅读层级（2026-10-15）

本次调整上述 U1 展示语义并新增两个 Scenario；最新的 14 项受影响地址与实际命令见 [阅读层级验证](verification-review-reading.md)。首轮结果不自动继承为本轮通过。R/E 外层滚动与展开状态仍由 `readable-evidence-review.spec.ts` 验证；旧嵌套预览的滚动和“未关闭仍不重读”断言随预览入口一并退役，重新打开完整原件仍执行受控读取。
