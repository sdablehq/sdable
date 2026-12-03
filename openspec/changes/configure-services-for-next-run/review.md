# Independent review

日期：2026-10-09。两个 reviewer 均使用独立上下文，不参与实施；仅做有边界只读审查。

## 归集结果

| ID | 现象与触发 | 根因与责任边界 | 决定 |
| --- | --- | --- | --- |
| CR1 / P2 | 同一 Attempt 从 Preview A 改为 B 后默认连接、捕获或查看误报多个 Preview，Agent list仍列旧 A | 新运行保留历史 Binding，但当前交互解析与历史材料读取共用全量 Binding；当前目标必须按本轮 Basis 有效服务和 digest 解析；旧 Viewer lease 的释放仍按原租约归属 | 接受；当前交互统一筛选，历史 Capture 读/删与既有 lease 释放保留原归属；验证 B 当前、A 历史与原 lease 释放 |
| CR2 / P2 | A/rev1→保存 B/rev2→保存 A/rev3→再次运行，Basis 仍记录 rev1 | adopt_runtime_basis 的复用判等遗漏 selection_revision，准入修订无其他持久来源 | 接受；显式采纳比较修订，相同完整输入仍复用；普通 Preview 不变 |
| 接线检查 | 显式启动新分支未调用原 resolve_current_service 的 Bundle 配置校验 | 一次输入捕获移动了职责，资格与安装状态检查不能替代 Bundle validate | 保持既有校验责任；在准入构造复用该 owner 并使用捕获的 Node，后续全部消费者使用同一已校验图；未虚构独立生产故障或新增配置规范 |

前端 reviewer 未发现有证据的 P1/P2：权限来自 Core，本轮空/未知分开，异步读取与保存隔离，Action 变化触发同 Change 快照重读，Current 与后续 delta 对齐。

上述问题作为同一后端收束批次处理。历史状态展示保留完整 Binding；禁止通过删除历史材料或放宽断言绕过 CR1。修复后只重复受影响审查及必要自动检查。

## 修复与复审

- 第一轮复审确认当前 resolver、Agent list、环境投影已复用 Core 的 Binding 当前归属判断；历史 Capture 读删继续通过历史 Binding 读取，未全局删除旧 Binding。
- CR2 已在显式采纳的完整输入判等中加入 selection_revision；普通 Preview 继续使用既有冻结选择路径。
- Bundle 配置解析重新使用原 owner 的 validate 调用，并传入本次捕获的 Node command；缺组件仍使用 ComponentsUnready，调用方不会提前创建 Action。
- 复审发现 CR1 同根因的一处收尾：end_preview_activity 释放旧 Viewer lease 不能使用仅当前目标的 resolver。begin_lifecycle 允许 Viewer lease 留存，A→B 后释放必须按原 lease 归属；serviceId 省略时也不能因历史目标数增加而拒绝。该项继续在同一批次修复，未扩展到无关生命周期改造。
- 最终复审确认旧 lease 释放由 PreviewController 的既有 activities owner 按 Attempt、可选 Service、leaseId 定位后复用 release_activity；省略 Service 可释放旧 A，错误 B 配旧 A lease 拒绝。新增邻近回归串接 A Viewer、生命周期准入、B Basis 与 lease 释放。当前 connect/capture 过滤没有放宽，CR1 收尾关闭。
- 两次后端复审均为只读静态核对，不声明执行结果；实际有限检查见 verification.md。
