## MODIFIED Requirements

### Requirement: Every error surface exposes diagnostic copying

Every user-visible error SHALL expose an immediately reachable copy action without expanding diagnostic details. Large areas SHALL use a compact button; constrained areas MAY use an accessible copy icon. All actions SHALL reuse the shared diagnostic serialization, preserving available code, incident, source, context, technical detail and causes with existing redaction. Copying SHALL NOT trigger business actions or infer Human approval.

真实桌面宿主中的文本复制 SHALL 在共享复制边界调用宿主原生剪贴板写入，仅开放所需的文本写入权限，不依赖 WebView 网页剪贴板权限。浏览器环境 SHALL 保留浏览器剪贴板路径。原生写入失败 SHALL 保留原失败并进入既有报告与显式恢复入口，不自动回退到另一写入通道，也不提前宣告成功。

#### Scenario: Copy collapsed and constrained errors

- **WHEN** a structured or text-only error appears in feedback, settings, dialogs, execution, logs, validation or Agent interaction
- **THEN** a labeled copy action SHALL remain reachable in its collapsed state
- **AND** copying SHALL include full available diagnostics independent of truncation and expansion, without inventing codes for plain text

#### Scenario: Clipboard fails and user retries

- **WHEN** clipboard access fails
- **THEN** the error SHALL remain intact and selectable diagnostic text SHALL be offered with failure feedback
- **AND** an explicit retry SHALL copy the same diagnostics and announce success only after clipboard completion

#### Scenario: 原生窗口复制不依赖浏览器剪贴板权限

- **WHEN** Human 在真实桌面窗口复制诊断，且 WebView 网页剪贴板不可用或拒绝写入
- **THEN** 共享复制入口 SHALL 通过宿主原生文本写入执行完整诊断复制，等待实际写入完成再显示成功
- **AND** 原生写入自身失败时 SHALL 保留原诊断、报告真实失败并允许显式重试，不调用浏览器写入来隐藏失败
