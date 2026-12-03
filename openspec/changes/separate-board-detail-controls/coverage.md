# 验证记录

- Header 分区、Board 独立动作及 Change 停止。生产组件的浏览器场景验证轮次和组合停止控件、当前 Change 的组合停止 IPC、投影失败时仍可停止，以及 Board 无项目级 Stop All。契约检查同时核对动作分区和阶段语义。
- Play 的启动与恢复。控制路径复用原持久操作计划，只有原控制和 Change revision 仍匹配时才提交播放。启动后以原 Turn 身份观察释放。Host 的 feature 探针完成编译，未运行原生 Agent。
- 卡片查询。真实 SQLite 夹具在 80 / 800 条无关历史下，首轮前无控制记录或已有暂停记录均为 14 条 SQL；有当前轮次为 16 条。首列 15 条、续页 17 条、计数 4 条，Board 不再执行项目级停止资格查询。播放值由现有 Change 查询补充，首轮前两种状态分别为 320 和 325 VM steps。

Current 已同步 Board 与 Header 的独立读面和分区，合并旧导航差量。核对 Board 无项目级停止入口、Host 无通用停止接纳入口。项目关闭及移除仍调用有围栏的内部资源收束。Host 项目关闭计划测试通过，Board 与 Header 相关浏览器定向用例通过。受影响 Current 和剩余 Active Change 严格校验通过。尚无原生 Agent 恢复演练。
