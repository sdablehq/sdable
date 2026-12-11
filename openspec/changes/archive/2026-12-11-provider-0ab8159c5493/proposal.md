## Why
公共层已经约定由适配器解释 Provider 方言，实际运行仍由共享协商识别 nativeHook、由公共结果携带 boundary_id，并由 Host 决定何时放行。结果是每个接入方都要理解少数 Provider 的执行时序。
## What Changes
沿现有 ACP 路径恢复职责归属。Core 保有输入认领与结算，Host 持有会话资源，Codex 与 Claude 各自实现原生动作。构建时按模块归属检查依赖方向。验收以现有用户操作和冷回放为准。