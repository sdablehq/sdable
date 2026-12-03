# managed-toolchain/workspace-tools Specification

## Purpose

工具链向需要 OpenSpec 或 Tilt 的工作区步骤提供可验证的受管材料。工作区命令可由交付身份定位工具入口，并在自己的 OpenSpec 材料缺失或损坏时重新准备。

## Requirements

### Requirement: 向依赖步骤交付锁定的工具材料

Sdable SHALL 仅在依赖步骤需要某工具时按其受管来源准备该工具。OpenSpec 的固定版本与可调用入口取自应用交付元数据。Tilt 只提供已交付的运行资源路径，不在 Workspace 复制 Tilt；不得以机器 PATH、旧 SDABLE_TILT_COMMAND 或外部安装替代任一缺失的受管工具。OpenSpec 消费者直接使用所交付入口，不为确认其存在另行运行 OpenSpec --version，也不下载替代版本。

#### Scenario: 所需工具的文件或身份不符

- **WHEN** 待供给资源的文件、版本或摘要与其分发声明不符
- **THEN** 准备 SHALL 返回该工具的失败和诊断，依赖步骤不得获得可调用材料；不需要该工具的准备仍可执行

### Requirement: Workspace 的 OpenSpec 快照按归属准备和修复

Sdable SHALL 在独立受管目录准备固定版本的 OpenSpec 快照，向使用该 Workspace 的消费者交付其入口。项目的 openspec/ 文档和项目自身构建产物继续归项目。所有权标记用于判断可替换范围，不能单独证明副本完整。

#### Scenario: 首次准备或再次准备同一工作区

- **WHEN** 工作区尚无快照，或已有相同交付身份且完整的受管快照
- **THEN** 准备 SHALL 分别创建或复用快照并交付受管入口，保留项目规范和项目构建的 OpenSpec 产物，无需准备 Tilt

#### Scenario: 修复受管副本或遇到未知目录

- **WHEN** 新交付版本替换旧版、已标记副本损坏，或目标位置已有无法确认归属的目录
- **THEN** 准备 SHALL 从可验证的来源重建属于 Sdable 的副本；无法确认归属时 SHALL 返回失败并保留原目录及内容
