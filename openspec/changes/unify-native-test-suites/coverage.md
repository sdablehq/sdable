# Scenario coverage

| Scenario | 证明边界与结果 |
| --- | --- |
| 定向或完整运行使用相同测试定义 | Vitest 原生发现与实际定向执行；Catalog 不再重复运行七组普通 Rust 子集 |
| 初始化完成后场景消费资源 | globalSetup、provide/inject、test.extend 及当前页面用例执行；文件专属准备在 beforeAll |
| 初始化失败保留真实失败 | 框架原生生命周期与本轮真实失败/修复记录；不维护框架的元测试 |
| 非 JavaScript 运行时保持明确边界 | Cargo/nextest、Wry 主线程及真实 Agent 独立边界；原生 live 本轮未运行 |
| 清理过期和重复证明 | 删除清单、当前 Catalog 校验与独立 CR；已删测试的旧关联撤下 |
| 成熟工具拥有测试执行语义 | Vitest 原生 repeats/bail/JSON 与 nextest stress/fail-fast/JUnit 已定向执行；剩余 22 个 Hook 套件已改用真实 React，272 条功能用例通过；2 条纯数据用例保留 Node。无已识别的手写 Hook 执行器，不以 10% 上限停止可替换工作，边界见 verification.md |
| 预算与能力限制执行 | 删除跨运行时资源调度器和结果复用；套件顺序执行，框架内部并发。Catalog typecheck 完整活动通过；未运行全矩阵 |
| 增加强度与改变失败策略 | Vitest 两次重复聚合成功；nextest 两次 stress 返回两个实际 JUnit 行。失败/停止交给原生框架；不增设框架元测试 |
| 当前 Scenario 没有 Test Definition | 已选用例成败独立于 missing/stale coverage；实际通过 Run 的 Allure 导出保持 passed，无额外 scope-gap 伪用例 |
| 使用和修改预置 | fast/full 排除首发暂缓 Service/Preview，runtimeReads 31 项和 NativePreviewPermissions 10 项迁到 Browser 后仍在 deferred 清单；本次显式定向执行通过，已有混合套件使用原生 skip |
| 测试目录不参与业务构建 | quality 临时移走期间业务类型、前端构建、正常 Host 编译通过 |
| 安装失败后关闭进度并重试 | 现有 agent-connection-layers 重试选择 3 项及 Settings 4 项通过 |
| 支持来源的测试证据不完整 | 正式 gate 不读取夹具；通用 manifest 测试通过，不将旧版本标为已验证 |
| 原生与真实 Agent 验证 | 旧存储脚本的当前会话恢复迁入现有历史入口；类型/源码复核通过，未运行 live |

Current 未推广。coverage 是责任关联，不是本轮执行结果；不以全 Scenario 覆盖率为目标。quality 缺席构建、安装修复和原生会话入口迁移沿用上一已提交批次证据，本次未重跑；数据 migration 不在本次范围。实际命令、通过范围及删除后不再验证的组合见 [verification.md](verification.md)。

## 本次组件整理的证明边界

- 初始化与成熟工具接管：既有 Browser project + vitest-browser-react render/cleanup + 公共 owner 初始化；不新增 runner 元测试。
- 当前功能：保留真实组件/Hook 输入、可见结果、失败和恢复。旧命令缓存覆盖恢复失败、旧 Provider route 人工回执、Done 的旧 View Props 等断言删除；对应当前 owner 用例继续承担直接证明。
- 唯一组合：保留一条在补页等待期间继续滚动、按最新位置恢复阅读锚点的真实浏览器场景；不再交叉重复宽度。
- 常规入口：仍由 Catalog 选择原有 Vitest projects，各项目原生 glob 发现新文件；没有为定向验收登记平行文件清单。暂缓排除和 migration 边界保持不变。
- 此次实际执行范围见 verification.md；不能据此宣称完整矩阵、原生 Host 或真实 Agent 已运行。

独立 CR 确认的三个迁移场景已补至既有 vitest-browser：运行中默认 Steering、能力不可用时回退队列、历史查询本身发生新失败。自动发现与 Scenario 关联分别校验。

## 成熟装配替换的本轮证据

- `初始化完成后场景消费资源` / `成熟工具拥有测试执行语义`：五个普通组件套件使用 Browser Mode、真实 React；21 个页面套件消费 Vite 准备的静态服务。定向执行共 328 条通过，12 条暂缓，详见 verification.md。
- 横向列表的六个原有 Scenario 关联由 `vitest-ui` 移到实际执行的 `vitest-browser`，未新增定义或逐文件入口。Catalog 关联不代表整个 Requirement 已全量验证。
- `公共弹窗独立于主展示区域布局 / 从项目打开失败进入诊断`：project-opening 原有“normal Projects page omits Store maintenance and failed project keeps diagnostics”场景通过，可打开诊断、回看原失败上下文；本轮仅修复 Dialog 接口。
- Board、列表和 Composer 拆小已有场景；删除不改变行为的主题/文本交叉重复和具体 CSS 值断言。没有为了补齐覆盖率添加替代场景或元测试。

## 准备场景失败收束

用户追加授权后，storage-preparation 原有九条全部通过。对应 project-management 的“正常准备自动完成”“窗口重建或通知丢失”“项目准备期间切换到健康项目”“升级步骤由 Host 快照直接投影”“中间步骤失败与重新执行”等既有场景；重绑定继续证明旧路径快照不放行新路径业务。应用对账使用当前 focus 入口，Project 漏通知仍验证原低频补读。未增加 Catalog 定义或关联，未改迁移转换；证据和失败演进见 verification.md 末节。

## 页面准备与 Rail 拆分证据

- release-verification 的 `初始化完成后场景消费资源`、`成熟工具拥有测试执行语义`：原生 projects/globalSetup/test.extend、Vite 与 React 接管；原生文件发现为普通页面 20 文件、App 9 文件，零重复，暂缓路径仍排除。发现不代表这些文件全部执行。
- change-workspace-presentation 的 `查看主工作流与独立会话`、`摘要两段与状态`、`摘要点击打开最新 worker/reviewer 对话`、`查看历史轮次`、`可见轮次进度直接观察 Coordinator`：拆分后的 Rail 八例通过；保留功能文字、可访问名称、绑定导航、结算与当前历史，删除 SVG 字节和私有 DOM 子节点形状证明。
- storage-preparation 九例继续证明原有准备/失败/恢复消费行为；仅替换装配，不修改数据转换。Appearance 与工具结果继续验证现有交互。
- 实际定向范围为 9 文件、118 通过、7 条原有暂缓；不是 full/fast 或全 Scenario 覆盖率。完整命令、失败演进和边界见 verification.md 末节。
