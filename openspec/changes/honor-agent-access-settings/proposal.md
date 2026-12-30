# 让 Agent 连接按保存的配置启动

内置 CLI 只能跟随探测，不能为一个 Agent 选择独立的启动参数、环境与原生账号目录。运行中修改自定义入口或密钥也可能使当前连接失效。Codex 模型查询单独启动进程，需要使用与连接一致的认证来源。

在现有连接行管理这些设置，保留用途、Agent ID、原生登录、系统钥匙串和托管目录。支持停用后恢复，支持移除应用管理的闲置连接组件。对照 stablyai/orca@9cd269192b8e1b326e2f6ddffd0958e509ffcf59 的 structured-agent-command-resolution、structured-agent-launch-env、structured-agent-account-route 和 managed-runtime-install。只复用行为，Rust Host 负责校验与交接。
