# service-runtime/preview-installation Specification

## Purpose

定义 Web 和 Tauri Preview 的独立安装身份、签名目录选版、占用、原子提交及失败恢复。Host 维护本机安装，运行消费者读取所属安装记录。

## Requirements

### Requirement: 安装操作发布所属进度

安装 owner SHALL 按组件和操作提供真实进度及失败阶段，控制页面只能观察其结果。

#### Scenario: Preview Bundle 正在安装

- **WHEN** Human 明确安装一个 Preview Bundle
- **THEN** Host SHALL 按该 Bundle 和操作发布下载、验证与发布进度，关闭详情不改变操作归属或结算。

### Requirement: Bundle 卸载资格由 Host 运行占用投影

Host SHALL 从已激活项目的冻结引用及已登记项目的实际资源根只读推导占用。整组回收完成后释放，未知须保留占用。升级和卸载在 Bundle 写锁内复核；共享缓存、全局旧目录不提供运行归属。

#### Scenario: 并行占用查询不争用资源写租约

- **WHEN** Settings 同时读取 Preview Bundle 与 Tilt 的占用，或资源 owner 正持有写租约执行操作
- **THEN** 统一占用查询 SHALL 只读已提交资源记录，不取得资源 WriterLease、不写回记录，也不因该写租约返回 Busy
- **AND** 查询只是观察快照；升级与卸载 SHALL 继续在既有 Bundle 排他使用锁内重新查询，实际资源操作仍须取得资源写租约

#### Scenario: 跨记录观察变化和真实读取失败

- **WHEN** 占用查询读取 main 与 helper 期间观察到记录 revision、运行代次或 helper 集合变化
- **THEN** Host SHALL 保留占用，不将不同快照拼接成清理完成；main 或任一 helper 尚未 stopped 也 SHALL 保留占用
- **AND** 路径、作用域、格式损坏或真实读取失败 SHALL 保留所属 owner 的结构化失败并拒绝管理操作，不按正常变化或空闲处理

#### Scenario: 使用中的 Preview 禁用所有卸载入口

- **WHEN** 任一 Project 的 Preview 正在准备、启动、运行、停止或尚未确认清理
- **THEN** 对应 Bundle 的列表菜单、详情按钮及已打开确认框 SHALL 禁用卸载并说明使用中
- **AND** 未被引用的其他 Bundle SHALL 保持其原有卸载资格

#### Scenario: 停止完成后释放占用

- **WHEN** Host 已确认相关运行停止且资源清理完成
- **THEN** Settings SHALL 刷新并恢复卸载入口
- **AND** 仅保留已停止的历史截图或冻结配置 SHALL NOT 单独阻止卸载

#### Scenario: 旧全局运行目录不参与 Bundle 占用

- **WHEN** 当前 Project 使用独立资源目录，而 App 全局 `preview-runtime` 仍保留旧 `attempts` 或 `tilt` 记录
- **THEN** 升级与卸载的统一占用查询 SHALL 仅根据各 Project 的运行状态和资源根判定，旧全局记录 SHALL NOT 阻止管理操作或触发占用读取错误
- **AND** 旧记录和共享 Bundle 材料 SHALL 保持不变；项目根内的未知归属、未结算资源和读取错误 SHALL 继续保留占用或拒绝，不能借排除旧全局目录跳过项目保护

#### Scenario: 项目资源和失败恢复保留所需版本

- **WHEN** 已登记但未打开的 Project 保留未结算资源，Service 已停止但其监督进程仍未完成清理，或已激活 Project 的运行或启动测试尚未清理完成
- **THEN** Host SHALL 保留当时活动安装和未结操作所需材料并拒绝卸载；材料已经缺失时 SHALL 保留运行占用并提供 Host 回收，不要求补回旧包
- **AND** 清理失败 SHALL NOT 释放占用，后续确认清理后 SHALL 可以卸载；历史引用不构成长期保留非活动版本的要求

#### Scenario: 旧页面请求和并发启动不能绕过保护

