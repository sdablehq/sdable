# Spec 验证记录

状态：本轮文档校验完成；产品实现、产品测试、原生 App、真实 Agent 与 Human Accept 尚未由本 Change 验证。

日期：2026-10-12。隔离分支：codex/acceptance-controls-spec。文档基线：1b6a1c63f94572b69105832b5c5c1860838a431d，已包含基础变化验收的独立 Spec 提交。本次不修改其他施工工作区，未合入 init。

## 实际检查

| 检查 | 结果与范围 |
| --- | --- |
| OpenSpec 1.10.0 strict | simplify-acceptance-controls、allow-accept-after-basis-change、align-evidence-review-contract 均 valid=true、issues=[]、exit 0 |
| Scenario coverage | 新 delta 4 个 Requirement、37 个唯一 Scenario；coverage 37/37，无缺项、重复或额外映射；全部产品验证明确未执行 |
| 完整条款保留 | 接管的 22 个原 Scenario 全部保留，其中意见、占用等语义按方案修改；另增 15 个 Scenario；两个旧 ready-acceptance delta 剩余 7 个 Requirement 正文与基线相同 |
| active 唯一归属 | 新 Change 的 4 个 Requirement 无其他 active ready-acceptance owner 重复；资格 RENAMED 声明仅存在一处 |
| 单独应用预览 | 官方 buildUpdatedSpec 在内存分别重建：本 Change added=2、modified=2、renamed=1；剩余基础变化 Change added=2、modified=4；剩余 align modified=1；三份重建均通过结构校验 |
| 组合应用预览 | 三份 ready-acceptance delta 的六种应用顺序均通过官方结构校验，均得到 12 个 Requirement、98 个 Scenario；逐 Requirement 的完整正文相同，整体文件的新增条款排列随应用顺序不同 |
| 预览诊断 | 官方 Validator 无 ERROR/WARNING；组合结果有 6 条 INFO，均为长 Requirement 正文的拆分建议。完整的内聚条款与 Scenario 保留，不为消除 INFO 拆出第二行为定义 |
| 链接与内容 | 新文档和归属转交说明的相对链接目标有效；新文档无个人绝对路径；原有基础变化条款正文未修改 |
| 范围与空白 | git diff --check 通过；仅改三个 Change 的文档，Current、Catalog、运行时代码、产品测试及历史验证产物未改 |

严格校验在本隔离工作区调用基线 checkout 内 apps/desktop/.runtime/openspec/package/bin/openspec.js，关闭 telemetry；实际 CLI 版本为 1.10.0，参数分别为：

    validate simplify-acceptance-controls --strict --no-interactive --json
    validate allow-accept-after-basis-change --strict --no-interactive --json
    validate align-evidence-review-contract --strict --no-interactive --json

Scenario、唯一归属、保留和链接检查通过只读 Python 检查执行，基线条款使用 git show HEAD 读取。应用预览通过 Node 调用已安装的官方 findSpecUpdates、buildUpdatedSpec 与 Validator，只覆盖进程内的目标读取内容，没有调用写入 API、archive 或推广 Current。

## 过程中保留的校验观察

- 首轮条款提取脚本在内容断言处中止；其临时标题改动仅发生于本隔离分支，随后从 Git 基线重建完整条款，最终保留审查和严格校验通过。
- 首轮组合预览要求整体字符串相同而失败。核对确认差异为新增/改名条款的排列，后续六种顺序逐条严格比较 Requirement 正文与集合，并分别运行官方结构校验，均通过；本记录不宣称整体文件逐字相同。
- 只读 here-document 曾被沙箱拒绝，未执行；后续使用直接命令字符串完成。Apple Python 启动器曾输出缓存写入受限诊断，断言脚本实际 exit 0；后续使用 CommandLineTools 内的直接 Python 解释器复核。

## 内容复核

- 有意见不替代 Human 的 Accept／Rework 选择；已保存内容、Candidate 归属及真实精确依据检查保留。
- 锁由单个实际执行 owner 管理；成功、失败和停止在实际退出后释放；失败回执不构成继续占锁。
- 总执行期限不会逐步骤无限续期；停止上层等待不等于子进程结束。终止异常保留原执行者和实际影响，不伪造已经释放。
- 对其他真实 Host 写入继续复用共享互斥；对其他 Change 不因失败记录扩大阻断，真实目标冲突仍准确展示。
- 原错误、OpenSpec issues 与 handling_failed 可进入同源详情；未知信息不猜造，敏感值沿用脱敏规则。
- 目标基础变化仍使用已确认的提示、Git 检查与明确接受流程；不同执行的旧锁、检查或 Human 选择不授权新材料。

## 未验证与交付边界

没有实施或执行 Core／Host／前端产品测试、真实进程超时验证、原生 App、真实 Agent 或 Human Accept。37/37 表示 Spec 验证计划完整，不是产品用例通过。具体超时秒数与实际进程收束能力须在获准实施后确认，有限期限和实际退出才释放的行为结论已固定。

[任务](tasks.md) 的实施与行为验证仍未完成；[coverage](coverage.md) 明确相应 owner 和证据范围。工程提交只交付可审阅的 Proposed 文档，仍需用户另行明确动工，不代表 init 合并、Current 推广、Ready、Accept 或发布。
