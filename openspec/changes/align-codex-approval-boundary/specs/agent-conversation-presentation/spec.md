## ADDED Requirements

### Requirement: 有效权限请求在后台可发现且只在所属父入口回答

Projects 的所属 Project 行及所属父会话行 SHALL 从同一 Host 活请求投影显示待审批数量；来源 SHALL 包括实际 Project、根和源 Session。摘要 SHALL 只读取活运行时必要身份与展示资料，不为提示打开或扫描未激活的 Project 历史 Store。Human SHALL 经既有项目与会话导航进入所属父会话交互面板，子详情保持只读。权限卡 SHALL 按 Host 返回的父 Session 归属呈现，子会话列表尚未加载来源行时也 SHALL 可作答。应用外壳 SHALL NOT 提供跨项目待审批浮层。新请求 SHALL 不抢焦点、切换页面、丢弃草稿或改变用户展开选择。投影 SHALL 复用既有失效通知、快照、共享缓存与 in-flight，不构成第二请求状态源。

#### Scenario: 在 Projects 和会话中找到待审批

- **WHEN** 有效主或子权限请求出现，而用户正在查看其他根会话、Project 或只读子详情
- **THEN** 所属 Project 行与父会话行 SHALL 显示真实待批准数量，Human 沿既有导航进入父 Session 后 SHALL 可查看请求来源并作答
- **AND** 请求出现本身 SHALL 不自动导航、不启动历史 Provider，也不预读其他 Project Session 数据库

#### Scenario: 面板显示真实操作与授权范围

- **WHEN** Human 查看待审批请求
- **THEN** 面板 SHALL 展示实际操作资料、来源、已提供理由、原生选项及明确范围，长命令/差异/目标 SHALL 可审阅，缺失资料 SHALL 如实标明
- **AND** 同 kind 的不同选项 SHALL 保留；无选项默认接纳，按钮 SHALL 不把 Turn/Session 范围伪装成单次操作，键盘和主题下保持可用

#### Scenario: 请求失效或界面重载

- **WHEN** 请求已被回答、取消或因执行/连接结束失效，或 UI 重载/窗口重新激活
- **THEN** 所有入口 SHALL 重新投影同一 Host 有效集合；失效请求不保留可操作按钮，仍有效请求不丢失或复制
- **AND** 响应失败 SHALL 保留真实原因，另一 Session SHALL 不显示该请求的成功或获得其授权
