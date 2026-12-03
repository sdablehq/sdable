## MODIFIED Requirements

### Requirement: Bundle 持有连续执行上下文
Bundle SHALL 拥有环境准备、上下文绑定、连续 Setup/Start 内容、readiness 与专属观测；直接运行进程 SHALL 经 Host 的唯一登记与执行边界创建。Host SHALL 使用公共阶段协议记录结果，不拆分 Shell 状态，并拥有已登记进程组与私有运行目录的核验和回收。运行器 SHALL 使用所依赖库或平台已有的正常关闭能力级联清理内部资源。

#### Scenario: 本机 Setup 状态传入 Start
- **WHEN** 用户 Shell 初始化成功且 Setup 修改导出变量、工具选择或工作目录
- **THEN** Start SHALL 在同一 Shell 中观察这些变化且没有 Host Node PATH 覆盖

#### Scenario: Setup 或环境初始化失败
- **WHEN** 初始化超时、失败或 Setup 非零退出
- **THEN** SHALL 保留精确阶段并阻止 Start，由 Host owner 停止所属资源，主失败和次生清理失败保持可追溯

#### Scenario: 容器和本机共用执行合约
- **WHEN** Web、backend 或 Tauri 被资格测试或真实 Attempt 启动
- **THEN** SHALL 使用同一 Bundle 配置与结果合约，并经 Host 通用进程入口登记直接运行进程；容器、浏览器和技术辅助资源的正常关闭由所属运行器级联完成
- **AND** Host SHALL NOT 接收容器实例身份或加载 Bundle 专用清理器，Bundle SHALL NOT 维护平行进程登记

#### Scenario: Tauri Provider 经 Service 入口导入
- **WHEN** Service Bundle 入口导入 Tauri Provider 启动运行
- **THEN** Provider SHALL 从自身模块目录定位已打包的 Host 启动客户端适配器，不受进程入口目录影响；最终资源身份核验与回收由随 Host 交付的 owner 完成
- **AND** 启动失败后的清理和重试 SHALL 使用同一资源归属

### Requirement: Bundle 运行可对账并保护资源
Host SHALL 保留运行身份、资源代次和未完成状态，并通过随 Host 交付的 owner 提供资源查询、停止与恢复。Bundle 的专属观察不替代资源对账。未知启动结果 SHALL 先对账，不能重复创建资源；原 Bundle 可用性 SHALL NOT 成为资源清理前提。

#### Scenario: Host 或 Bundle 重启
- **WHEN** 运行结果未知
- **THEN** Host SHALL 使用资源归属记录及真实资源核对代次，返回运行、停止或无法确认；缺失原 Bundle 时仍可停止，不自动重放原版本运行

#### Scenario: 清理失败或版本仍被引用
- **WHEN** 清理失败或 Bundle 仍被运行引用
- **THEN** SHALL 保留日志、运行目录、归属和未完成事实并拒绝破坏性卸载；正常升级仅在无占用时切版，缺包清理不依赖恢复旧材料，历史引用不要求长期保留非活动版本

### Requirement: 启动项以整体执行验证
Host SHALL 以项目当前默认启用启动项的完整依赖闭包作为唯一测试范围，在一个临时工作区中按依赖就绪顺序执行，共享依赖只启动一次。用户主动测试 SHALL 使用当前已安装 Bundle 校验参与 Service 的配置，新 Bundle 拒绝配置时明确失败，不回退。检测与升级请求 SHALL NOT 改变已冻结运行；有未结运行或启动测试占用时 SHALL 禁止升级，用户经原入口完成清理后才可切版，保留 Attempt、Workspace 和历史事实，后续显式启动重新冻结。运行开始后 SHALL 固定配置、版本、目标引用、Node 与工作区准备命令。

