## 1. 规格与基线
- [x] 核实存储集成提交和干净独立工作区
- [x] 建立数据所有权、历史恢复、治理保留与迁移 delta
- [x] 对齐受影响 Current/active delta 的完整 Requirement，保留无关 Scenario

## 2. Core
- [x] 删除普通 Transcript/checkpoint/branch 持久读写及权威依赖
- [x] 独立 Definition、交互决策、委派与轻量锚点，保持原接纳/结清事务
- [x] 未决输入清理与幂等摘要
- [x] 显式旧项目转换、来源 fixture、校验及重开；只在隔离数据执行

## 3. Host 与界面
- [x] load 前注册、单飞、只读重放与唯一缓存
- [x] prompt 前持久 Provider 身份，删除 Transcript 恢复注入
- [x] 治理调用迁移，父子结果交付闭环
- [x] 页面/子详情状态、重试、分页及治理独立展示，中英同步
- [x] 关闭依赖已退役恢复路径的纠正声明，并验证冷/热 ACP 拒绝
- [x] 最终 Provider 缺失身份的浏览/发送共同判定与拒绝测试

## 4. 本轮工程收束
- [x] Core/Host 成功、失败、未知与重启测试，记录实际忽略边界
- [x] Browser fixture、真实 Codex load 与继续路径
- [x] OpenSpec strict、136 条 Proposed coverage、类型、规模、存储边界和旧入口零残留
- [x] 最终复核、审查 staged diff 并仅提交本次改动
- [x] 明确 Current 仍未推广及发布验收缺口，见 [verification.md](verification.md)

工程提交后暂停本上下文自动续办；不自动推进以下发布/产品验收。

## 5. 后续发布与 Current 成立门禁（本轮不声称完成）
- [ ] 与前置 storage Change 共同完成原生老项目恢复、旧发布物共存拒写、系统中断/断电及签名安装更新验收
- [ ] 首次发布前冻结 Session 17 转换闭包及格式依赖，不就地更改已发布 step
- [ ] 满足真实证据边界后合并完整 Requirement 到 Current，并清理/归档相应 active delta

## 6. 历史治理载荷转换修复
- [x] 用旧 Host 请求身份补齐缺少展示锚点的来源证明，保留原始历史事实
- [x] 覆盖早期正文、缺失/冲突/跨 Session 拒绝、split 与 unified 来源、备份续做及再次打开
- [x] 显式解码两种历史 Review 字段结构，保留确认依据并维持运行时旧协议拒绝
- [x] 验证 OpenSpec、Scenario coverage 与受影响实现，并记录现有未完成计划的执行器边界

## 7. 历史恢复加载提示

- [x] 补充无边框提示、动态省略号与减少动态效果的 Proposed Scenario 和 coverage
- [x] 复用既有聊天三点动效，在共享历史状态组件调整加载提示及中英文案
- [x] 验证展示、既有历史成功/失败/重试路径、OpenSpec 和 Scenario coverage，并仅提交本次改动

## 8. 仅由当前工作阻塞触发显著反馈

- [x] 归集活动、分组、SDK 消息、Plan 与历史回放的同根因问题，并确认既有阻塞权威
- [x] 修改现有 delta，保留原始 Part 和全部继承 Scenario，不新增运行时或持久化状态
- [x] 收敛活动可见性、封面和详情；移除非阻塞 incomplete 标记及默认异常展开
- [x] 校正 SDK 消息与过程折叠，保留真实 Turn、交互、队列和执行 blocker 提示
- [x] 执行契约、浏览器、真实 Agent 路径、OpenSpec 与 Scenario coverage 验证并记录边界
- [x] 独立复核 staged diff，并仅提交本次改动

## 9. 展示范围的 Current 收束

- [x] 根据用户使用确认，仅推广第 8 节的展示规则并保留完整继承 Scenario
- [x] 移出两个完整成立 Requirement，其余混合 Requirement 保留 Proposed 所有权差量及 Current 展示基线

逐项范围和校验见推广核对；第 5 节的发布及剩余 Current 门禁不受此局部推广影响。

## 10. ACP 恢复时的 MCP 工具发现

- [x] 核对 ACP 会话协议、Zed 与实际 Codex ACP 版本，归集历史 guard、目录缓存和恢复通知问题
- [x] 在现有 delta 中区分工具发现与执行准入，保留原历史被动语义及继承 Scenario
- [x] 移除历史期间隐藏目录和初始化目录缓存，复用现有 ACP 恢复与 MCP 通知
- [x] 执行真实 bridge/stdio MCP 的成功、拒绝、恢复与目录更新回归
- [x] 执行真实 Codex 重启后的工具调用与原生继续路径，记录实际证据边界
- [x] 执行 OpenSpec、Scenario coverage、相关运行时检查并独立提交 fix；实际结果见 [修复记录](mcp-recovery-fix.md)


## 11. 历史读取与 Change 阶段、工作区存续解耦

- [x] 归集 Accept 回收目录与历史读取提前拒绝的同根因问题，核对 Current、Provider 绑定和实际数据
- [x] 在既有历史 delta 中明确读取独立于 Change 阶段和工作区存续，同步 design 和精确 Scenario coverage，并移除 Host 的目录存在性提前拒绝
- [x] 验证 Provider 失败与重试、历史缓存、原身份和执行门禁，并接入既有 Codex live Catalog
- [x] 执行真实 Codex 的目录回收后冷启动历史恢复；记录原生 UI 未验收与基线 Catalog 问题

完整证据边界见 [修复记录](done-workspace-history-fix.md)；既有发布、Current 与 Human 验收门禁不受本次工程修复改变。

## 12. 冷恢复使用最后一个持久 Turn 的权限

- [x] 确认冷恢复自行选择 requestApproval 与已持久 Turn 权限不一致的根因，限定于历史连接准备
- [x] 补充既有历史 delta、design 与三个精确 Scenario coverage 地址
- [x] 由 SessionController 读取最后一个持久 Turn 权限并传给 ACP Host，保留热连接与旧数据默认值
- [ ] 回归验证最后一个失败或中断 Turn、历史失败重试、同权限续聊复用、显式权限变化与缺失字段
- [x] 完成生产编译、OpenSpec、Scenario coverage、Catalog 与格式检查，保留 Host/真实 Codex 未执行记录
- [x] 按用户明确指示局部推广三个权限场景并更新 Catalog；基线测试修复由其他上下文处理

实际进度、验证阻塞与证据边界见 [冷恢复权限修复记录](cold-history-permission-fix.md)。

2026-10-17 Human 最新决定：直接合并并推广，基线修复不由本上下文处理。前述回归任务仍未完成，不能从本次工程合并或 Current 采用推断通过。
