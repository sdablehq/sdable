# evidence-agent-ffb447ead846

Agent 为代码证据显式填写 evidence.commit 时，Host 在读取仓库前拒绝明显不完整或格式无效的 OID，返回字段级原因并保留调用记录。纯参数拒绝产生零个故障 Toast；真实 Git 读取故障仍按源身份报告。
