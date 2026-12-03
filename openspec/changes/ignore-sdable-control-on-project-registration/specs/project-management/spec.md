## ADDED Requirements

### Requirement: 首次接入自动排除本机控制目录

Human 同意首次接入后，Host SHALL 在 Git 根目录验证完成之后、创建项目控制目录及提交注册之前，确保 Git 仓库的本地排除规则覆盖源码根的 `/.sdable/`。Host SHALL 保留已有排除内容与 Git 索引，不要求 Human 修改项目 `.gitignore`。

#### Scenario: 新仓库或已有仓库首次接入

- **WHEN** Human 同意接入无 Git 的目录或已有 Git 仓库
- **THEN** Host SHALL 在真实仓库的本地排除文件中确保根控制目录规则存在且生效
- **AND** 未跟踪的根控制目录 SHALL 不出现在普通 Git 添加范围，项目现有规则与已跟踪内容 SHALL 保留

#### Scenario: 本地排除无法建立或注册需要重试

- **WHEN** 本地排除文件无法安全写入、规则未生效，或注册在写入规则后失败
- **THEN** Host SHALL 通过现有接入边界报告失败，保留已有 Git 与源码，并允许修复后继续同一接入
- **AND** 重试 SHALL 复用已有排除规则且不重复添加规则
