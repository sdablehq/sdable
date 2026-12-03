# Scenario coverage

| Scenario | 生产入口与执行证据 |
| --- | --- |
| 新仓库或已有仓库首次接入 | Host `register_source` 经 `prepare_registration_resources` 与 Git owner。邻近测试 `first_registration_excludes_control_files_in_new_and_existing_git_repositories` 证明新建和现有仓库、保留用户规则、Git 普通状态排除控制目录以及重复接入。 |
| 本地排除无法建立或注册需要重试 | 同一 Host 入口。邻近测试 `registration_retries_after_conflicting_project_ignore_is_resolved` 证明上层忽略规则冲突时保持未登记，解决冲突后原路径重试且规则未重复添加。原注册数据准备失败与恢复测试同批通过。 |

通过仓库的 test 配置入口实际运行 `node tooling/build/src/application-build-context.ts --env test run cargo test --offline -p sdable-desktop --lib project_registration::tests:: -- --test-threads=1`，10 项通过。未提供构建配置的直接 Cargo 入口在 Host 构建脚本退出，未运行测试；上述结果来自配置入口重跑。

本 Change 与 `project-management` Current 的严格校验通过。Catalog 可读，既有「Project 接入效果与登记事实具有明确提交边界」四个 Current Scenario 仍绑定 core。新增两条 Proposed Scenario 由上表定位真实测试，等待推广时进入 Current Catalog。本次未执行已安装 App 操作或真实 Agent 试用。
