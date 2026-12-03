# 独立 CR 修复记录

本轮授权：先修复独立 CR 提出的 6 个缺陷，再启动新的一轮独立 CR。范围止于这些缺陷的共同责任边界；既有完整套件失败、生产输入和原生/真实 Agent 证据缺口保持原记录。

## 问题归集与统一修法

| CR | 现象与触发条件 | 已确认原因与责任边界 | 修法与验证 |
| --- | --- | --- | --- |
| 1 | Registry 的 full/corgi 表示不同时，离线 lock 可解析未检查的 Git 依赖 | npm 共享 owner 校验的表示与实际解析表示不一致；offline 不保证 Git 无网络 | 在 npm 实际解析/获取边界约束来源，删除两套表示的先验权威；验证表示分歧及越界目标零请求 |
| 2 | 范围内未选中的旧版本含非法依赖，或可选 peer 未发布，导致可安装包被拒绝 | 同一 owner 把所有匹配版本与可选 peer 当作必需闭包 | 保持所选 npm 的真实版本/peer 语义，仅验证实际解析材料；覆盖正常选择、缺必需包与显式重试 |
| 3 | 独立 Host Catalog 选择无法编译 npm include_str | 构建侧 npm sidecar 未列入冻结材料且缺少共同准备接线 | 复用当前源码对应的 bundle 生产者并冻结；验证独立 Host 编译、不借用父目录及准备失败恢复 |
| 4 | test UI 自动回传旧 HTTPS 来源，packaged 按钮也被 Host 拒绝 | UI 将历史记忆当作当前输入，未消费已有环境配置投影 | 共用 Host 只读配置读取；当前输入、默认、历史分开，test 不提供 packaged；验证 Settings/向导/维护与读取失败重试 |
| 5 | 依赖 lock 使用 SHA-1，npm pack 给出 SHA-512，字节有效但准备失败 | 准备 owner 比较 SRI 文本而未验证归档字节 | 复用 ssri 校验 lock 声明算法下的实际字节；有效多算法通过、错误摘要失败且可重试 |
| 6 | 默认 test 打包 Tilt 后，准备入口仍找旧路径 | 生产者与消费者对同一 context 的默认位置各自维护 | 使用同一 context 选定输出；实际打包后不传覆盖运行准备，保留验签与缺材料失败恢复 |

## 文件所有权与顺序

- Root：先细化既有 delta、coverage 与本记录；负责 Settings 来源投影、Catalog 接线、最终验证、单一 commit 与新独立 CR。
- npm owner：共享 npm operation/closure 及 Registry 归档准备，先收敛来源边界再验证真实 npm 成功、失败与恢复。
- build owner：共同 sidecar 生产/冻结接线、Tilt 生产/准备路径及邻近测试。共享 build-app-runtime 变更须先协调。
- 互不冲突部分可并行；不得改 Current、扩大修复范围或把 fixture 视为原生/Agent/发布验收。

本轮实际命令、结果与第二轮 CR 在执行后记录；本表不是通过证明。

## 成熟方案比较与确定的边界