#### Scenario: 多节点整体启动与失败清理
- **WHEN** 用户从启动项图触发测试
- **THEN** Host SHALL 持久化整体和逐节点阶段、日志、失败及版本，全部节点就绪并清理成功后才记为通过
- **AND** 失败 SHALL 阻止后续启动并逆序清理本次资源；清理失败保留工作区，下一次主动测试先恢复清理，不重复创建资源
- **AND** 分配工作区前的 Bundle 解析与配置校验失败 SHALL 同样结算为失败并进入清理，不得因同步调用跨入异步执行边界而遗留永久运行中的初始记录

#### Scenario: 更新配置后保留上次结果但资格失效
- **WHEN** 配置、依赖、启用目标、Node 或工作区准备发生变化
- **THEN** 上次整体结果 SHALL 保留，但当前配置的通过资格失效，不自动测试
- **AND** 用户再次测试才替换显示的最新记录；旧单节点测试入口与协议 SHALL 移除，旧记录不冒充整体测试

#### Scenario: 仅升级 Preview 后保留资格并提示
- **WHEN** 配置与测试范围未改变，仅参与测试的 Preview Bundle 版本发生升级
- **THEN** SHALL 保留上次结果及通过资格，以非阻断 warning 标明已测试版本和当前版本，明确新版本尚未测试
- **AND** 主动重测 SHALL 固定当前兼容版本及摘要；失败结果 SHALL 取代旧通过，协议或配置不兼容 SHALL 阻止执行而非仅提示

#### Scenario: 启动项图呈现整体测试
- **WHEN** 用户查看启动项图
- **THEN** SHALL 在图内提供通用“测试”左右结构条目，右侧显示测试状态和唯一测试按钮；按钮打开 dialog，先选择测试分支，点击下一步才开始测试
- **AND** 执行页 SHALL 用上方大节点阶段线和下方当前大节点内部阶段线投影 Host 状态；实际运行节点闪烁，下方阶段线在大节点切换后延迟 1.2 秒自动切换，允许查看前一节点最终状态，不延迟真实执行
- **AND** 内部阶段线下方 SHALL 有内容展示区，以三角指向当前展示节点；分支选择页 SHALL 在底部集中呈现普通取消与下一步，执行中 SHALL 在底部呈现无边框 danger 取消测试及不可用的有边框 primary 完成按钮，并在顶部提供只关闭详情的入口；测试通过且清理完成后 SHALL 仅在底部呈现可用的完成按钮；失败或未结算且不在执行时 SHALL 保留顶部关闭详情及不可用的完成按钮，不重复提供与关闭等价的底部取消
- **AND** 图仅有一层容器边框；节点配置和接入检查保持可达；关闭详情不停止测试，重新打开或重启应用后可读取持久化结果

#### Scenario: 用户取消正在执行的测试
- **WHEN** 用户在执行页点击取消
- **THEN** Host SHALL 按当前测试身份登记取消，停止启动后续节点；已发出的操作在既有超时内收束后逆序清理资源，取消结果不得授予通过资格
- **AND** UI SHALL 显示等待操作收束和清理的状态，不提前宣告已停止；过期测试身份不能取消另一轮测试，分支选择页取消不启动测试

### Requirement: Preview 启动与清理遵循同一进程归属

Host SHALL 给予 Preview Provider 完整 Service 启动预算和有限清理余量。Host 资源 owner SHALL 在实际 Service 命令执行前持久登记受管资源身份，SHALL 在停止时验证身份、按既有关闭策略终止受管集合并确认退出；超时或中断恢复 SHALL 使用同一记录且不加载 Bundle。未确认进程退出时 SHALL 保留记录及工作区，SHALL NOT 声称清理成功。

#### Scenario: 冷启动使用完整预算

- **WHEN** Service 启动超过 90 秒但仍处于配置的启动预算
- **THEN** Host SHALL 继续等待 Provider 的成功或明确失败

#### Scenario: 停止包含忽略 TERM 的子进程

- **WHEN** Service 进程组包含不响应 TERM 的子进程
- **THEN** Host owner SHALL 在该操作既有策略允许强制终止时，于有限等待后发送 KILL，并在确认无可运行成员后报告停止；正常应用退出未获强制授权时 SHALL 返回待关闭，不自动转为强制

