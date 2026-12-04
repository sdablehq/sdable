## Why

第一方 Git 操作已在 Host 中集中执行，启动程序仍取决于机器环境。将执行入口绑定到 App 交付的 Git，项目初始化、材料读取与验收就有同一个可追溯的运行基础。

## What Changes

修改 `execution-workspace/git-operations` 的公共入口承诺。Host Git 在装配时接收 `managed-toolchain/git-runtime` 的资源定位能力，所有第一方操作通过 `git/execution` 消费同一发行物。业务方继续使用既有有限操作接口。

## Capabilities

### Modified Capabilities

- `execution-workspace/git-operations`：受托操作使用受管入口及配套资源，Host 写入与外部 Git 保持互操作。

## Impact

前置交付为《桌面应用随包交付受管 Git》的资源和定位接口。复用 `project-lifecycle/registration` 的接管、注册提交、重开和重试场景。终端、IDE 和 Agent 由各自环境选择 Git。