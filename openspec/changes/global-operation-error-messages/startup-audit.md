# 启动时序审计

范围是桌面 Host setup、应用存储准备与激活、Renderer 从启动观察到 Project 激活和首个工作区。Project 再打开、退出取消和首次注册仅审查与启动共用的入口。以源码路径和现有浏览器回归为证据，未测量原生启动耗时。

| 阶段 | 所有者与当前顺序 | 审计判断 |
| --- | --- | --- |
| Host setup | `app_bootstrap.rs` 安装 Git 观察、诊断、进程接收器和窗口，再启动应用准备；准备前 IPC 只开放诊断、准备、恢复和退出。 | 这是应用级注册；放在 Host setup 合适。 |
| 应用准备 | `startup_preparation/application.rs` 先准备 App 存储，再建立并发布 RegistryState。注册表、应用数据库和必须的业务 owner 在这一阶段建立。 | 这些是业务 IPC 的前置条件。Preview 安装材料准备也在此串行执行，但失败只保留诊断，属于可后移候选。需保留安装 owner 对未结发布和并发访问的保护。 |
| Renderer 启动 | `main.tsx` 在挂载业务页面前安装应用错误观察；`useStoragePreparation` 订阅进度再读初始快照。退出、Git 等待、Rail 排序订阅是窗口级。 | 订阅优先有助于消除首读竞争。初始准备快照依赖订阅成功，现有焦点补读虽能恢复，仍有首读空窗。 |
| App Running 后 | Host 登记 Session 清扫、消息队列、暖机和 Connector 检查，再发就绪事件，随后启动未结项目移除与已配置 Agent 连接。Renderer 启用项目库、Node 状态、更新观察、权限摘要及 Agent 配置和目录快照读。 | App 级任务无需等 Project。连接与暖机会启动 Provider，但不属于打开工作区的前置条件。Registry 列表读由 Agent actions effect 顺带触发，生命周期时点正确，职责归属不准确。 |
| Project 准备与激活 | `prepare_project` 在 App Running 后按本次打开身份发起。Host 先检查登记、路径及关闭/移除冲突，然后检查 Git、存储版本和未结请求；取得写租约、打开数据库、恢复业务和暂停自动推进后发布 Active。 | 存储和业务恢复须先于 Project 准入。普通打开与首次管理分开，后者额外运行本次 setup。 |
| 首屏和后台 | App 核对打开请求、路径、Active 和适用 setup，显示 Board 或恢复目标路由。页面负责自己的读取。可见工作区通知 Host 发起本进程首轮模型发现。 | 当前门槛与用途相符；Board 列、Rail、模型和隐藏路由相互独立。 |

## 可复现或可定位的问题

1. **丢失准备事件会卡住打开。** `useStoragePreparation.ts` 的普通 Project 回读依赖 focus/visibility，打开等待中没有独立对账触发。已有 `missed Host completion notification reconciles by snapshot` 浏览器场景在本次修改前的 Git 基线已复现，Project 仍在准备页。初始应用事件订阅失败也会跳过首次快照读。
2. **启动诊断发布已修复。** 应用准备收束时替换诊断、Running 后追加恢复诊断，都在快照可读后发出既有诊断变更事件。全局观察器与 Projects 诊断订阅建立后首读，Host 变更可触发补读。同一源错误经重复快照观察只产生一次 Toast。
3. **语言和外观初始化带有渲染副作用。** `useLocale`、`useTheme` 在 render 时访问本地存储并写应用 store，失败也在 render 上报。应由应用初始化 owner 在首次挂载前建立一次可用默认值，渲染只消费快照。
4. **可选安装恢复与必要准备串行。** `prepare_installations` 在 RegistryState 建立之前执行，错误已允许降级，成功仍占用启动关键路径。需先核对 Preview 使用方的准入和恢复所有权，再将此任务移到 App Running 或首次访问。当前未测量耗时。
5. **维护注册存在部分成功的观察边界。** `commit_application_activation` 先提交 Running，再依次登记多个维护任务。Renderer 就绪事件在登记之后，但同步快照和 Host IPC 可观察已提交的状态。某个维护注册失败时应按能力检查是否需要重试，不能把所有维护任务变成启动门槛。当前仅从调用顺序确认窗口，未复现业务竞态。

## 全局故障分级

- 必需的 App/Project 准备、执行与消息提交、写入和保存、升级安装与退出清理，以及未知或处理失败的结果保留 Error。可手动重试也不改变本次任务失败的事实。
- 已明确可以降级的读取或探测用 Warning。当前包括 Agent 模型与配置读取、可选运行时或 Connector 检查、版本更新查询、Preview 活动、历史与诊断日志读取、存在安全默认值的启动配置读取。分类使用命令或结果 owner 的语义，不使用错误码或文案。
- 已定义的预期认证、停机准入拒绝、会话占用和历史回放继续遵循原有通知资格。页面本地诊断与重试保留。未知生产者统一按 Error 处理，只有确知影响和安全恢复路径的边界明确给出 Warning。