- **WHEN** Settings 上次读取后出现新的运行占用，或 Bundle 调用正在持有使用锁
- **THEN** 卸载命令 SHALL 在删除前拒绝并保留已安装材料
- **AND** 占用检查失败 SHALL 返回既有结构化错误，不移除 Bundle

### Requirement: Preview Bundle 由 Human 明确安装并原子发布

系统 SHALL 将可选 Preview Bundle 排除在 App 初始安装之外，并 SHALL 仅在 Human 从 Settings 明确请求时安装、升级或卸载。Host SHALL 分别保留当前已安装版本与 App 支持的可用版本，仅在可用版本更高时允许升级，并 SHALL 在发布前验证 Catalog 签名、Artifact Digest、大小、归档安全性、协议、平台和架构。安装与升级 SHALL 先验证完整材料，再以唯一活动安装记录原子发布；升级前 SHALL 通过统一占用查询和锁内回查确认目标 Bundle 无未结运行占用，升级命令 SHALL NOT 停止或重启 Preview。发布前失败 SHALL 保留原安装；发布后旧材料回收失败 SHALL 保留新版活动身份与可恢复的退役任务。卸载 SHALL 在无运行占用时，将活动安装身份移除与所属待清理材料记录在同一原子边界提交；提交前失败 SHALL 保留完整原安装，提交后清理失败或中断 SHALL 保持未安装并保留可重试的材料清理任务，不恢复部分删除的安装。

#### Scenario: 所需 Preview Bundle 尚未安装

- **WHEN** Human 或 Change 请求依赖未安装 Preview Bundle 的 Preview
- **THEN** Preview SHALL 保持不可用并呈现 Settings 安装入口或明确原因
- **AND** 系统 SHALL NOT 在执行路径中静默下载 Bundle

#### Scenario: Human 升级 Preview Bundle

- **WHEN** 已安装版本低于当前可用版本且 Human 选择升级
- **THEN** Host SHALL 复用完整安装验证，在目标 Bundle 无占用且锁内回查通过后原子发布可用版本，随后回收旧材料
- **AND** 下载、验证或活动引用提交前失败时 SHALL 保留先前有效版本；运行状态不因升级改变，发布后的退役失败按原提交恢复

#### Scenario: 当前版本不允许重新安装或降级

- **WHEN** 已安装版本等于或高于当前可用版本
- **THEN** Host SHALL 拒绝升级并且 Settings SHALL NOT 提供重新安装或升级入口
- **AND** 高版本 SHALL NOT 被静默替换为低版本

#### Scenario: Human 卸载 Preview Bundle

- **WHEN** Human 确认卸载一个没有未结运行占用的已安装 Preview Bundle
- **THEN** Host SHALL 使该 Bundle 的全部已安装版本不可达并更新为未安装
- **AND** 活动身份移除提交前失败 SHALL 保留完整原安装，不先删除安装材料
- **AND** 提交后清理失败 SHALL 保持未安装，呈现清理未完成的诊断与重试入口；项目配置、运行资源和历史事实 SHALL 保持原有责任边界

#### Scenario: 下载的 Bundle 验证失败

- **WHEN** Bundle 的签名、Digest、归档内容、协议、平台或架构验证失败
- **THEN** 安装或升级 SHALL 在发布前失败并保留可操作诊断
- **AND** 已安装的先前有效版本 SHALL 保持不变

#### Scenario: Bundle 验证成功

- **WHEN** 下载的 Bundle 通过全部验证且其所需文件可用
- **THEN** Host SHALL 在完整暂存材料持久后原子提交活动引用和发布结论，新版成为唯一运行版本
- **AND** Preview Provider SHALL 仅从已发布 Bundle 建立运行时

### Requirement: Bundle 版本不可用是预期配置状态

Host SHALL 按既有安装身份识别未安装或请求版本未登记。普通配置调用不扫描或重新验证材料，实际 manifest 读取及执行失败保留原错误。维护保留原占用保护，不改写冻结配置；资源停止仍可执行。

