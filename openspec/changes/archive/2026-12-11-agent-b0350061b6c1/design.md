## 配置与升级
现有 AgentConfiguration 使用 deny_unknown_fields。仅删除结构体成员会令合法旧配置读取失败。在既有存储边界识别历史 preferredAgents，转换时仅去掉该字段，保留其余有效字段、并发 revision 和原有错误检查。正常读取不触发写盘；下次成功保存由原子存储入口写出当前格式。新默认值、设置读取投影和当前工具目录均不再含此偏好。

## 所有入口
清理两处 UI、计数/容量、Host 命令 set_preferred_agents、设置工具 sdable_update_preferred_agents、生成类型和可发现能力。恢复会话重新使用当前工具目录；历史回执可读，过期调用沿用已有拒绝路径。默认 Agent/模型和用户的列表偏好是独立数据，迁移不从列表推导路由。无需新增按频率排序、自动选默认或改变启动策略。

## 旧规格
撤销常用列表独立要求，去除当前设置摘要、表外位置、默认选择派生中的名单引用，以及工具表中的专用写入项。核对 simplify-desktop-interface-copy、replace-session-groups-with-features、discover-agent-runtime-entrypoints 的同义条款，清除仍待合入的冲突行为并保留历史证据。