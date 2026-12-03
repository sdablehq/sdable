## MODIFIED Requirements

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

Host SHALL 在配置调用边界识别未安装、请求版本材料缺失或当前材料声明不可用，返回不可用状态而非文件系统 incident。Settings SHALL 仅向当前版本材料可用的 Bundle 请求模板，旧版或较新版 SHALL 提示管理环境包；升级仅使用已有升级入口，不回退或迁移冻结配置。缺少材料声明的历史安装 SHALL 保留原始数据与安装身份，不隐式转换为新格式或成为执行回退。资源清理和查询 SHALL 遵循 Preview 的 Host 资源管理合约，不以材料不可用为停止拒绝条件。

#### Scenario: 大版本升级后只有旧 Bundle

- **WHEN** App 要求新版本而本机只有旧版本
- **THEN** 模板不被调用，用户可进入环境包升级，配置命令直接调用也返回不可用状态

#### Scenario: 冻结版本缺失或安装恢复

- **WHEN** Service 引用的版本缺失、材料声明不可用，或用户完成匹配版本安装
- **THEN** 缺失时保留配置和历史身份并对依赖材料的操作显示不可用，资源停止仍可执行；安装后刷新可用模板，不自动重试保存或运行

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

## ADDED Requirements

### Requirement: Preview 专属运行能力随 Bundle 交付
Preview 专属运行器及其平台依赖 SHALL 随所属 Bundle 按需交付。基础 App SHALL 仅提供通用进程与目录管理，不为缺包回收提前包含 Web Preview 的 Swift Containerization 程序。已运行进程的关闭 SHALL 使用 Host 已登记身份和运行器既有退出能力，不要求重新读取已删除的 Bundle。

#### Scenario: 未安装 Web Preview 不承担其运行器
- **WHEN** 构建或安装基础 App，且用户未安装 Web Preview Bundle
- **THEN** App 构建 SHALL NOT 编译或暂存 Web Containerization Swift 工程，App 安装包 SHALL NOT 包含该运行器或 Host 专用副本
- **AND** Tauri Bundle 自身的原生辅助程序 SHALL 保持所属 Bundle 交付，不受此 Web 专属边界改变

#### Scenario: Web Bundle 提供完整专属运行材料
- **WHEN** 构建并安装 Web Preview Bundle 后探测或启动 Web 容器执行
- **THEN** SHALL 从已验证 Bundle 中定位其 Swift 运行器、能力声明及依赖来源说明
- **AND** Host SHALL NOT 回退到基础 App 或开发目录中的旧 resource adapter；材料缺失 SHALL 明确拒绝新的探测或启动

### Requirement: 升级仅在目标 Bundle 无占用时执行
Host SHALL 复用“Bundle 卸载资格由 Host 运行占用投影”的同一公开查询决定升级占用资格，不能另建运行判定。目标 Bundle 有未结 Preview / 启动测试占用或占用无法确认时，Settings SHALL 禁用升级入口并在升级按钮附近持续显示原因；Host SHALL 在同一材料使用锁内重新校验后才允许升级。升级 SHALL 只处理安装材料，不停止 Preview、不取消测试或 Agent、不重启运行、不改变 Change 生命周期。

#### Scenario: 使用中的 Preview 禁用所有升级入口
- **WHEN** 目标 Bundle 被准备中、启动中、运行中、停止中或清理尚未确认的 Preview / 启动测试引用
- **THEN** 列表、详情及已打开确认入口 SHALL 禁用升级，并在升级按钮附近显示需要先停止并完成清理的原因，不仅依赖悬浮提示
- **AND** 未引用目标 Bundle 的独立运行 SHALL NOT 使该 Bundle 失去升级资格；升级命令本身 SHALL NOT 代为停止任何运行

#### Scenario: 停止完成后恢复升级资格
- **WHEN** 用户通过原入口停止运行且所有相关 owner 已确认清理完成
- **THEN** Host 通知或回读 SHALL 更新资格，其他条件满足时恢复升级按钮并移除占用提示
- **AND** 点击停止或单个 Service stopped SHALL NOT 提前释放未结占用；仅剩历史引用不阻止升级，材料缺失不等于清理完成，资格恢复不自动提交升级

#### Scenario: 占用未知时禁用升级
- **WHEN** 占用查询失败或相关资源不能确认完成
- **THEN** 升级 SHALL 保持不可用并在按钮附近说明无法确认使用状态，同时保留可操作诊断
- **AND** 查询恢复并确认无占用后才可恢复资格，不能把失败或未打开 Project 当作空闲

#### Scenario: 旧页面升级请求和候选变化
- **WHEN** 页面显示可升级后出现占用、另一材料使用者或 Catalog 候选变化
- **THEN** Host SHALL 重新校验并拒绝失效请求，不下载失效候选、不切版、不停止运行
- **AND** 界面 SHALL 刷新升级资格及相邻原因，不能以旧页面状态绕过检查

