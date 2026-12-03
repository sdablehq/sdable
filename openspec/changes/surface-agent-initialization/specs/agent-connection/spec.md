## MODIFIED Requirements

### Requirement: 模型目录由 Host 在应用运行期发现

系统 SHALL 在每次 App 进程首次显示已准备好的 Project 工作区之后，为已有通过配置测试的 Conversational Agent 在后台发现一次模型目录，并只在当前进程内持有结果。旧磁盘模型目录 SHALL 不被读取、迁移或作为失败回退；后续持久化 SHALL 不包含模型目录。Configuration Test SHALL 只证明配置和协议资格，不再保存 Catalog 检查或模型数量；工作区可见后的配置测试成功 SHALL 独立触发目录发现；此前通过配置测试的 Agent SHALL 纳入首轮自动发现。Settings 中 Human 显式发起的配置准备与重试保留原准入。启动发现 SHALL 按 Agent 投影初始化中、就绪或初始化失败，失败 SHALL 为本轮终态；未配置 SHALL 根据真实配置事实独立判断。完整一轮 Provider 模型发现执行 SHALL 允许最多 30 秒，各协议步骤 SHALL 共享从 Provider 探测开始计算的绝对 deadline，真实认证等操作 SHALL 保留各自期限，SHALL NOT 夹带程序版本预检。目录成功 SHALL NOT 推断 Live Connection 成功。

Host SHALL 对同一有效运行输入复用本进程内已就绪的模型目录。连接完成或重复准备本身 SHALL NOT 将该目录重置为加载中；输入变化、明确失效或已有合法重新发现触发仍 SHALL 使用原有发现与淘汰规则。普通发送、回车发送和方案的发送修改 SHALL 消费同一 Host 初始化与目录准入投影；确认或保存方案仍 SHALL 使用其独立准入。

#### Scenario: 重启自动发现新增模型

- **WHEN** App 进程首次显示已准备好的 Project 工作区，且已有通过配置测试的 Agent
- **THEN** Host SHALL 自动读取 Provider 当前模型目录，包含上游新增的可见模型
- **AND** 打开 Project SHALL 不等待目录发现。Board 可见后即后台启动；若恢复已有路由，则以该工作区可见为准，不额外挂载 Board。后续项目切换、窗口重新显示和组件挂载 SHALL 不触发重复启动
- **AND** 配置未验证的 Agent SHALL 等待显式配置测试通过后再发现

#### Scenario: 目录失败在使用位置恢复

- **WHEN** 目录发现失败或返回空目录
- **THEN** Host SHALL 保存本次运行的失败并拒绝依赖模型目录的新执行，SHALL 不改变已通过的配置测试或已有连接事实
- **AND** Settings 的 Agent 面板 SHALL 按 Agent 展示具体错误、原始诊断及重试。Composer SHALL 展示局部状态和该 Agent 的 Settings 入口；当前轮次的真实目录失败 SHALL 发布全局 Warning，并保留同一诊断身份；目录失败 SHALL NOT 进入 Project 打开门槛
- **AND** 已验证配置的 Agent SHALL 允许打开或切换输入区以查看当前状态、编辑文本草稿并访问 Settings；发送消息仍 SHALL 经过运行期目录准入
- **AND** 同一 Agent 正在发现时重复请求 SHALL 不启动另一探测

#### Scenario: 配置变更淘汰过期探测

- **WHEN** Runtime、认证选择或凭据变化，或重新执行配置测试
- **THEN** Host SHALL 清空旧运行期目录并使进行中的旧发现结果失效
- **AND** 工作区首次可见后，新配置通过验证 SHALL 自动发现新目录，旧请求迟到的成功或失败 SHALL 不覆盖新结果
- **AND** 已保存路由模型与参数 SHALL 保留，执行时 SHALL 根据当前目录拒绝不再支持的选择，不得自动替换

#### Scenario: 目录状态不作为常态配置展示

- **WHEN** Settings 展示 Agent 配置或目录发现完成
- **THEN** Runtime、Authentication 与 ACP 的常态配置表 SHALL 不显示模型目录行或已读取模型数量
- **AND** 模型选择处 SHALL 在发现期间显示加载，失败时指向 Settings 的恢复入口，成功后直接显示模型选择。Settings 内的意图模型选择可使用同一目录诊断与重试

#### Scenario: 启动初始化具有可见阶段和失败终态

- **WHEN** 首个工作区可见后，Host 为已通过配置测试的 Agent 发现当前目录
- **THEN** Host SHALL 按 Agent 投影初始化中，并在本轮完成后投影就绪或初始化失败
- **AND** 超时、执行失败或空目录 SHALL 结束本轮等待，失败 SHALL 保持到已有合法触发或 Human 显式重新初始化
- **AND** 单 Agent 的失败 SHALL NOT 阻止其他就绪 Agent 的正常使用，目录就绪 SHALL NOT 推断连接就绪

#### Scenario: 模型目录查询允许三十秒

- **WHEN** Host 执行模型目录查询
- **THEN** 完整一轮 Provider 模型发现执行期限 SHALL 为 30 秒，各协议步骤 SHALL 共享绝对 deadline，6 秒后仍未完成的查询 SHALL 能继续等待并接受期限内成功
- **AND** 到期 SHALL 以所属查询超时失败结束，SHALL NOT 被描述为已证实的结果接收或回收失败
- **AND** 真实认证等操作 SHALL 继续使用各自期限，不追加程序版本预检，App 外壳 SHALL 保持可用；进程清理 SHALL 继续使用既有独立有界预算，SHALL NOT 通过丢弃工作线程推断资源已停止

#### Scenario: 重新初始化恢复当前 Agent

- **WHEN** Human 在 Settings 对初始化失败的 Agent 执行重新初始化
- **THEN** Host SHALL 通过启动发现使用的同一运行期能力进入新一轮初始化中并在完成后投影就绪或失败
- **AND** 同 Agent 的在途请求 SHALL 去重，配置变更淘汰的旧成功或旧失败 SHALL NOT 覆盖当前事实
- **AND** 重试 SHALL NOT 更改配置测试、已有连接、Session 绑定或重放业务执行，未验证配置 SHALL NOT 借此绕过配置测试

#### Scenario: 连接完成保留同一输入的就绪目录

- **WHEN** 本轮模型目录已经就绪，随后连接准备完成，且实际 Runtime、Node 执行基础与认证输入仍与目录依据一致
- **THEN** Host SHALL 保留该就绪目录，SHALL NOT 仅因连接完成再次发现并短暂阻断发送
- **AND** 发现尚在进行时，相同输入的触发 SHALL 复用本轮发现；实际输入改变时 SHALL 按原有失效规则重新发现

#### Scenario: 初始化期间各发送入口一致反馈

- **WHEN** 当前 Agent 正在初始化或本轮初始化失败，Human 使用普通发送、回车发送或方案的发送修改入口
- **THEN** 这些入口 SHALL 一致阻止提交，并分别呈现正在准备或当前失败及对应的 Settings 入口
- **AND** 已有文本草稿 SHALL 保留，Host 仍 SHALL 在实际提交时复核当前目录与执行资格
- **AND** 方案确认或保存 SHALL 按其自身条件保持可用性，SHALL NOT 仅因 Agent 初始化被阻断
