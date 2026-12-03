## MODIFIED Requirements

### Requirement: 兼容性发布由来源样本与恢复验证支撑

兼容性声明 SHALL 由实际转换、目标校验、重新打开与恢复验证支撑，并区分机械验证、原生 App 验证和真实 Agent 路径。正式构建 SHALL 校验数据版本、迁移链及支持声明，SHALL NOT 读取历史测试夹具或以夹具文件存在性作为打包门禁。测试材料与结果属于验证工程，不成为业务构建依赖；文件存在本身不证明转换正确。首次 v1 基线收束前移除开发期专用测试不代表旧版本兼容已验证，也不授权重编号真实数据。

#### Scenario: 支持来源的测试证据不完整

- **WHEN** 版本声明新增或保留一个受支持来源
- **THEN** 其兼容性完成声明 SHALL 有实际转换与恢复证据，缺少证据的来源 SHALL NOT 标为已验证
- **AND** 生产构建 SHALL 不扫描测试夹具路径；Current 推广 SHALL 同步 coverage，SHALL NOT 用夹具存在性代替执行结果

#### Scenario: 原生与真实 Agent 验证

- **WHEN** 实现准备宣称兼容性能力完成
- **THEN** 原生 App SHALL 在升级与再次启动后读取正确状态，真实 Agent SHALL 通过既有工具回读或操作有效 Project
- **AND** 单元测试、fixture IPC 或浏览器检查 SHALL NOT 替代上述验证