#### Scenario: 升级与新启动并发
- **WHEN** 升级与 Preview start、启动测试或重新冻结并发
- **THEN** 先接纳的启动 SHALL 以真实占用阻止升级；先获得交付排他的升级 SHALL 使新启动在创建资源前返回操作进行中
- **AND** 资源回收 SHALL 保持可执行，不等待升级代为停止，也不让旧材料使用穿越版本提交

#### Scenario: 未打开 Project 保留升级占用
- **WHEN** 已登记但未打开的 Project 保留与目标 Bundle 有关的资源
- **THEN** Host SHALL 经所属 owner 的公开查询保留占用并禁止升级，不要求先打开 Project 才发现资源
- **AND** 无关联的离线 Project SHALL NOT 阻塞；确有关联但无法核验时 SHALL 保留拒绝及原因

### Requirement: Preview 安装只有一个活动版本且退役可恢复
Bundle Registry SHALL 通过唯一版本化安装记录决定活动材料，将活动引用和发布结论在同一原子边界提交。新材料 SHALL 在提交前完成验证和持久化；旧材料 SHALL 在提交后退役。暂存、旧版本和待清理目录 SHALL NOT 参与运行版本选择；系统 SHALL 不提供旧版本恢复运行或后台多版本选择。未结安装操作 SHALL 使用原身份恢复，不从目录最高版本或返回码猜测提交事实。

#### Scenario: 发布前失败或取消
- **WHEN** 无占用升级在下载、验证或活动引用提交前失败，或 Human 在发布前取消
- **THEN** 旧版 SHALL 仍是活动安装，Host SHALL 仅清理本次暂存材料并保留失败事实
- **AND** SHALL NOT 停止、重启 Preview 或清除运行资源记录，半成品不得成为活动版本

#### Scenario: 活动版本提交前中断
- **WHEN** 材料已准备但活动引用尚未提交时 Host 中断
- **THEN** 恢复 SHALL 读取原材料操作事实并保留旧活动安装，显式重试升级时重新校验候选及无占用条件
- **AND** SHALL NOT 自动停止或启动 Preview；未核对提交结果前不得接纳冲突的材料使用

#### Scenario: 活动版本提交结果未知
- **WHEN** 活动安装记录的提交响应丢失或结果不确定
- **THEN** Host SHALL 复读所属原子记录确定旧版或新版是否已提交
- **AND** 无法确认时 SHALL 保留诊断并阻止新的材料使用，不按目录名或版本高低补默认值

#### Scenario: 新版生效后旧材料回收失败
- **WHEN** 新活动版本已经提交，而旧材料删除失败、被取消或中断
- **THEN** 新版 SHALL 保持唯一活动版本，旧材料 SHALL 保留为该操作的待退役对象且不能用于运行
- **AND** Host SHALL 明确投影新版已生效和清理未完成，允许使用已确认活动的新版并按原身份重试退役，不回滚、不触及后来建立的新运行、不报告全部完成

#### Scenario: 升级完成但响应丢失
- **WHEN** 新版已提交且旧材料已回收，但调用方未收到结果
- **THEN** 重试 SHALL 复读并结清同一操作，不能重复安装或自动停止 / 启动 Preview

#### Scenario: 已有多版本安装进入单版本模型
- **WHEN** 精确识别的受支持旧安装包含多个版本目录
- **THEN** 所属维护 SHALL 登记原选择及材料身份；相关运行须由用户通过原入口完成清理，首次无占用切版 SHALL 再退役非活动材料
- **AND** SHALL NOT 仅因新模型只允许单版本而删除仍有资源的旧材料，亦不得将 2.2.1 的历史身份改写为 0.1.0


#### Scenario: 卸载活动身份提交前失败
- **WHEN** 无占用卸载在移除活动身份的原子提交前失败或中断
- **THEN** 旧活动身份和完整安装材料 SHALL 保持，返回准确失败；提交结果不确定时 SHALL 复读所属记录确认，不猜测已经卸载
- **AND** SHALL NOT 为准备卸载而先递归删除材料或停止任何运行

#### Scenario: 卸载提交后材料清理失败
- **WHEN** 活动身份移除与待清理材料记录已经提交，而目录删除、持久化或完成记录提交失败
- **THEN** Bundle SHALL 保持未安装，剩余材料 SHALL 只属于原清理操作且不能用于运行；系统 SHALL 保留原错误和待清理事实，不回滚为已安装，不报告全部清理完成
- **AND** Settings SHALL 从 Host 投影显示未安装且清理未完成，并提供明确的重试清理入口；重试 SHALL 不获得移除活动安装身份的权限

#### Scenario: 卸载清理中断或响应丢失
- **WHEN** 已提交卸载在材料删除过程中中断，或清理完成后响应丢失，Human 重试或 Host 恢复
- **THEN** Registry SHALL 从同一操作记录继续清理，已删除材料视为已完成，并在全部所属材料清理及完成记录提交后解除待清理状态
- **AND** 重复恢复 SHALL 幂等；过期页面的清理重试 SHALL NOT 卸载后来安装的版本、停止新运行或扩大到原操作之外的材料