#### Scenario: Provider 在启动后被中断

- **WHEN** Provider 尚未报告 Ready 就被中断
- **THEN** 后续清理 SHALL 从启动记录找到进程组并停止，再清理工作区

#### Scenario: 已记录的 PID 身份不符

- **WHEN** 已记录 PID 对应的当前进程身份不同
- **THEN** Host owner SHALL 拒绝发送信号，并保留可诊断失败

## ADDED Requirements

### Requirement: Preview 资源由 Host 登记并独立回收
Host SHALL 在直接运行进程执行前，以既有 Project、所属 Attempt 或启动测试、Service 与运行代次持久登记进程身份、受管进程组和私有运行目录，并在登记成功后放行执行。通用登记、身份核验、退出通知、等待和目录回收 SHALL 随 Host 交付，不依赖可删除 Bundle、Node 入口、配置校验器或可选驱动。正常停止、缺包清理、退出和删除前回收 SHALL 复用同一资源 owner，不新增平行业务状态或运行登记。资源层 SHALL 仅消费通用执行请求与所属进程身份，不解析 Bundle 配置、容器实例或 readiness，不按 Bundle ID / 版本选择清理实现；命令与环境准备、内部资源的正常级联关闭 SHALL 由 Bundle 运行器负责。完成条件 SHALL 限于已登记执行单元退出和本次操作要求的目录处理成功；异常终止后未登记且已脱离进程组的后代零残留不属于本次支持范围。

#### Scenario: Bundle 缺失且 Host 已重启
- **WHEN** 已登记 Preview 的原 Bundle 目录或 manifest 缺失，Host 重启后收到停止或删除前回收请求
- **THEN** Host SHALL 在无需恢复、下载或执行原 Bundle 的情况下核验该运行代次，回收所属资源并按真实结果结算
- **AND** 另一 Project、Attempt 或运行代次的资源 SHALL 保持不变

#### Scenario: 资源登记失败
- **WHEN** 资源准备或实际进程身份的持久登记失败
- **THEN** 用户执行 SHALL NOT 被放行，已创建资源 SHALL 由持有真实句柄的 owner 回收
- **AND** 主失败及回收失败 SHALL 保留，未确认清理时不得发布成功回执

#### Scenario: 登记与运行结果之间中断
- **WHEN** Host 或 Provider 在准备、登记、放行或 readiness 结果返回之间中断
- **THEN** 恢复 SHALL 根据同一记录和真实资源区分未执行、仍存活、已结束及无法确认
- **AND** 登记与放行前 owner 消失时，等待放行的子进程 SHALL 随控制通道关闭退出，不遗留未登记的孤儿；恢复 SHALL NOT 因缺少 Ready 或成功回执自动重放启动命令

#### Scenario: 清理回执已写而运行投影未结算
- **WHEN** 同代 Service 已发布有效清理回执，但 RuntimeStore 尚未完成结算且 Bundle 已缺失
- **THEN** Host SHALL 幂等认可该 Service 的完成事实，并继续核验 Tilt、worker 与控制辅助 owner
- **AND** 全部相关 owner 确认完成后才结算整组，不再次加载旧包或把单个回执扩张成整组成功

#### Scenario: 旧清理结果晚于新运行返回
- **WHEN** 旧运行的停止结果或回执在新的运行代次已建立后返回
- **THEN** 该结果 SHALL 只能结算其原代次，不能停止、覆盖或释放新运行
- **AND** 新启动 SHALL 使旧完成回执不再适用于本次资源

#### Scenario: 容器或辅助资源尚未释放
- **WHEN** 某个 Service 进程已退出，但同次 Preview 的已登记进程组、监督 worker 或控制辅助进程尚未退出
- **THEN** Host SHALL 继续通知并等待这些已登记执行单元，不以单个 Service 的结果提前结算整组
- **AND** 正常关闭期间运行器 SHALL 级联结束其内部容器或浏览器；已登记执行单元的关闭失败 SHALL 保留诊断和重试，其他独立 owner 仍有关闭机会

