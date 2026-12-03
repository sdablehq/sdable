## MODIFIED Requirements

### Requirement: Agent 目录与安装产物由 manifest 驱动且可校验

系统 SHALL 从既有 Agent 目录获取可安装 Agent 的 manifest，并据此解析来源、版本与启动方式。系统 SHALL 保留可在离线状态下解析的本地目录快照，且 SHALL NOT 在宿主代码中硬编码单一 Agent 的包名或版本。

采用 SDable 源码补丁的 Codex 连接器 SHALL 具有区别于官方包的包名与构建版本。当前目录选择与随 App 携带的构建相同身份时，安装 SHALL 使用该受管构建并复用既有 manifest、入口摘要与安装发布路径；SHALL NOT 运行时改写已安装的官方包。该交付扩展 SHALL NOT 改写已缓存目录或官方 Registry 刷新优先级，不实施后续的发行支持清单、兼容门禁或强制升级。现有官方连接器仍可按原有目录安装与连接，未协商准备观察扩展时 SHALL 正常执行但不显示提前提示。

#### Scenario: 从目录安装 Agent

- **WHEN** Human 选择目录中的一个 Agent 进行安装
- **THEN** 系统 SHALL 按 manifest 解析来源与版本，并在安装后校验产物身份

#### Scenario: 安装期间显示真实等待进度

- **WHEN** Human 发起连接组件安装、修复或更新且请求尚未结束
- **THEN** 界面 SHALL 持续显示不定进度指示与安装中文案，保留完整连接流程，并禁止重复提交该动作
- **AND** 没有真实进度数据时 SHALL NOT 显示百分比；请求成功或失败后 SHALL 结束进度指示，失败 SHALL 保留错误与重试入口

#### Scenario: 安装使用所选 Node 运行时自带的 npm

- **WHEN** 系统通过 npm 来源安装或修复受管连接组件
- **THEN** 系统 SHALL 使用所选 Node 运行时内、与该运行时同目录的 npm，并 SHALL NOT 从登录 shell 另找一份 npm
- **AND** 该运行时没有随附 npm 时 SHALL 失败关闭并说明原因，SHALL NOT 静默改用其他 npm

#### Scenario: 安装产物损坏或版本不符

- **WHEN** 已安装产物的版本或摘要与 manifest 不一致
- **THEN** 系统 SHALL 判定为需要修复并给出最小修复动作，且 SHALL NOT 以该产物建立连接

#### Scenario: 目录中的 Agent 已下架

- **WHEN** 目录快照不再包含已安装的 Agent
- **THEN** 系统 SHALL 保留已安装记录并明确标注其不在目录中，且 SHALL NOT 自动删除

#### Scenario: 目录之外的 Agent

- **WHEN** Human 显式提供目录之外的 Agent 启动方式
- **THEN** 系统 SHALL 支持该自定义接入，并同样要求协议协商成功


#### Scenario: 安装独立身份的上下文观察连接器

- **WHEN** 当前 Agent 目录选择与 App 所携带的 Codex 受管构建身份一致的连接器
- **THEN** 安装 SHALL 从该构建复制完整包，在发布前验证独立包名、版本和入口摘要，不修改官方包、不另取官方 latest 代替该次选择
- **AND** 构建缺失、身份不符或摘要不符 SHALL 保留错误并拒绝发布该产物，不伪造能力已安装
- **AND** 已有缓存目录或后续官方 Registry 选择未支持该扩展的连接器时，普通 ACP 对话 SHALL 保持可用且不补造准备提示；升级治理继续属于独立后续 Change