- npm 自身的 Arborist/Pacote 负责版本、别名、peer 与 optional 解析。通过所选 npm 路径加载同一发行包的库，避免另建范围选择算法；使用公开 packumentCache 接入受约束的 Registry 元数据获取。官方来源：[Arborist](https://github.com/npm/cli/tree/latest/workspaces/arborist)、[Pacote](https://github.com/npm/pacote)。
- 单独的 offline 无法阻断 Git 子进程；仅使用较新 npm 的 allowGit 等选项会排除旧版随 Node 交付的 npm。本次采用离线 HTTP 与 npm Git option 的实际 Boolean false；使用所选 npm 自身的 ci lock 校验与 Arborist 组合，保留精确锁语义。npm 内部适配器不可加载时明确拒绝，不能改选本机其他 npm 或库版本。来源：[npm Git option](https://github.com/npm/git)、[旧 Pacote Git 数据流](https://github.com/npm/pacote/blob/v18.0.6/lib/git.js)。
- 旧版可在形成 lock 前读取本地 file/directory manifest；该解析结果仍必须被 Registry lock owner 拒绝，不能进入归档获取与最终安装。运行期真实 HTTP 请求仍由唯一安全 fetch owner 完成。旧版直接依赖/Git 的受控请求计数用于证明没有外部请求。
- 本轮不发明 resolver、ENOTCACHED 重试补缓存循环、私有字段 monkeypatch 或新的网络代理；也不把未验证的 bundle/shrinkwrap 闭包声明为新增支持。

## 已执行的局部验证

- UI 首次定向运行：7 项中 5 通过、2 失败。旧 `Settings source drafts and Host projections stay with their Agent` 在既有进度断言处得到 Sign-in、预期 Connection component；属于已有基线问题，保留断言及失败记录。新增错误恢复用例初版错误地期待原始 message；实际消费者按稳定 90520 映射错误。该新增用例改为核对 90520 与源错误身份，未改产品错误投影。
- UI 修复后：6/6 通过，覆盖 test Settings/向导/维护、production 自动选择与显式草稿隔离、读取失败重试、production packaged；没有隐式安装。
- 前端 `tsconfig.app.json` 类型检查通过。一次对不存在的 `tsconfig.json` 的调用只产生 TS5058，未完成检查；随后使用仓库实际入口执行成功。
- build owner：application-build、stage-tilt、release-packaging、prepare-local-delivery 合计 19/19 通过；实际 command 为 `node --test quality/runner/application-build.test.ts quality/cases/scripts/stage-tilt.test.ts quality/cases/scripts/release-packaging.test.ts tooling/build/src/prepare-local-delivery.test.ts`。此前只读 sandbox 的临时目录 EPERM 不作为产品失败或通过；获临时目录写权限后相同命令成功。
- npm 旧版只读/临时原型：Node 22.16.0、npm 10.9.2、Pacote 19.0.1、Arborist 8.0.0。Git HTTP、带 commit Git、GitHub shortcut 与直接 HTTP tarball 为 ENOGIT/ENOTCACHED，受控请求计数 0；别名 child@1.1 被选中，旧 1.0 Git 和缺失 optional peer 不阻断 lock。本项是方案验证，最终共享消费者执行仍单列。

最终冻结 Catalog 已通过 typecheck 10 项与 application-configuration 41 项；独立冻结 Host 编译与连接器 owner 19 项通过。首轮类型失败、Catalog 的 1 项缺材料跳过以及历史 UI 进度失败均保留，精确 Run、摘要、命令和恢复证据见 [验证记录](verification.md)。修复 commit 之后再执行新的独立 CR；本记录不预先声称审查通过。

## 第二轮独立 CR：第 6 项恢复路径的回归

独立进程 PID 21078 于 2026-10-08T08:20:48Z 至 08:35:28Z 只读审查修复提交 88bf035e62c42ba0389dd4f4414215a49ec85458，exit 0。其余五项确认修复，第 6 项确认首次路径已连通，但指出重复本机准备时目标名不断叠加摘要（P2）。原始报告保留在 .runtime/application-configuration/independent-cr-20261008T082048Z/review.txt。

归入原问题 6，不新增无关问题：默认输入现在也是已发布 Tilt 目录，而 prepareLocalComponents 的 archive owner 仍用上一轮来源 basename 派生新目标。独立只读内存执行得到目标名 136、201、266 字节；macOS 对最后一个名字返回 ENAMETOOLONG。责任边界是准备归档命名，不是发布器的原子性或文件系统限额。

统一修法：复用 stageTilt 已有的内容摘要归档命名约定，在准备 owner 按签名校验后的 sha256 生成稳定目标；原有字节/签名校验、旧归档保留和 publishBytes 原子提交继续复用。以实际 Tilt 打包和无 uplink Verdaccio 的既有完整准备测试覆盖连续三次默认准备、停止失败、重启后恢复以及目录字节稳定；先保留旧实现失败，再记录修复结果。

实际回归先失败后通过：同一准备用例在修复前第三次 publication 得到 ENAMETOOLONG（tilt-repeat-before.log，exit 1）；按已验证内容摘要稳定命名后，统一 Catalog Run 2026-10-08T08-41-45-707Z-5c63d009 的 typecheck 10 项与 application-configuration 41 项通过。连续三次准备、服务停止保留旧目录、重启后恢复及目录字节稳定均在同一实际流程验证。第二轮报告和旧失败保留；补充修复 commit 后另启新的独立复核。
