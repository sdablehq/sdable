> 2026-10-12：本 Change 原有“已绑定 Attempt 的语义预检读取其 Workspace”差量已撤下，由 remove-frozen-semantic-preflight 提出退出长期全量指纹门禁。下文相关修复和测试仅保留历史记录，不作为继续保留该门禁的拟议要求；Current 尚未推广；继任实现与实际验证状态见验证记录。Preview 配置与空服务 Basis 范围不变。

# Preview 配置差异提示与停止后重新冻结

## Why
Preview 的 service.json 被导入工具合法重排后，Host 的字节相等检查会把相同配置误判为变化，并连停止和删除也拒绝。配置冻结又绑定了整个 Attempt，导致暂停后启动仍取旧配置。Human 缺少运行配置与当前服务配置的差异提示。

## What Changes
- 运行期间保留原配置；Host 只读投影配置差异，Play/Pause 旁通过既有 TooltipIcon 提示。
- 已选目标继续遵循当前冻结选择规则；确认整组服务停止后，下次启动重新解析这些目标的当前 Service 配置、依赖与已安装 Bundle。
- 配置重新冻结复用现有runtimeRevision与Basis digest。后续空服务Basis扩展另经明确runtime10→11相邻转换表达Node不适用，历史Basis身份保持；其范围见下方2026-10-04补充。
- 配置准入及冻结比较仅用于 start；stop/remove/query 不执行当前与冻结配置相等门禁。停止仍须确认所属资源已经释放。
- 启动比较 JSON 内容而非排版；只有真实停止回执允许替换旧 service.json，失败保留恢复材料。
- 不改变 Change 的语义准入策略，不把 Spec 漂移作为独立 Preview 门禁。

## Impact
影响 Core Runtime Basis、Host Preview 状态/启停、Service Bundle 调用边界及 Preview 控件。复用 Current 的统一 Preview 入口和资源清理语义。不扩展 active encapsulate-tilt-supervision 的编排重构，不修改已安装 App 或用户数据。工程验证、原生 App、真实 Agent、Human Accept 分开记录。

补充：修复同轮诊断确认的 Principle 合并顺序误报；真实语义准入策略保持不变。

## 2026-10-02 单版本升级协调

本 Change 继续独占“Bundle 配置按修订冻结”差量。普通配置编辑保持提示语义；升级按 [Preview 独立回收与单版本交付方案](../guard-preview-bundle-uninstall/design.md) 仅在目标 Bundle 无占用时允许，有占用时禁用按钮并在附近说明原因；用户通过原入口完成停止，升级命令不代为停止。下一次显式 start 可在同一 Attempt 重新冻结唯一活动版本；新包不接受配置时拒绝，不恢复退役版本。清理完成者调整为 Host 资源 owner，原 Bundle 缺失不阻止回收。本补充为方案，既有验证不能证明新增行为。


## 2026-10-04 空服务 Basis 与环境同源

本次新增Proposed范围拥有workspace-runtime空服务Basis及runtime10→11转换；统一分工、接口、Node历史语义与原子发布见[主复核设计](../align-evidence-review-contract/design.md)。既有service-configuration及其与guard-preview-bundle-uninstall协调的占用、停止、资源owner和重新冻结语义保持，不因空图被当作已停止而重绑选择。

因果证据为attempt_runtime_lifecycle在空服务时早于Basis建立返回，旧复核context在缺Basis时回退Project catalog，status却使用实际Change选择。修复必须在runtime owner建立并保存空Basis，以单一factory分开Project配置、已解析/冻结Attempt选择、当前可观测状态；三消费者同源且不新增探测。空图无Node安装依赖，新建以Option的None准确表达Node不适用，非空实际执行仍要求真实基础。历史String一律保留Some原值及原Basis/Capture摘要，不以当前Node补历史。

本阶段仅Spec，新增实现和验收均待执行。原verification记录不能证明上述行为；真实Provider/native及Human决策仍独立。
