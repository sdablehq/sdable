## 谁在何时读取
| 入口与触发时机 | 调用路径、数据来源 | 界面状态的寿命 |
|---|---|---|
| 当前证据：提交成功后显示摘要，Human 打开原始材料时读取正文 | A 的提交成功通知刷新 Change 的证据投影。详情页的 `ProjectEntry` 挂载 `features/projects/EvidenceOriginalDialog.tsx` → `features/evidence/useEvidenceOriginal.ts` → `lib/desktop.ts::getEvidenceOriginal` → Host `commands/change/evidence/candidate_gate::get_evidence_original`。从验收证据域读取保存的原文或按引用取原图。弹窗把 kind、origin、原文交给 EvidenceContent。 | 弹窗持有加载、失败、重试、焦点。读取按 Project、Change、Evidence、contentHash 绑定，沿用项目读取缓存。关闭卸载视图；切换后丢弃旧返回。 |
| 历史复核：Human 打开对应的 Review 或历史材料时呈现 | `features/evidence/EvidenceReviewContent.tsx` 和 `features/projects/history/HistoryEventContent.tsx` 将选定历史快照的正文及当时已知来源直接交给同一分派组件。缺失的历史原件在原位置说明。 | 阅读状态归当前视图，正式历史由验收证据及既有历史 owner 保存。 |
| 实时日志：运行视图挂载并选中服务时订阅读取 | `features/projects/ChangeRuntimePanel.tsx` 与 `features/actions/ExecutionRuntimeLogs.tsx` → `features/projects/ExecutionLogs.tsx` → `readAttemptServiceLogs` → Host `commands/attempt_runtime_lifecycle.rs::read_attempt_service_logs`。service-runtime 核对实例绑定，按来源与游标返回内容、代次和缺口；运行页将初始文本及有序增量交给 TerminalView。 | 游标、搜索、待显示增量、暂停、跟随归运行视图内存。暂停时继续收数，恢复时补齐视图。切换服务或卸载时解除订阅并终止旧读取循环。托管服务日志沿用原运行时留存策略。 |

## 组件落点与接口
现有 `apps/desktop/src/features/evidence/EvidenceContent.tsx` 只做证据类型分派与元数据适配。可复用呈现位于 `apps/desktop/src/components/ui/`：文本沿用 MarkdownView；CodeView、TerminalView、ImageView 为拟新增组件。共享组件只接收数据与显示参数，外层决定数据来源和工具栏。终端证据传 snapshot，运行页按来源传 live；两处都由 TerminalView 建立 xterm 实例、处理追加和尺寸变化，并在卸载时释放实例。
```ts
TextView({ text })
CodeView({ text, path?, startLine?, language? })
ImageView({ src, alt })
type TerminalSource =
  | { mode: "snapshot", id: string, text: string }
  | { mode: "live", id: string, initialText: string,
      subscribe: (onChunk: (text: string) => void) => () => void }
TerminalView({ source: TerminalSource, follow?: boolean })
```
## 四种阅读方式
- text：复用 MarkdownView（react-markdown、remark-gfm），沿用文本阅读和切换原文，素色正文排版。
- code：Shiki 按需加载语言和主题，呈现类似 CodeSnap 的只读编辑器。显示文件名、行号、语法色并保留缩进。首行取 origin.range.startLine。未知语言按等宽原文显示。
- terminal：@xterm/xterm 呈现只读终端，支持 ANSI 和回车覆盖。证据弹窗只装入一次快照；运行页由既有 ExecutionLogs 按服务、来源和代次供给初始文本及后续有序增量。暂停、搜索、跟随和轮转提示归运行页，切换来源时解绑旧订阅并装入新内容。复制读取宿主持有的原文；清屏后的旧输出可从原始内容核对。
- image：采用已引入的 Ant Design Image，由现有阅读弹窗承载比例缩放、放大与失败重试，使用一个焦点范围。
类型标签随材料显示。控件复用 Sdable ActionButton 与青山色主题；运行工具栏由运行页提供，证据弹窗只出现原文和复制等阅读操作。
## 持久化边界
证据来源、片段、摘要和绑定只由 A 保存；B 按 evidenceId 或历史快照读取。运行日志来自 service-runtime 的服务日志资源。xterm 屏幕、Shiki 高亮结果、缩放和选区只在阅读期间存在。复制使用外层当前持有的原文；复制、打开、关闭或暂停不产生证据提交。