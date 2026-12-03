> 2026-10-12：本 Change 原有“已绑定 Attempt 的语义预检读取其 Workspace”差量已撤下，由 remove-frozen-semantic-preflight 提出退出长期全量指纹门禁。下文相关修复和测试仅保留历史记录，不作为继续保留该门禁的拟议要求；Current 尚未推广；继任实现与实际验证状态见验证记录。Preview 配置与空服务 Basis 范围不变。

# 最小执行边界

## 问题归集
| 现象 | 触发与证据 | 责任与统一处理 |
| --- | --- | --- |
| stop/remove 被 Frozen configuration 拦截 | project_import/materials 将 runtime JSON 重排；service_bundle 比较整个文件字节 | Service Bundle 调用边界只在 start 比较结构化配置；清理不重新执行启动准入 |
| pause/start 不采纳更新 | create_runtime_basis_with 无条件返回旧 Basis | Core 在原图所有绑定明确 stopped 且 Host 完成监督清理后重新解析配置，既有修订与摘要承载新一次运行 |
| SemanticBasisChanged 误报 | Principles 分为 Global/Project 存储后，effective_snapshot 的合并顺序变化，记录内容与 revision 相同 | 共有 Attempt 语义比较按冻结 principleKeys 顺序计算当前内容，不重写历史指纹 |
| Human 不知道运行配置已旧 | 状态和 Play/Pause 没有差异投影 | Host 比较当前有效配置与运行 Basis；UI 只展示提示，不自动停止、重启或更改业务事实 |

## 成熟方案与取舍
Docker container stop/rm 使用已有容器身份执行清理，不要求重新满足创建配置；Compose up 对配置变化采用重建运行。Tilt disable 负责停止指定资源，依赖清理由调用方明确逆序编排。采用这些生命周期语义，复用本仓库 WriterLease、Bundle、Tilt 及停止回执，不引入容器平台或新的监督框架。

参考：[Docker stop](https://docs.docker.com/reference/cli/docker/container/stop/)、[Docker rm](https://docs.docker.com/reference/cli/docker/container/rm/)、[Tilt disable](https://docs.tilt.dev/disable_resources.html)。

## 数据与恢复
运行中和清理失败时继续使用原 Basis。只有原有效图的绑定全部明确 stopped，才允许从已冻结目标 ID 重新解析当前配置；不存在绑定不是停止证据。冻结选择与空目标语义沿用 Current。首次启动继续使用既有资格/默认目标解析。状态比较不进行 Bundle validate 子进程、不探测就绪，不使差异成为 status/stop 失败。

service.json 使用既有 WriterLease；没有 settled 回执时启动只能重用结构化相同的配置，有确认回执时允许发布新配置，并在执行前移除回执。停止失败不发布 stopped，也不丢失现有配置。归属和进程句柄的必要核查仍由现有资源 owner 执行。

## 证据边界
测试覆盖配置相同但 JSON 排版不同、有效变化、停止失败重试、停止后新启动和运行期间不自动刷新。UI 验证 hover/focus、可见性和手动停止/启动。测试不能证明已安装原生 App 或真实 Agent 路径完成，单独记录这些缺口。

语义误报修复不改变当前准入范围：恢复 Agent / Accept 仍比较真实 OpenSpec 和所选 Principle 内容；独立 Preview 不经过该预检。

## 恢复边界补充
同一轮审查确认：worker 可先报告 stopped，而 Tilt owner 尚未释放；重新冻结前 Host 在既有 lifecycle fence 内复用 stop_runtime_binding 完成物理清理，再读取 Core 状态，不用 observed stopped 替代监督释放。配置依赖减少时，原服务的 stopped Binding 继续保存 Captures；它不在新有效图内，停止/删除不为历史记录重新解析配置。已有 Service 不再提供 Preview 时保留 stopped 的截图表面，清空 endpoint/capabilities，不冒称仍可采集或控制。

## Bundle 使用锁释放
并行回归出现卸载返回 operation in progress 而未进入 unsettled 检查。service_guard 原先返回裸 File，仅靠描述符关闭释放 flock；重复描述符会使锁寿命超出调用作用域。复用 managed_storage::WriterLease 的显式 unlock-on-drop 方式，在 Preview Bundle 模块用薄 RAII guard 绑定逻辑操作寿命。保持共享读取、独占安装/卸载和未清理运行保护，不引入新锁目录、业务状态或锁管理器。确定性测试保留重复描述符，并验证仍存活的其他共享使用者继续阻止独占操作。

## 2026-10-02 单版本升级协调

本 Change 继续独占“Bundle 配置按修订冻结”差量。普通配置编辑保持提示语义；升级按 [Preview 独立回收与单版本交付方案](../guard-preview-bundle-uninstall/design.md) 仅在目标 Bundle 无占用时允许，有占用时禁用按钮并在附近说明原因；用户通过原入口完成停止，升级命令不代为停止。下一次显式 start 可在同一 Attempt 重新冻结唯一活动版本；新包不接受配置时拒绝，不恢复退役版本。清理完成者调整为 Host 资源 owner，原 Bundle 缺失不阻止回收。本补充为方案，既有验证不能证明新增行为。


## 2026-10-04 空服务 Basis 与环境同源

本次新增Proposed范围拥有workspace-runtime空服务Basis及runtime10→11转换；统一分工、接口、Node历史语义与原子发布见[主复核设计](../align-evidence-review-contract/design.md)。既有service-configuration及其与guard-preview-bundle-uninstall协调的占用、停止、资源owner和重新冻结语义保持，不因空图被当作已停止而重绑选择。

因果证据为attempt_runtime_lifecycle在空服务时早于Basis建立返回，旧复核context在缺Basis时回退Project catalog，status却使用实际Change选择。修复必须在runtime owner建立并保存空Basis，以单一factory分开Project配置、已解析/冻结Attempt选择、当前可观测状态；三消费者同源且不新增探测。空图无Node安装依赖，新建以Option的None准确表达Node不适用，非空实际执行仍要求真实基础。历史String一律保留Some原值及原Basis/Capture摘要，不以当前Node补历史。

本阶段仅Spec，新增实现和验收均待执行。原verification记录不能证明上述行为；真实Provider/native及Human决策仍独立。


## 2026-10-09 Capture 归属协调

独立登记和无当前 Binding 的历史读取、删除、文件恢复由 [encapsulate-preview-domain-boundaries](../encapsulate-preview-domain-boundaries/design.md) 收敛，替代依靠保留 stopped Binding 保存或发现 Capture 的实现方式。既有文件恢复、控制代次、普通停止保留原件和最终授权删除范围不变。历史验证记录不因此升级。