#### Scenario: 缺包同时缺少可靠资源归属
- **WHEN** Bundle 缺失且记录未知、必要归属信息缺损、PID 或代次不符、进程集合边界无法证明，或另一 live Host 仍拥有 lease
- **THEN** Host SHALL 保留可诊断的未确认状态，不发送猜测信号、不扫描名称杀进程、不发布 settled
- **AND** 缺包或文件不存在本身 SHALL NOT 被用作资源已清理的证据

#### Scenario: 接入明确支持的旧资源记录
- **WHEN** 所属存储维护接入已精确登记并验证的历史资源记录
- **THEN** 转换 SHALL 保留归属、业务身份、原 Bundle 引用、已知运行结果及未完成事实，并遵守所属数据版本的原子转换与重读验证
- **AND** 转换 SHALL NOT 执行 Provider、发送信号、重放业务命令或制造整组清理成功；未知来源 SHALL 保留原件并拒绝猜测转换

#### Scenario: 不同 Bundle 共用资源能力
- **WHEN** Web 与 Tauri 等不同配置形状的 Bundle 启动直接运行进程
- **THEN** 它们 SHALL 经同一通用进程能力完成登记、身份核验、退出通知与等待，资源层不解释各自配置且不要求按 Bundle 身份增加分支
- **AND** Bundle 材料变更或缺失后，已登记资源 SHALL 仍可按原身份回收；专属配置校验、执行内容与 readiness 继续由 Bundle 负责

#### Scenario: 资源形态超出 Host 合约
- **WHEN** Bundle 声明旧资源执行协议，或向 Host 提交容器实例清理字段、专属适配器或任意清理脚本等已替换的资源请求
- **THEN** Host SHALL 在执行前明确拒绝旧协议及旧字段，资源执行协议 v2 仅接纳通用进程与既有运行归属；此执行协议版本不改变持久记录版本
- **AND** 运行器在自身内部使用库创建并正常关闭容器或浏览器 SHALL NOT 因需要内部清理而被拒绝；Host SHALL NOT 动态加载其清理实现

#### Scenario: 正常关闭沿运行器级联
- **WHEN** Host 请求停止 Web 或 Tauri Preview 的已登记运行进程
- **THEN** Host SHALL 通过既有控制管道关闭或 SIGTERM 通知该进程，并等待运行器完成内部资源关闭后退出
- **AND** 超时 SHALL 遵循该操作已有的正常或显式强制策略，发送通知本身不得被当作退出完成

#### Scenario: 异常终止不扩大回收范围
- **WHEN** 已登记运行进程被强制终止或异常消失，内部后代可能已脱离已登记进程组
- **THEN** Host SHALL 仍核验已登记执行单元并处理其私有目录，不为追踪未登记后代新增资源登记、浏览器启动器或专用平台清理路径
- **AND** 所有已登记执行单元及本次目录操作完成后可以结算，结果 SHALL NOT 声称已证明任意后代或平台资源零残留

#### Scenario: 私有文件限定本次运行目录
- **WHEN** Bundle 运行器创建本次 Preview 的可写实例、临时文件或浏览器运行材料
- **THEN** 这些可回收文件 SHALL 位于 Host 分配的本次运行目录内；共享镜像、内核缓存、源码和正式 Evidence SHALL 保持各自已有归属
- **AND** 停止 SHALL 保留既有日志与历史策略，删除前 SHALL 先关闭已登记执行单元再删除所属目录；目录删除失败 SHALL 保留可重试失败
- **AND** 已登记执行单元完成关闭后，新代次显式启动 SHALL 重新准备其私有可写实例空间，不因前代临时磁盘残留失去重试能力；日志、Workspace 与共享缓存不随该准备清除
