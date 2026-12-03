## ADDED Requirements

### Requirement: Settings 只读投影应用环境与有效来源

Settings SHALL 从 Host 只读投影显示产物的 test/production 环境、当前相关模块的有效来源及更新禁用原因。展示 SHALL 位于既有 About 或组件区域，不建立环境选择、配置编辑或第二来源解析器。注入来源、实际读取来源与历史安装出处 SHALL 按各自含义区分，旧 Connector HTTPS 记忆 SHALL NOT 投影为当前有效来源，未知保持未知。前端 SHALL 只接收允许展示的非秘密字段，不获得整个配置文件或签名/发布秘密。

#### Scenario: 查看环境与组件来源
- **WHEN** Human 打开 About 或对应组件的来源详情
- **THEN** 界面 SHALL 直接显示 Host 的环境与有效来源投影；组件本地标记继续使用既有 sourceKind
- **AND** 界面 SHALL 不从安装路径、debug/release、旧来源记忆或清单内容推断环境、已安装或兼容状态
- **AND** Connector 来源详情 SHALL 区分注入目录配置、实际候选与历史安装出处；环境限制 SHALL 来自同一 Host 配置投影，读取失败时 SHALL 保持未知，不恢复已删除的来源表单

#### Scenario: 来源未知或更新禁用
- **WHEN** Host 尚无候选来源验证结果或更新配置为禁用
- **THEN** 界面 SHALL 分别保留配置事实、未知验证状态与明确禁用原因，不将已配置等同可用
- **AND** 只读详情本身 SHALL 不额外发起下载、探测、环境切换或本机服务启动；进入 Settings 时 Connector 的过期刷新 SHALL 由其 Host 检查契约拥有，诊断 SHALL 不泄漏秘密
