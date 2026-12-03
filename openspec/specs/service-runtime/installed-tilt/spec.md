# service-runtime/installed-tilt Specification

## Purpose

定义 Host 如何验证、发布和卸载固定 Tilt 资产，以及 Attempt 如何在显式启停时使用已安装的可执行文件。运行占用限制卸载，服务就绪依据实际观察。

## Requirements

### Requirement: Service 使用显式安装的固定 Tilt 资产

需要 Tilt 的 Attempt SHALL 消费 Host 按工具链固定的版本、平台和摘要独立安装的资产。Host SHALL 按当前环境的 Catalog 和信任公钥验证资产，核对归档大小、摘要、可执行文件和许可说明后原子发布。启动及需要调用 Tilt 的停止操作 SHALL 使用同一运行代次记录的已安装工具。空服务图不要求 Tilt。

#### Scenario: 缺少 Tilt 后显式安装并重试启动

- **WHEN** 服务目标有效且实际启动所需的 Tilt 尚未安装
- **THEN** Host SHALL 返回指明 Tilt 的可恢复未就绪结果，下载只由显式安装触发
- **AND** 安装完成只刷新安装事实；显式重试启动后，Attempt SHALL 使用该安装的可执行文件，按 Service 自身的就绪观察报告结果

#### Scenario: 安装失败后重试

- **WHEN** 来源不可用、签名或资产身份不符，或提交前中断
- **THEN** Host SHALL 仅识别最近已提交的安装；已观察到的操作失败 SHALL 通过既有错误边界返回诊断，没有已提交安装时仍可显式重试
- **AND** Host SHALL 不使用 App 内嵌、Workspace 副本、PATH 或其他环境的资产代替

#### Scenario: 再次打开后运行和释放已安装资产

- **WHEN** 支持同一不可变资产的 App 再次打开，Human 显式启动并随后停止 Service
- **THEN** Host SHALL 复用已提交的兼容安装，需要调用 Tilt 的启停操作使用同一工具路径；运行占用期间拒绝卸载，引用释放后可显式卸载
