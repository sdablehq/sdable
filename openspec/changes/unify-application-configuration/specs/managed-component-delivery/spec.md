## MODIFIED Requirements

### Requirement: Preview Bundle 本地测试来源

Preview Catalog 来源 SHALL 从构建时已解析并固化的应用配置注入。最外层默认 test 的构建 SHALL 使用显式登记的本地 file Catalog；production SHALL 使用所选正式 HTTPS Catalog。Host SHALL 根据实际生效来源投影 sourceKind，test 对应 test，production 对应既有 release；Settings SHALL 仅依据该投影显示本地测试标记。来源不可用 SHALL 报告原有读取失败，不切换来源。运行时变量、独立编译变量和模块私有默认文件 SHALL NOT 改写注入配置。

#### Scenario: 本地测试默认来源
- **WHEN** 最外层构建未提供环境参数并生成 test App
- **THEN** Registry SHALL 使用该构建固化的本地 Catalog，继续执行既有签名和安装验证
- **AND** 普通原生启动 SHALL 不依赖终端设置 Catalog 变量

#### Scenario: 页面标识实际来源
- **WHEN** Settings 收到 Bundle 的 Host 来源投影
- **THEN** sourceKind 为 test SHALL 显示本地测试标记，release 或未知来源 SHALL NOT 显示该标记

#### Scenario: 发布配置覆盖测试默认值
- **WHEN** 构建显式选择 production
- **THEN** Registry SHALL 使用该构建固化的正式 Catalog，SHALL NOT 读取 test 本机覆盖、旧来源环境变量或模块默认文件
- **AND** 正式配置缺项 SHALL 在构建阶段失败，启动环境不能将其改成测试来源

### Requirement: 来源种类显式声明且不静默回退

系统 SHALL 从统一应用配置取得受管组件来源并在状态中标明实际来源。Catalog 入口及解析后的实际安装材料地址 SHALL 符合所选环境：test 使用已准备的本机 file 材料，production 使用 HTTPS。清单生成器 SHALL 消费同一环境配置；来源或材料地址不匹配 SHALL 拒绝该候选。许可证与上游出处等非下载追溯 URL SHALL 保持原义。来源不可用时 SHALL 报告读取或验证失败，保留既有已提交安装，SHALL NOT 静默改用其他来源、缓存候选或本地内容完成本次安装。

#### Scenario: 发布来源不可用
- **WHEN** 配置指向发布来源且该来源不可用
- **THEN** 系统 SHALL 报告该来源的失败
- **AND** SHALL NOT 使用测试来源或已存在的本地内容完成安装

#### Scenario: 显式启用测试来源
- **WHEN** 构建入口显式选择 test 或按最外层缺省规则生成 test 配置
- **THEN** 安装 SHALL 继续执行既有的完整性与签名验证
- **AND** 组件状态 SHALL 标明来源为测试来源

#### Scenario: 清单包含跨环境安装地址
- **WHEN** Catalog 指向所选环境不允许的实际安装材料地址
- **THEN** 生成或消费边界 SHALL 明确拒绝该材料，不因 Catalog 自身地址合法就继续下载
- **AND** 来源字段中仅作许可证或上游出处的 URL SHALL NOT 被改写为本机 URL，原已提交安装 SHALL 保持不变
