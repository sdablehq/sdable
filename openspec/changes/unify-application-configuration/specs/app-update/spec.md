## MODIFIED Requirements

### Requirement: App 更新由 Host 下载并验证

macOS App 的更新功能 SHALL 从固化的只读应用配置取得启用状态、更新入口、独立的签名公钥和请求时限。启用时 SHALL 保留独立检查入口，仅为 Host 已检查发现的可下载新版本提供下载按钮，并在下载期间显示圆环进度。检查 SHALL NOT 隐式下载；下载 SHALL 使用 Host 保管的候选，不重复检查或接收 UI 指定的包。Host SHALL 使用受信任的更新源与签名公钥验证下载包，不向 UI 暴露任意安装路径或绕过校验入口。禁用 SHALL 是明确可投影的配置状态，SHALL NOT 发起更新请求或伪装为已检查且无更新。启用所需配置缺失 SHALL 在构建阶段拒绝；test 的回环 HTTP/HTTPS 与 production 的非回环 HTTPS SHALL 使用相同签名和既有安装门禁；检查和包下载的每次重定向 SHALL 在请求目标前验证同一环境约束。

#### Scenario: 下载签名更新
- **WHEN** Human 点击可用更新的下载按钮
- **THEN** Host SHALL 下载对应版本并投影字节进度，完成校验后才允许安装

#### Scenario: 下载或签名失败
- **WHEN** 网络下载或签名校验失败
- **THEN** App SHALL 保持运行并说明失败，允许显式重新下载，失败包 SHALL NOT 安装

#### Scenario: 构建明确禁用更新
- **WHEN** 运行 App 的固化配置将更新设为禁用
- **THEN** Host SHALL 投影不可用原因且不执行检查或下载，UI SHALL 不提供不可执行的下载动作
- **AND** 系统 SHALL 不把禁用投影为最新版本或网络检查成功

#### Scenario: 本机更新使用同一配置和验签
- **WHEN** test App 启用更新且 Human 显式下载本机候选
- **THEN** 更新入口和清单内实际包地址 SHALL 均为本机回环来源，Host SHALL 使用注入的独立更新公钥与请求时限
- **AND** 包仍 SHALL 通过真实签名验证；活动工作、停止、持久化和重启边界 SHALL 保持既有权威