#### Scenario: 大版本升级后只有旧 Bundle

- **WHEN** App 要求新版本而本机只有旧版本
- **THEN** 模板不被调用，用户可进入环境包升级，配置命令直接调用也返回不可用状态

#### Scenario: 冻结版本缺失或安装恢复

- **WHEN** Service 请求未登记的版本，或 Human 已安装匹配版本
- **THEN** 未登记时 SHALL 保留配置和历史身份并返回版本不可用；若已登记但 manifest 读取或执行失败则返回原诊断。安装后显式刷新可读取模板，不自动重试保存或运行。

### Requirement: Preview 安装按独立版本与协议升级

Web 和 Tauri SHALL 分别从签名 Catalog 解析可用版本，从本机 manifest 读取已安装版本。协议不兼容须由显式升级完整版本恢复。

#### Scenario: 旧 Tauri Service 协议通过完整修复版本升级

- **WHEN** 已安装 Tauri Bundle 0.1.0 仍使用 Service 协议 1，Host 要求 Service 协议 2 和资源协议 2，且 Human 在无运行占用时选择已验证的 0.1.1 候选升级
- **THEN** 修复包 SHALL 经既有签名、摘要、大小、协议和原子发布入口成为唯一活动安装，提供匹配的协议声明与实际配置、执行入口
- **AND** 显式当前配置读取 SHALL 可执行 schema、templates 与 validate；新运行和旧冻结引用 SHALL 继续遵循既有 Service 配置及历史合约，不自动保存、迁移或启动

#### Scenario: 修复候选缺少匹配的 Service 协议材料

- **WHEN** 修复候选缺失协议声明、声明不兼容，或不能作为完整 Bundle 通过既有发布前校验
- **THEN** 安装 SHALL 在活动身份提交前失败并保留原安装和失败诊断
- **AND** SHALL NOT 自动补齐声明、回退旧执行入口或以项目配置修改掩盖交付失败

### Requirement: Preview 可用版本由签名 Catalog 决定

Host SHALL 为每个已支持的 Preview 身份维护统一版本取值，其中已安装材料由唯一活动安装记录选择并经本机 manifest 核验，可用候选来自选定 Catalog 当前平台与架构的有效条目，候选失败须明确保留。Settings、升级资格、安装目标和运行材料 SHALL 从该取值投影，不得在调用点另行选择版本。候选须先通过协议、身份、签名和归档元数据验证。App 内置的打包版本 SHALL NOT 决定可用版本、升级资格或安装目标。Catalog 检测失败不得让已安装材料失效。Human 安装或升级前 SHALL 重新读取并验证候选，不得静默使用失效的旧检测结果。

#### Scenario: Catalog 单独提升一个 Preview

- **WHEN** 签名 Catalog 仅将一个 Preview 更新到高于本机安装的兼容版本
- **THEN** 主动检测 SHALL 只为该 Preview 投影新版与升级资格，不要求更新 App 或另一个 Preview
- **AND** Human 选择升级时 SHALL 安装重新验证的该版本并保留此前有效材料直到原子发布成功

#### Scenario: Catalog 无法提供有效候选

- **WHEN** 来源不可读取、签名不通过、协议不兼容、当前平台架构缺项或同一身份存在重复候选
- **THEN** 对应 Preview SHALL 没有可用版本或升级入口，且 SHALL 呈现检测失败原因
- **AND** 已安装版本和冻结 Service 引用 SHALL 保持可用，不回退到 App 内置版本或旧候选

#### Scenario: Catalog 候选不高于已安装版本

- **WHEN** 已安装版本等于或高于重新验证的候选
- **THEN** Host SHALL 拒绝升级，不执行下载或替换

#### Scenario: 检测后 Catalog 变化

- **WHEN** Human 在检测新版后请求升级，Catalog 已改变或不可读取
- **THEN** Host SHALL 拒绝与已检测候选不一致的升级，要求重新检测；不得下载先前缓存的旧 URL，也不得静默改用新候选或降级

