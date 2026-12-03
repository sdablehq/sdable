## ADDED Requirements

### Requirement: 新版启动统一完成业务前数据准备

App 内更新安装与商店、手动替换等外部更新后的新二进制 SHALL 使用同一业务前数据准备入口。Host SHALL 根据实际数据格式恢复未完成维护并自动执行已声明支持的升级，之后才开放对应业务。软件安装、软件版本变化或重启成功 SHALL NOT 被当成数据准备成功。

#### Scenario: 内部安装后准备数据

- **WHEN** 已验证的新 App 完成安装并启动
- **THEN** 新二进制 SHALL 使用自己携带的格式声明与执行器，在业务初始化前完成所需数据准备
- **AND** 老二进制 SHALL NOT 预先执行其不拥有的新格式转换

#### Scenario: 外部安装缺少更新记录

- **WHEN** Human 从商店、安装包或手动替换启动新 App，且没有旧 App 的下载或更新请求记录
- **THEN** Host SHALL 仍执行相同实际格式检查、原请求恢复、支持来源自动升级及业务门禁
- **AND** 不需要迁移的数据 SHALL 直接继续，不以软件版本变化强制重写全部 Store

#### Scenario: 安装完成但数据准备失败

- **WHEN** 新 App 已安装而应用或 Project 的数据准备失败
- **THEN** Host SHALL 保留原件、备份及维护身份并呈现对应范围的恢复入口
- **AND** SHALL NOT 自动回滚软件/数据、重放业务或把失败重复报告为已知旧格式的通用启动错误

## MODIFIED Requirements

### Requirement: 安装复用应用停止权威

Host SHALL 在下载校验完成后保留 ready 状态，由 Human 点击更新并重启决定安装时机，空闲 SHALL NOT 触发自动安装。安装边界 SHALL 暂停新执行接纳并重新检查活动工作；有需要中断的工作时 SHALL 要求一次明确停止确认，没有该工作时 SHALL 不显示空确认。获准后 SHALL 复用统一领域停止、回执结清和必要连接关闭，不创建 UI 生命周期。

#### Scenario: 下载完成且空闲

- **WHEN** 下载校验完成且安装门禁内没有活动工作
- **THEN** Host SHALL 保留已验证包并显示更新并重启入口，等待 Human 决定安装时机

#### Scenario: 下载期间开始新会话

- **WHEN** 下载期间新会话被接纳且在安装边界仍运行
- **THEN** Host SHALL 保留更新并等待 Human 确认，不自动中断该会话

#### Scenario: Human 确认或取消更新

- **WHEN** Human 点击更新且 Host 发现需要中断的工作，Human 响应停止确认
- **THEN** 同意 SHALL 停止并持久化后安装重启，取消 SHALL 保持会话继续运行与下载结果可用

#### Scenario: 停止或持久化失败

- **WHEN** 更新前停止或持久化失败
- **THEN** Host SHALL 阻止安装并保留具体失败和重试入口，不自动重跑已停止的工作

#### Scenario: 安装失败

- **WHEN** 已验证包安装失败
- **THEN** App SHALL 报告具体失败，不宣称更新成功；无法确认安装结果时 SHALL 保留未定状态，阻止再次下载或安装，并提供重启并重新检测入口
- **AND** 数据准备或活动工作尚未收束时 SHALL 拒绝该恢复重启；检查更新成功 SHALL NOT 清除安装未定状态
- **AND** 只有安装结果可确认且原运行状态有效时 SHALL 恢复正常入口；结果未定时 SHALL 先核验安装身份再提供恢复，不盲目重复安装

#### Scenario: 既有 Session 在安装时发送新 Turn

- **WHEN** 已存在的 Project Discussion 或 Change Session 在停止范围收敛后尝试登记新 Turn
- **THEN** Host SHALL 在与安装门禁相同的临界区拒绝登记，且 SHALL NOT 接纳 Human event 或派发 Provider
- **AND** 门禁之前已登记的 Turn SHALL 包含于活动快照与停止范围

#### Scenario: Turn 已终态但 Action 回执尚待结算

- **WHEN** 停止已等待项目内活跃 Turn 登记清空，但其持久化终态回执尚未同步到 Action
- **THEN** 旧 Action 展示回执 SHALL 不作为停止返回或安装的门禁，不运行补账
- **AND** 最终活动工作快照 SHALL 继续检查真实未结束 Turn、保存 owner 与资源关闭，不从展示差异推断实际工作仍在执行

#### Scenario: Agent 连接仍未收敛

- **WHEN** Turn 已结算但 Host 仍拥有未关闭或关闭结果未知的 ACP 连接
- **THEN** 更新门禁 SHALL 将该连接作为待收束资源保留，未确认时 SHALL 保留下载结果与更新入口
- **AND** SHALL NOT 从空 Session 注册、Prompt 终态或配置失效推断该连接已退出

#### Scenario: 正常关闭连接与超时重试

- **WHEN** 已确认的应用退出或更新等待 Agent 领域结算完成
- **THEN** 连接所有者 SHALL 关闭 ACP stdin 并有界等待自己启动的直接子进程退出
- **AND** 超时、异常退出或记录保存失败 SHALL 阻止安装，保留所属连接与具体错误供显式重试，SHALL NOT 重跑 Prompt
- **AND** 正常关闭回执 SHALL 仅表示所属 ACP 连接退出，不得声称任意 Provider 的所有后台工具与独立后代均已退出

#### Scenario: 连接替换与未完成关闭记录

- **WHEN** Session close、Provider 失效、连接替换发生
- **THEN** Host SHALL 保留未收敛的连接所有权；Session close SHALL 等待协议回执后才移除本地 Session 注册
- **AND** 本 App 实例内未完成关闭的 owner SHALL NOT 因缓存移除而丢失；已等待退出的连接 SHALL 不再阻止后续更新
- **AND** 首次异常退出 SHALL 明确拒绝本次安装；后续显式重试 MAY 确认同一直接子进程已被回收并返回异常退出后的恢复说明，不得冒充正常关闭
- **AND** 普通 Turn Stop SHALL 保持当前 Session 的取消语义，不触发连接级关闭
- **AND** 本批 SHALL NOT 将 App 重启、无内存 owner 或连接退出作为跨重启遗留工具已清理的证据


#### Scenario: 空闲时点击更新并重启

- **WHEN** Human 点击更新并重启且 Host 在安装门禁内确认没有需要中断的工作
- **THEN** Host SHALL 不再弹停止确认，完成必要持久化与清理后安装并重启
- **AND** 下载完成本身 SHALL NOT 被解释为该次安装授权

#### Scenario: 确认期间新工作进入

- **WHEN** 停止确认显示期间活动工作集合发生变化
- **THEN** Host SHALL 将确认绑定到其请求身份、revision 和已展示活动范围摘要，并在原子安装准入内验证；过期确认 SHALL 被拒绝并重新展示，不得默默中断确认范围之外的新工作
- **AND** 取消 SHALL 只释放本次请求拥有的 fence，SHALL NOT 解除其他退出、移除或维护的门禁