#### Scenario: 未检测时读取已安装版本

- **WHEN** App 重启或尚未执行主动 Catalog 检测
- **THEN** Host SHALL 从唯一活动安装记录与匹配 manifest 投影版本与运行材料，不扫描非活动目录选择最高版本，可用版本保持未知；读取 SHALL NOT 隐式请求 Catalog

### Requirement: Preview Bundle 本地测试来源

Registry SHALL 消费构建时固化的有效配置。对启用的 Preview，test 读取登记的本机 file Catalog，production 使用配置的正式 HTTPS Catalog。运行环境不能改写来源；来源不可用返回真实失败，Host 投影实际 sourceKind。

#### Scenario: 本地测试默认来源

- **WHEN** 最外层构建未提供环境参数并生成 test App
- **THEN** Registry SHALL 使用该构建固化的本地 Catalog，继续执行既有签名和安装验证
- **AND** 普通原生启动 SHALL 不依赖终端设置 Catalog 变量

#### Scenario: 发布配置覆盖测试默认值

- **WHEN** 构建选择 production 并启用 Preview
- **THEN** Registry SHALL 使用固化的正式来源，拒绝运行时和编译环境的模块私有 URL 覆盖。停用 Preview 的生产配置不要求该可选目录。

### Requirement: Preview Bundle 安装信息由本机权威只读投影

Host SHALL 只从已确认的安装记录解析当前目录、版本及来源；不确定状态保留原因。

#### Scenario: Human 查看 Bundle 安装信息

- **WHEN** 请求管理某个本机已安装 Bundle 的目录
- **THEN** Host SHALL 以 Bundle ID 解析实际安装目录，并在显式打开请求中打开该目录。不为未安装或目录缺失的组件创建或猜测路径。

#### Scenario: Bundle 安装信息无法确认

- **WHEN** 安装目录或身份无法确认
- **THEN** Host SHALL 返回相应不可用状态或真实读取错误，不提供推测的目录。

### Requirement: 组件身份与来源由声明决定

Host SHALL 核对本域已实现组件的声明身份、协议、入口与必需文件；目录中新增一项不会产生新的领域支持。

#### Scenario: 新增一个可独立下载组件

- **WHEN** 维护者为已实现并验证领域支持的组件增加独立下载制品
- **THEN** 其交付身份、版本、入口与必需文件 SHALL 来自来源清单并经过领域验证
- **AND** 共同下载与原子发布操作 SHALL 复用现有实现，不因来源条目存在而推断运行支持

#### Scenario: 组件声明协议版本

- **WHEN** 组件需要协议兼容声明
- **THEN** 该声明 SHALL 参与清单验证
- **AND** 不需要协议兼容的组件 SHALL NOT 被强制声明

### Requirement: 来源种类显式声明且不静默回退

安装 owner SHALL 从统一应用配置取得来源并报告实际 sourceKind。test 消费已准备的 file 材料，启用 Preview 的 production 使用 HTTPS；安装地址跨环境或来源不可用时拒绝并保留原安装。

#### Scenario: 发布来源不可用

- **WHEN** 配置指向发布来源且该来源不可用
- **THEN** 系统 SHALL 报告该来源的失败
- **AND** SHALL NOT 使用测试来源或已存在的本地内容完成安装

#### Scenario: 显式启用测试来源

- **WHEN** 构建入口显式选择 test 或按最外层缺省规则生成 test 配置
- **THEN** 安装 SHALL 继续执行既有的完整性与签名验证
- **AND** 组件状态 SHALL 标明来源为测试来源

### Requirement: 完整性与签名在发布前验证

系统 SHALL 在发布任何受管组件之前验证其大小、摘要与签名。任一验证失败 SHALL 阻止发布、保留既有已安装版本，并以可重试状态呈现失败，SHALL NOT 要求用户重装应用。

#### Scenario: 摘要与清单不符

- **WHEN** 下载内容的摘要与签名清单不符
- **THEN** 系统 SHALL 拒绝发布该组件
- **AND** 既有已安装版本 SHALL 保持不变
- **AND** 呈现 SHALL 为可重试的组件状态

#### Scenario: 签名不可用

- **WHEN** 无法取得或验证发布者的签名
- **THEN** 系统 SHALL 阻止发布
- **AND** SHALL NOT 降级为仅摘要校验

### Requirement: Preview 材料声明拥有必需文件清单

Host SHALL 在安装时按归档内的版本化材料声明验证入口与必需文件，普通重开后按活动安装记录读取已提交 manifest 的执行输入。

#### Scenario: 打包输入改变后安装和重开使用同一声明

- **WHEN** 发行的归档包含随实际入口和资源生成的版本 1 材料声明
- **THEN** Host SHALL 校验组件、入口、必需文件及归档内安全相对路径，原子发布安装。普通重开 SHALL 从 active 定位已提交的 manifest 读取执行输入，无需再次验证归档声明或遍历必需文件。

#### Scenario: 声明缺失损坏或声明文件不完整

- **WHEN** 安装或升级的实际交付验证发现材料声明缺失、损坏、版本不支持、身份或入口不符、路径越界或必需文件缺失
- **THEN** 安装验证 SHALL 拒绝发布；当次诊断若保留只返回错误，不保存执行资格，不回退静态清单或猜测材料
- **AND** 来源失败 SHALL 保留先前提交安装；已安装坏材料 SHALL 保留原字节和记录供显式维护
- **AND** 普通运行 SHALL 不先复验上述文件，未观察到的外部破坏 SHALL 报告实际执行错误

#### Scenario: 历史安装通过显式新版恢复

- **WHEN** 历史安装缺少材料声明，而 Human 选择已验证且版本更高的新 Preview 候选
- **THEN** Host SHALL 使用原有升级和原子发布路径恢复，并在失败时保留历史材料
- **AND** SHALL NOT 给历史 manifest 或 Service payload 回填新字段，亦 SHALL NOT 覆盖已发布相同版本的字节来绕过版本资格

### Requirement: 启动组件检查在所属异步边界返回确定结果

本域 SHALL 为实际启动提供所选服务的安装身份、资格与使用权。空服务选择跳过相关依赖；读取不另行执行环境探测。

#### Scenario: 四个启动入口在发布前完成检查

- **WHEN** 任一启动入口读取所选 Service 的安装、环境及资格记录
- **THEN** 系统 SHALL 使用实际配置和安装输入启动；不因历史诊断或未检查拒绝，保留真正资源占用与业务资格
- **AND** 环境预探测进程数 SHALL 为零；无 Service 跳过无关依赖，冻结选择和运行依据 SHALL 不变
- **AND** 启动后的真实失败 SHALL 进入原启动结算和补偿，不以历史 ready 掩盖

#### Scenario: 探测失败后显式重试

- **WHEN** 实际组件操作失败，随后 Human 修复并显式重试
- **THEN** 诊断只返回当次结果，不持久失败、不建立恢复资格；后续启动直接使用实际安装输入
- **AND** 实际启动失败后的显式重试 SHALL 直接执行，不夹带复检；失败、检测成功或安装完成 SHALL NOT 自动重放启动

### Requirement: 组件交付在异步 owner 等待并保留实际操作所有权

Preview 安装 owner SHALL 持有交付任务、使用锁及结算责任，调用方释放等待后仍负责实际交付结果。

#### Scenario: 组件交付直接等待 Catalog 和下载

- **WHEN** Human 请求 Preview Bundle 安装、升级、卸载、清理重试与状态读取
- **THEN** 异步 owner SHALL 按真实操作等待 Catalog、下载与发布前验证；状态读取和维护准入使用已提交环境结果，不重新发现 Node/npm 或探测外部程序；同步材料操作 SHALL 在有限 blocking batch 完成，不经 worker block_on 回到异步 I/O
- **AND** 候选重验和签名、大小、摘要、归档及材料验证失败 SHALL 保留原安装，成功 SHALL 仍通过原原子发布与安装记录结算

#### Scenario: 丢弃组件交付等待后仍保留租约与结算

- **WHEN** 已准入的组件操作仍在 Catalog、下载、文件发布或恢复处理中，而调用方停止等待
- **THEN** 所属操作 SHALL 登记到既有 App TaskSupervisor 并通过既有退出准入；操作任务 SHALL 持有使用锁及适用的写租约直至实际操作结算，并拒绝冲突操作
- **AND** 调用方丢弃观察后失败 SHALL 仍由原结果 owner 接收，App 正常关闭 SHALL 等待实际工作与结算，不把未结操作视为空闲；失败 SHALL 复用原有恢复和主错误附加次生错误的机制，Drop SHALL NOT 重新进入异步运行时执行恢复

### Requirement: 安装身份在原交付结算

Preview 安装 owner SHALL 原子发布安装身份；启动消费既有 manifest，目录检测与安装事实分别读取。运行占用保护维护，清理使用原提交回执。

#### Scenario: 安装成功后跨重启使用

- **WHEN** 组件完成原子发布及安装确认提交，随后 App 重启并发起业务操作
- **THEN** owner SHALL 读取既有安装身份与实际manifest执行输入，不复验材料、不持久诊断资格
- **AND** 材料发布或记录结算中断 SHALL 由原交付恢复流程收口，不从目录存在推断安装成功

#### Scenario: 维护失败与确认结果

- **WHEN** 新候选下载、验证或提交前操作失败
- **THEN** 原有效安装 SHALL 保留，失败候选不成为当前安装
- **AND** 诊断结果 SHALL NOT 改写安装身份、阻断执行或维护

#### Scenario: 卸载与并发使用

- **WHEN** Human 卸载组件，或安装替换与真实使用竞争
- **THEN** 原 owner SHALL 在实际写入或删除边界核验使用锁和占用，按既有原子退役与清理契约结算
- **AND** 活动身份提交移除后确认 SHALL 立即不再适用；提交前失败保留原安装，提交后待清理 SHALL 不冒充已安装 ready
- **AND** 已登记运行的停止与清理 SHALL 不要求材料、Node 或环境 ready

#### Scenario: 外部删除材料不触发自动修复

- **WHEN** 已安装材料被外部删除部分文件，且没有发生受管维护
- **THEN** 下一次实际调用 SHALL 返回所属文件读取、加载或协议错误，不先遍历材料或自动重装
- **AND** 界面 SHALL 显示实际错误与可选维护操作，历史检查结果不参与执行或维护准入

#### Scenario: 相关交付契约改变

- **WHEN** 新应用交付明确改变某组件可接受的协议或入口契约
- **THEN** owner SHALL 用新契约和已保存安装元数据判断适用性，仅不匹配的组件提示原维护动作
- **AND** SHALL NOT 只因 App 版本变化使所有环境过期，不自动扫描文件、更新组件或改写冻结运行

### Requirement: 不可变安装材料一次发布

安装 owner SHALL 在使用锁的写入边界发布完整版本目录，并区分提交前失败和发布结果不确定。

#### Scenario: 不可变 Bundle 版本一次发布

- **WHEN** 待发布目录验证完成或发布中断
- **THEN** Host SHALL 保留已有同版字节，忽略未提交暂存；发布后结果未知时保留目标并按已有 manifest 与恢复检查对账。

### Requirement: 实际下载地址符合所选环境

Host SHALL 在选定 Catalog 及其安装材料的边界验证实际下载来源。

#### Scenario: 清单包含跨环境安装地址

- **WHEN** 签名 Catalog 指向所选环境不允许的安装材料地址
- **THEN** 安装 SHALL 拒绝该候选并保留既有安装；许可证及上游追溯地址不参与下载地址判定。
